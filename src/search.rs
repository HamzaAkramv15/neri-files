// Поиск по имени внутри папки и всех вложенных: часть имени без учёта регистра, шаблон со «*» и «?»,
// виды файлов как в строке фильтра («закат :картинки»). Потолки: число найденных и число просмотренных
// записей; флаг остановки проверяется на каждой записи. По ссылкам на папки не ходит (петли).

use crate::fsx::Entry;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// столько найденных показываем
pub const MAX_HITS: usize = 2000;
/// столько записей просматриваем, не больше
pub const MAX_SEEN: usize = 400_000;

/// всё сразу: (найденное, оборвано ли потолком)
pub fn find(dir: &Path, query: &str, hidden: bool, stop: &AtomicBool) -> (Vec<Entry>, bool) {
    let mut all = vec![];
    let cut = find_stream(dir, query, hidden, stop, &mut |b| all.extend(b));
    (all, cut)
}

/// порциями: `emit` получает найденное, пока поиск идёт (по 64 записи или раз в 150 мс); true — оборвано потолком
pub fn find_stream(dir: &Path, query: &str, hidden: bool, stop: &AtomicBool, emit: &mut dyn FnMut(Vec<Entry>)) -> bool {
    let (kinds, text) = crate::kinds::parse_query(query);
    let text = text.to_lowercase();
    let glob = text.contains('*') || text.contains('?');
    let mut out: Vec<Entry> = vec![];
    let mut total = 0usize;
    let mut last = std::time::Instant::now();
    let mut seen = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            seen += 1;
            if seen > MAX_SEEN {
                emit(std::mem::take(&mut out));
                return true;
            }
            if !out.is_empty() && (out.len() >= 64 || last.elapsed().as_millis() >= 150) {
                emit(std::mem::take(&mut out));
                last = std::time::Instant::now();
            }
            let name = e.file_name().to_string_lossy().to_string();
            if !hidden && name.starts_with('.') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            }
            if text.is_empty() && kinds.is_empty() {
                continue;
            }
            let Some(mut en) = Entry::from_path(&e.path()) else { continue };
            let hit = if glob { (kinds.is_empty() || kinds.iter().any(|k| crate::kinds::is_kind(k, &en))) && crate::fm::glob_match(&text, &en.name) } else { crate::kinds::matches(&en, &kinds, &text) };
            if hit {
                en.place = Some(d.clone());
                out.push(en);
                total += 1;
                if total >= MAX_HITS {
                    emit(std::mem::take(&mut out));
                    return true;
                }
            }
        }
    }
    emit(out);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> std::path::PathBuf {
        let r = neri_px::paths::private_tmp("search-test").unwrap();
        for d in ["a/deep/er", "b", ".hid"] {
            std::fs::create_dir_all(r.join(d)).unwrap();
        }
        for f in ["Sunset.png", "a/sunset-2.JPG", "a/deep/er/notes.txt", "a/deep/Sun.txt", "b/other.png", ".hid/sunset-secret.png"] {
            std::fs::write(r.join(f), f).unwrap();
        }
        std::os::unix::fs::symlink("..", r.join("a/deep/up")).unwrap();
        r
    }
    fn names(v: &[Entry]) -> Vec<String> {
        let mut n: Vec<String> = v.iter().map(|e| e.name.clone()).collect();
        n.sort();
        n
    }
    fn run(r: &Path, q: &str, hidden: bool) -> Vec<String> {
        names(&find(r, q, hidden, &AtomicBool::new(false)).0)
    }

    #[test]
    fn a_part_of_the_name_matches_at_any_depth_without_case_and_hidden_stays_hidden() {
        let r = tree();
        assert_eq!(run(&r, "sunset", false), ["Sunset.png", "sunset-2.JPG"]);
        assert_eq!(run(&r, "SUN", false), ["Sun.txt", "Sunset.png", "sunset-2.JPG"]);
        assert!(run(&r, "sunset", true).contains(&"sunset-secret.png".to_string()));
        assert_eq!(run(&r, "er", false), ["er", "other.png"], "folders are found too");
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn patterns_and_kinds_work_and_links_are_not_followed() {
        let r = tree();
        assert_eq!(run(&r, "*.txt", false), ["Sun.txt", "notes.txt"]);
        assert_eq!(run(&r, "s?n.txt", false), ["Sun.txt"], "the pattern covers the whole name");
        assert_eq!(run(&r, ":images", false), ["Sunset.png", "other.png", "sunset-2.JPG"]);
        assert_eq!(run(&r, "sunset :images", false), ["Sunset.png", "sunset-2.JPG"]);
        // «up» ведёт на папку выше: через неё ничего не повторяется и не зависает
        assert_eq!(run(&r, "notes", false), ["notes.txt"]);
        assert!(run(&r, "", false).is_empty(), "an empty query finds nothing");
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn the_stop_flag_ends_the_walk_and_the_hit_cap_is_reported() {
        let r = tree();
        let (v, cut) = find(&r, "s", false, &AtomicBool::new(true));
        assert!(v.is_empty() && !cut, "stopped before the first entry");
        let big = neri_px::paths::private_tmp("search-big").unwrap();
        for i in 0..(MAX_HITS + 50) {
            std::fs::write(big.join(format!("m{i}")), b"").unwrap();
        }
        let (v, cut) = find(&big, "m", false, &AtomicBool::new(false));
        assert_eq!((v.len(), cut), (MAX_HITS, true));
        let _ = (std::fs::remove_dir_all(r), std::fs::remove_dir_all(big));
    }

    #[test]
    fn a_missing_or_locked_folder_is_not_a_crash() {
        assert!(find(Path::new("/nonexistent-neri"), "a", false, &AtomicBool::new(false)).0.is_empty());
    }

    #[test]
    fn results_arrive_in_batches_while_the_walk_runs_and_add_up_to_the_same_set() {
        let r = neri_px::paths::private_tmp("search-stream").unwrap();
        for i in 0..200 {
            std::fs::write(r.join(format!("hit{i}")), b"").unwrap();
        }
        let mut batches: Vec<usize> = vec![];
        let mut all: Vec<String> = vec![];
        let cut = find_stream(&r, "hit", false, &AtomicBool::new(false), &mut |b| {
            batches.push(b.len());
            all.extend(b.into_iter().map(|e| e.name));
        });
        assert!(!cut);
        assert!(batches.len() >= 3, "{batches:?}");
        assert!(batches.iter().all(|&n| n <= 64));
        assert_eq!(all.len(), 200);
        let (one, _) = find(&r, "hit", false, &AtomicBool::new(false));
        assert_eq!(one.len(), 200);
        let _ = std::fs::remove_dir_all(r);
    }
}
