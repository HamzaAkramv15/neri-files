// Одинаковые файлы в папке и вложенных: сначала по размеру, потом по первому куску, потом по всему
// содержимому, а перед показом — побайтовая сверка. Ничего не удаляет: только показывает группы.

use crate::fsx::Entry;
use std::collections::HashMap;
use std::hash::Hasher;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// метка вида «одинаковые файлы» в `View::search`
pub const MARK: &str = "\u{1}dupes";
/// пустые файлы и совсем мелочь не считаем: у них «одинаковость» ничего не значит
const MIN_SIZE: u64 = 1;
/// больше стольких файлов не просматриваем
const MAX_FILES: usize = 300_000;

fn hash_of(p: &Path, limit: Option<usize>, stop: &AtomicBool) -> Option<u64> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut buf = vec![0u8; 64 << 10];
    let mut left = limit.unwrap_or(usize::MAX);
    while left > 0 {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let take = buf.len().min(left);
        let n = f.read(&mut buf[..take]).ok()?;
        if n == 0 {
            break;
        }
        h.write(&buf[..n]);
        left -= n;
    }
    Some(h.finish())
}

/// те же ли байты: хэш мог совпасть случайно
fn same_bytes(a: &Path, b: &Path, stop: &AtomicBool) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let (mut x, mut y) = (vec![0u8; 64 << 10], vec![0u8; 64 << 10]);
    loop {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        let (Some(n), Some(m)) = (read_full(&mut fa, &mut x), read_full(&mut fb, &mut y)) else { return false };
        if n != m || x[..n] != y[..m] {
            return false;
        }
        if n == 0 {
            return true;
        }
    }
}

fn read_full(f: &mut std::fs::File, buf: &mut [u8]) -> Option<usize> {
    let mut got = 0;
    while got < buf.len() {
        match f.read(&mut buf[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(_) => return None,
        }
    }
    Some(got)
}

/// (path, mtime, (device, inode)) of one candidate
type Cand = (PathBuf, i64, (u64, u64));

/// группы одинаковых файлов: (размер, пути); внутри — старые первыми, группы — крупные первыми
pub fn groups(dir: &Path, hidden: bool, stop: &AtomicBool) -> Vec<(u64, Vec<PathBuf>)> {
    use std::os::unix::fs::MetadataExt;
    let mut by_size: HashMap<u64, Vec<Cand>> = HashMap::new();
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0usize;
    'walk: while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            if stop.load(Ordering::Relaxed) || seen > MAX_FILES {
                break 'walk;
            }
            seen += 1;
            if !hidden && e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                if let Ok(m) = e.metadata() {
                    if m.len() >= MIN_SIZE {
                        by_size.entry(m.len()).or_default().push((e.path(), m.mtime(), (m.dev(), m.ino())));
                    }
                }
            }
        }
    }
    let mut out: Vec<(u64, Vec<PathBuf>)> = vec![];
    for (size, mut files) in by_size {
        // жёсткие ссылки — один и тот же файл, а не копии
        files.sort_by_key(|f| f.2);
        files.dedup_by_key(|f| f.2);
        if files.len() < 2 {
            continue;
        }
        let mut by_head: HashMap<u64, Vec<(PathBuf, i64)>> = HashMap::new();
        for (p, t, _) in files {
            if let Some(h) = hash_of(&p, Some(64 << 10), stop) {
                by_head.entry(h).or_default().push((p, t));
            }
        }
        for (_, cands) in by_head {
            if cands.len() < 2 {
                continue;
            }
            let mut by_full: HashMap<u64, Vec<(PathBuf, i64)>> = HashMap::new();
            for (p, t) in cands {
                if let Some(h) = hash_of(&p, None, stop) {
                    by_full.entry(h).or_default().push((p, t));
                }
            }
            for (_, mut same) in by_full {
                if same.len() < 2 {
                    continue;
                }
                same.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
                // сверка с первым: хэш мог совпасть случайно
                let first = same[0].0.clone();
                let mut grp = vec![first.clone()];
                for (p, _) in &same[1..] {
                    if same_bytes(&first, p, stop) {
                        grp.push(p.clone());
                    }
                }
                if grp.len() >= 2 {
                    out.push((size, grp));
                }
            }
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1[0].cmp(&b.1[0])));
    out
}

/// записи для окна: группы подряд, у каждой записи `group` — номер группы с 1
pub fn list(dir: &Path, hidden: bool, stop: &AtomicBool) -> Vec<Entry> {
    let mut out = vec![];
    for (i, (_, paths)) in groups(dir, hidden, stop).into_iter().enumerate() {
        for p in paths {
            if let Some(mut e) = Entry::from_path(&p) {
                e.place = p.parent().map(|d| d.to_path_buf());
                e.group = i as u32 + 1;
                out.push(e);
            }
        }
    }
    out
}

/// какие записи — лишние: все, кроме первой в каждой группе (самой старой)
pub fn extras(items: &[&Entry]) -> Vec<PathBuf> {
    let mut v = vec![];
    for (i, e) in items.iter().enumerate() {
        if e.group != 0 && i > 0 && items[i - 1].group == e.group {
            v.push(e.path.clone());
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(r: &Path, rel: &str, data: &[u8]) {
        let p = r.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, data).unwrap();
    }
    fn names(g: &[(u64, Vec<PathBuf>)], r: &Path) -> Vec<Vec<String>> {
        g.iter().map(|(_, v)| v.iter().map(|p| p.strip_prefix(r).unwrap().to_string_lossy().to_string()).collect()).collect()
    }

    #[test]
    fn copies_are_grouped_and_same_size_different_content_is_not() {
        let r = neri_px::paths::private_tmp("dupes").unwrap();
        put(&r, "a.txt", b"hello world");
        put(&r, "sub/copy.txt", b"hello world");
        put(&r, "sub/deeper/another.bin", b"hello world");
        put(&r, "same-size.txt", b"hello_world");
        put(&r, "unique.txt", b"x");
        put(&r, "empty1", b"");
        put(&r, "empty2", b"");
        let g = groups(&r, false, &AtomicBool::new(false));
        let n = names(&g, &r);
        assert_eq!(n.len(), 1, "{n:?}");
        let mut one = n[0].clone();
        one.sort();
        assert_eq!(one, ["a.txt", "sub/copy.txt", "sub/deeper/another.bin"]);
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn a_difference_after_the_first_chunk_is_found_and_the_oldest_comes_first() {
        let r = neri_px::paths::private_tmp("dupes-big").unwrap();
        let mut a = vec![7u8; 200_000];
        put(&r, "new.bin", &a);
        a[199_999] = 8;
        put(&r, "differs-at-the-end.bin", &a);
        put(&r, "old.bin", &vec![7u8; 200_000]);
        // старше всех
        let f = std::fs::File::options().write(true).open(r.join("old.bin")).unwrap();
        f.set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000)).unwrap();
        let g = groups(&r, false, &AtomicBool::new(false));
        assert_eq!(names(&g, &r), [["old.bin", "new.bin"]]);
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn hard_links_are_one_file_hidden_files_follow_the_setting_and_stop_works() {
        let r = neri_px::paths::private_tmp("dupes-hl").unwrap();
        put(&r, "a", b"data");
        std::fs::hard_link(r.join("a"), r.join("b")).unwrap();
        assert!(groups(&r, false, &AtomicBool::new(false)).is_empty(), "two names of one file are not copies");
        put(&r, ".h", b"data");
        assert!(groups(&r, false, &AtomicBool::new(false)).is_empty());
        assert_eq!(groups(&r, true, &AtomicBool::new(false)).len(), 1);
        assert!(groups(&r, true, &AtomicBool::new(true)).is_empty());
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn extras_are_everything_but_the_first_of_each_group() {
        let r = neri_px::paths::private_tmp("dupes-extras").unwrap();
        put(&r, "a1", b"aaa");
        put(&r, "a2", b"aaa");
        put(&r, "a3", b"aaa");
        put(&r, "b1", b"bbbb");
        put(&r, "b2", b"bbbb");
        let l = list(&r, false, &AtomicBool::new(false));
        assert_eq!(l.len(), 5);
        let refs: Vec<&Entry> = l.iter().collect();
        let x = extras(&refs);
        assert_eq!(x.len(), 3, "5 files in 2 groups: 3 extras");
        assert!(!x.contains(&l[0].path) && !x.contains(&l[2].path), "the first of a group is kept");
        let _ = std::fs::remove_dir_all(r);
    }
}
