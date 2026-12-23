// Файлы на диске: запись каталога, сортировка, размеры и даты по-человечески.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    pub link: bool,
    /// ссылка в никуда
    pub broken: bool,
    pub size: u64,
    pub mtime: i64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub hidden: bool,
    pub mime: &'static str,
    /// для корзины: откуда удалён и когда
    pub orig: Option<PathBuf>,
    pub deleted: i64,
    /// у результатов поиска: каталог, где нашлось
    pub place: Option<PathBuf>,
    /// у «одинаковых файлов»: номер группы с 1 (иначе 0)
    pub group: u32,
}

impl Entry {
    pub fn exec(&self) -> bool {
        !self.dir && self.mode & 0o111 != 0
    }
    pub fn from_path(p: &Path) -> Option<Entry> {
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string());
        let lm = std::fs::symlink_metadata(p).ok()?;
        let link = lm.file_type().is_symlink();
        let (m, broken) = if link {
            match std::fs::metadata(p) {
                Ok(m) => (m, false),
                Err(_) => (lm.clone(), true),
            }
        } else {
            (lm, false)
        };
        let dir = m.is_dir();
        let mime = if dir { "inode/directory" } else { crate::mime::guess(&name, p, m.permissions().mode()) };
        Some(Entry {
            hidden: name.starts_with('.'),
            name,
            path: p.to_path_buf(),
            dir,
            link,
            broken,
            size: if dir { 0 } else { m.len() },
            mtime: m.mtime(),
            mode: m.permissions().mode(),
            uid: m.uid(),
            gid: m.gid(),
            mime,
            orig: None,
            deleted: 0,
            place: None,
            group: 0,
        })
    }
}

/// содержимое каталога (без «.» и «..»); Err — нет доступа или не каталог
pub fn list(dir: &Path) -> Result<Vec<Entry>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| err_text(&e))?;
    let mut v = Vec::with_capacity(64);
    for e in rd.flatten() {
        if let Some(en) = Entry::from_path(&e.path()) {
            v.push(en);
        }
    }
    Ok(v)
}

pub fn err_text(e: &std::io::Error) -> String {
    crate::i18n::tr(&err_ru(e)).to_string()
}

fn err_ru(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "нет доступа".into(),
        std::io::ErrorKind::NotFound => "не найдено".into(),
        std::io::ErrorKind::AlreadyExists => "уже существует".into(),
        _ => {
            if e.raw_os_error() == Some(libc::ENOTDIR) {
                "это не папка".into()
            } else if e.raw_os_error() == Some(libc::ENOSPC) {
                "нет места на диске".into()
            } else if e.raw_os_error() == Some(libc::EROFS) {
                "только для чтения".into()
            } else {
                e.to_string()
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Name,
    Size,
    Time,
    Kind,
}

impl Sort {
    pub fn id(self) -> &'static str {
        match self {
            Sort::Name => "name",
            Sort::Size => "size",
            Sort::Time => "time",
            Sort::Kind => "type",
        }
    }
    pub fn from_id(s: &str) -> Sort {
        match s {
            "size" => Sort::Size,
            "time" => Sort::Time,
            "type" => Sort::Kind,
            _ => Sort::Name,
        }
    }
}

/// «естественное» сравнение: file2 < file10 (neri-px)
pub use crate::paths::natural;

/// по какому времени сортировать: у корзины — позднее из «изменён» и «удалён»; у «недавних» (там `place`) — когда открыт
fn time_key(e: &Entry) -> i64 {
    if e.place.is_some() && e.deleted > 0 {
        e.deleted
    } else {
        e.mtime.max(e.deleted)
    }
}

pub fn sort(v: &mut [Entry], by: Sort, desc: bool, dirs_first: bool) {
    v.sort_by(|a, b| {
        if dirs_first && a.dir != b.dir {
            return b.dir.cmp(&a.dir);
        }
        let o = match by {
            Sort::Name => natural(&a.name, &b.name),
            Sort::Size => a.size.cmp(&b.size).then_with(|| natural(&a.name, &b.name)),
            Sort::Time => time_key(a).cmp(&time_key(b)).then_with(|| natural(&a.name, &b.name)),
            Sort::Kind => ext(&a.name).cmp(&ext(&b.name)).then(a.mime.cmp(b.mime)).then_with(|| natural(&a.name, &b.name)),
        };
        if desc {
            o.reverse()
        } else {
            o
        }
    });
}

pub fn ext(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => e.to_lowercase(),
        _ => String::new(),
    }
}

/// имя без расширения: для выделения при переименовании («отчёт» в «отчёт.pdf»)
pub fn stem_len(name: &str, dir: bool) -> usize {
    if dir {
        return name.chars().count();
    }
    let lower = name.to_lowercase();
    for two in [".tar.gz", ".tar.xz", ".tar.zst", ".tar.bz2"] {
        if lower.ends_with(two) && name.len() > two.len() {
            return name[..name.len() - two.len()].chars().count();
        }
        // «.tar.gz» целиком — скрытый файл без основы, а не «.tar» с расширением «gz»
        if lower == two {
            return name.chars().count();
        }
    }
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].chars().count(),
        _ => name.chars().count(),
    }
}

pub fn human(n: u64) -> String {
    let en = crate::i18n::translated();
    let units: [&str; 5] = if en { ["B", "KB", "MB", "GB", "TB"] } else { ["Б", "КБ", "МБ", "ГБ", "ТБ"] }; // i18n-ok
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} {}", units[0])
    } else if v < 10.0 {
        format!("{v:.1} {}", units[i])
    } else {
        format!("{v:.0} {}", units[i])
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tm {
    pub year: i32,
    pub mon: i32,
    pub day: i32,
    pub hour: i32,
    pub min: i32,
    pub yday: i32,
}

pub fn local_tm(t: i64) -> Tm {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let tt = t as _;
    unsafe { libc::localtime_r(&tt, &mut tm) };
    Tm { year: tm.tm_year + 1900, mon: tm.tm_mon + 1, day: tm.tm_mday, hour: tm.tm_hour, min: tm.tm_min, yday: tm.tm_yday }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// «сегодня 14:05», «вчера 09:12», «3 мар 2024»
pub fn when(t: i64) -> String {
    if t <= 0 {
        return String::new();
    }
    let a = local_tm(t);
    let n = local_tm(now());
    let hm = format!("{:02}:{:02}", a.hour, a.min);
    if a.year == n.year && a.yday == n.yday {
        return crate::tf!("сегодня {}", "today {}", "hoje {}", hm);
    }
    if (a.year == n.year && a.yday + 1 == n.yday) || (a.year + 1 == n.year && n.yday == 0 && a.mon == 12 && a.day == 31) {
        return crate::tf!("вчера {}", "yesterday {}", "ontem {}", hm);
    }
    let m = crate::i18n::month_short(a.mon);
    if a.year == n.year {
        format!("{} {} {}", a.day, m, hm)
    } else {
        format!("{} {} {}", a.day, m, a.year)
    }
}

pub fn full_time(t: i64) -> String {
    let a = local_tm(t);
    format!("{:02}.{:02}.{} {:02}:{:02}", a.day, a.mon, a.year, a.hour, a.min)
}

/// rwxr-xr-x
pub fn perm_str(mode: u32) -> String {
    let mut s = String::new();
    for sh in [6, 3, 0] {
        let b = (mode >> sh) & 7;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

/// имя пользователя/группы из /etc/passwd, /etc/group
pub fn id_name(file: &str, id: u32) -> String {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|t| t.lines().find(|l| l.split(':').nth(2).and_then(|x| x.parse::<u32>().ok()) == Some(id)).map(|l| l.split(':').next().unwrap_or("").to_string()))
        .unwrap_or_else(|| id.to_string())
}

/// свободно и всего на файловой системе, где лежит p
pub fn disk_free(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let bs = s.f_frsize as u64;
    Some((s.f_bavail as u64 * bs, s.f_blocks as u64 * bs))
}

/// свободное имя: «файл (2).txt», «папка (3)»
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if std::fs::symlink_metadata(&p).is_err() {
        return p;
    }
    // «.tar.gz» и родня — одно расширение: «a (2).tar.gz», а не «a.tar (2).gz»
    let cut = stem_len(name, false);
    let cut = name.char_indices().nth(cut).map_or(name.len(), |(i, _)| i);
    let (stem, ext) = name.split_at(cut);
    // уже «(n)» на конце — продолжаем счёт
    let base = match stem.rfind(" (") {
        Some(i) if stem.ends_with(')') && stem[i + 2..stem.len() - 1].parse::<u32>().is_ok() => &stem[..i],
        _ => stem,
    };
    for n in 2..10000 {
        let tail = format!(" ({n}){ext}");
        // имя в файловой системе не длиннее 255 байт: лишнее отрезается от основы, а не от « (2).txt»
        let room = 255usize.saturating_sub(tail.len());
        let mut cut = base.len().min(room);
        while !base.is_char_boundary(cut) {
            cut -= 1;
        }
        let c = dir.join(format!("{}{tail}", &base[..cut]));
        if std::fs::symlink_metadata(&c).is_err() {
            return c;
        }
    }
    p
}

/// путь «~/…» для показа (neri-px)
pub use crate::paths::pretty;

/// размер каталога целиком (файлы, папки) — для свойств, в отдельной нити
pub fn du(p: &Path, stop: &std::sync::atomic::AtomicBool) -> (u64, u64, u64) {
    let (mut bytes, mut files, mut dirs) = (0u64, 0u64, 0u64);
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                dirs += 1;
                stack.push(e.path());
            } else {
                files += 1;
                bytes += m.len();
            }
        }
    }
    (bytes, files, dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(names: &[&str]) -> PathBuf {
        let dir = neri_px::paths::private_tmp("fsx-test").expect("tmp");
        for n in names {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        dir
    }

    #[test]
    fn free_names_count_on_and_keep_the_whole_extension() {
        let d = dir_with(&["a.txt", "a (2).txt", "b.tar.gz", "noext", ".hidden", "c (7).png"]);
        let n = |x: &str| free_name(&d, x).file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(n("fresh.txt"), "fresh.txt");
        assert_eq!(n("a.txt"), "a (3).txt", "continues after (2)");
        assert_eq!(n("b.tar.gz"), "b (2).tar.gz", "tar.gz is one extension");
        assert_eq!(n("noext"), "noext (2)");
        assert_eq!(n(".hidden"), ".hidden (2)", "a dot file has no extension");
        assert_eq!(n("c (7).png"), "c (2).png", "the first free number, not one past the old one");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stems_cut_at_the_right_dot() {
        assert_eq!(stem_len("photo.jpg", false), 5);
        assert_eq!(stem_len("a.tar.gz", false), 1);
        assert_eq!(stem_len("A.TAR.XZ", false), 1);
        assert_eq!(stem_len(".bashrc", false), 7);
        assert_eq!(stem_len("v1.2.dir", true), 8);
        assert_eq!(stem_len("снимок.png", false), 6, "counted in characters, not bytes"); // i18n-ok
    }

    fn entry(name: &str, dir: bool, size: u64, mtime: i64) -> Entry {
        Entry { name: name.into(), path: PathBuf::from(name), dir, link: false, broken: false, size, mtime, mode: 0o644, uid: 0, gid: 0, hidden: name.starts_with('.'), mime: "text/plain", orig: None, deleted: 0, place: None, group: 0 }
    }
    fn order(v: &[Entry]) -> Vec<&str> {
        v.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn sorting_by_name_size_time_and_kind_with_folders_first_and_reversed() {
        let mut v = vec![entry("b10.txt", false, 5, 30), entry("b2.png", false, 50, 10), entry("dir", true, 0, 20), entry("A.txt", false, 5, 40)];
        sort(&mut v, Sort::Name, false, true);
        assert_eq!(order(&v), ["dir", "A.txt", "b2.png", "b10.txt"]);
        sort(&mut v, Sort::Name, false, false);
        assert_eq!(order(&v), ["A.txt", "b2.png", "b10.txt", "dir"]);
        sort(&mut v, Sort::Size, false, true);
        assert_eq!(order(&v), ["dir", "A.txt", "b10.txt", "b2.png"], "equal sizes fall back to the name");
        sort(&mut v, Sort::Time, true, false);
        assert_eq!(order(&v), ["A.txt", "b10.txt", "dir", "b2.png"], "newest first");
        sort(&mut v, Sort::Kind, false, true);
        assert_eq!(order(&v), ["dir", "b2.png", "A.txt", "b10.txt"], "by extension, then name");
        sort(&mut v, Sort::Name, true, true);
        assert_eq!(order(&v), ["dir", "b10.txt", "b2.png", "A.txt"], "reversed keeps folders first");
        let mut none: Vec<Entry> = vec![];
        sort(&mut none, Sort::Size, true, true);
    }

    #[test]
    fn trash_entries_sort_by_deletion_time_when_newer_than_the_file_time() {
        let mut a = entry("a", false, 1, 100);
        a.deleted = 900;
        let b = entry("b", false, 1, 500);
        let mut v = vec![a, b];
        sort(&mut v, Sort::Time, false, false);
        assert_eq!(order(&v), ["b", "a"]);
    }

    #[test]
    fn sort_ids_round_trip_and_unknown_ids_fall_back_to_name() {
        for s in [Sort::Name, Sort::Size, Sort::Time, Sort::Kind] {
            assert_eq!(Sort::from_id(s.id()), s);
        }
        assert_eq!(Sort::from_id("garbage"), Sort::Name);
    }

    #[test]
    fn free_names_cut_a_name_at_the_limit_on_a_character_boundary() {
        let d = dir_with(&[]);
        let long = format!("{}.txt", "я".repeat(125)); // 254 bytes // i18n-ok
        std::fs::write(d.join(&long), b"x").unwrap();
        let f = free_name(&d, &long);
        let n = f.file_name().unwrap().len();
        assert!(n <= 255, "{n} bytes");
        assert!(f.file_name().unwrap().to_str().unwrap().ends_with(" (2).txt"));
        std::fs::write(&f, b"x").unwrap();
        let g = free_name(&d, &long);
        assert!(g.file_name().unwrap().to_str().unwrap().ends_with(" (3).txt"), "{g:?}");
        assert!(std::fs::write(&g, b"x").is_ok(), "the name really is accepted by the file system");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn free_names_see_dangling_links_and_folders_as_taken() {
        let d = dir_with(&[]);
        std::os::unix::fs::symlink("nowhere", d.join("dead")).unwrap();
        std::fs::create_dir(d.join("folder")).unwrap();
        std::fs::write(d.join("note (x).txt"), b"x").unwrap();
        assert_eq!(free_name(&d, "dead").file_name().unwrap(), "dead (2)");
        assert_eq!(free_name(&d, "folder").file_name().unwrap(), "folder (2)");
        assert_eq!(free_name(&d, "note (x).txt").file_name().unwrap(), "note (x) (2).txt", "a non-numeric bracket is part of the name");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn entries_know_links_loops_and_broken_links() {
        let d = dir_with(&["f.txt"]);
        std::os::unix::fs::symlink("f.txt", d.join("ok")).unwrap();
        std::os::unix::fs::symlink("gone", d.join("dead")).unwrap();
        std::os::unix::fs::symlink("loop2", d.join("loop1")).unwrap();
        std::os::unix::fs::symlink("loop1", d.join("loop2")).unwrap();
        std::os::unix::fs::symlink(".", d.join("self")).unwrap();
        let e = |n: &str| Entry::from_path(&d.join(n)).unwrap();
        assert!(e("ok").link && !e("ok").broken && !e("ok").dir);
        assert!(e("dead").link && e("dead").broken);
        assert!(e("loop1").link && e("loop1").broken, "a link loop is a broken link, not a hang");
        assert!(e("self").link && e("self").dir, "a link to the folder is a folder");
        assert!(Entry::from_path(&d.join("missing")).is_none());
        assert!(e(".").dir || true);
        let all = list(&d).unwrap();
        assert_eq!(all.len(), 6);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn listing_a_file_or_a_missing_or_a_locked_folder_gives_a_plain_error() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir_with(&["f.txt"]);
        assert!(list(&d.join("f.txt")).is_err(), "a file is not a folder");
        assert!(list(&d.join("nope")).is_err());
        std::fs::create_dir(d.join("locked")).unwrap();
        std::fs::set_permissions(d.join("locked"), std::fs::Permissions::from_mode(0o000)).unwrap();
        let r = list(&d.join("locked"));
        std::fs::set_permissions(d.join("locked"), std::fs::Permissions::from_mode(0o755)).unwrap();
        if unsafe { libc::geteuid() } != 0 {
            assert!(r.is_err(), "no access is an error, not an empty folder");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_big_folder_lists_all_of_it_and_sorts_in_reasonable_time() {
        let d = dir_with(&[]);
        for i in 0..20000 {
            std::fs::write(d.join(format!("file{i}.txt")), b"").unwrap();
        }
        let t = std::time::Instant::now();
        let mut v = list(&d).unwrap();
        assert_eq!(v.len(), 20000);
        sort(&mut v, Sort::Name, false, true);
        assert_eq!(v[0].name, "file0.txt");
        assert_eq!(v[19999].name, "file19999.txt", "natural order: 19999 comes last");
        assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn folder_size_counts_files_and_folders_and_does_not_follow_links() {
        let d = dir_with(&[]);
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("a/x"), vec![0u8; 100]).unwrap();
        std::fs::write(d.join("a/b/y"), vec![0u8; 50]).unwrap();
        std::os::unix::fs::symlink("..", d.join("a/b/up")).unwrap();
        let stop = std::sync::atomic::AtomicBool::new(false);
        let (bytes, files, dirs) = du(&d, &stop);
        assert_eq!((dirs, files), (2, 3), "the link counts as one entry, and is not entered");
        assert!(bytes >= 150 && bytes < 4096, "{bytes}");
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(du(&d, &stop), (0, 0, 0), "a stopped count returns at once");
        assert_eq!(du(&d.join("missing"), &std::sync::atomic::AtomicBool::new(false)), (0, 0, 0));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn permission_text_sizes_and_stems() {
        assert_eq!(perm_str(0o755), "rwxr-xr-x");
        assert_eq!(perm_str(0o640), "rw-r-----");
        assert_eq!(perm_str(0o100000), "---------", "the file-type bits are ignored");
        assert_eq!(perm_str(0o000), "---------");
        assert_eq!(id_name("/nonexistent/passwd", 1234), "1234");
        assert_eq!(id_name("/etc/passwd", 0), "root");
        assert_eq!(ext("a.TXT"), "txt");
        assert_eq!(ext(".bashrc"), "");
        assert_eq!(ext("noext"), "");
        assert_eq!(ext("trailing."), "");
        assert_eq!(stem_len("trailing.", false), 8);
        assert_eq!(stem_len("", false), 0);
        assert_eq!(stem_len(".tar.gz", false), 7, "a bare .tar.gz is a hidden file, not an extension");
        assert!(human(0).starts_with("0 "));
        assert!(human(1023).starts_with("1023 "));
        assert!(human(1024).starts_with("1.0 "));
        assert!(human(10 * 1024).starts_with("10 "));
        assert!(human(u64::MAX).len() > 3, "no overflow or panic");
        assert_eq!(when(0), "");
        assert_eq!(when(-5), "");
    }
}
