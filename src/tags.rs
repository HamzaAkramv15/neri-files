// Цветные метки на файлах: свой маленький файл ~/.config/neri/files-tags.json (путь → номер цвета 1…5).
// Метка привязана к пути: после переименования или переноса вне Files она пропадает; исчезнувшие файлы
// при чтении отбрасываются. Файл приватный (0600).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// запись целиком через временный файл с правами 0600
fn write_private(f: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = f.with_extension("json.tmp~");
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    o.write_all(text.as_bytes())?;
    o.sync_all()?;
    std::fs::rename(&tmp, f)
}

/// цвета меток (как у меток в других менеджерах — не зависят от темы)
pub const COLORS: [u32; 5] = [0xe5484d, 0xf5a524, 0x46a758, 0x3e8ef7, 0x8e4ec6];
pub const NAMES: [&str; 5] = ["красная", "оранжевая", "зелёная", "синяя", "фиолетовая"];

#[derive(Default)]
pub struct Tags {
    map: HashMap<PathBuf, u8>,
    file: Option<PathBuf>,
}

impl Tags {
    pub fn load() -> Tags {
        let file = crate::paths::config_dir().join("neri/files-tags.json");
        let mut t = Tags::from_file(&file);
        t.file = Some(file);
        t
    }

    pub fn from_file(file: &Path) -> Tags {
        let map: HashMap<String, u8> = crate::paths::read_capped(file, 4 << 20).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // пропавшие файлы и неверные номера — прочь
        let map = map.into_iter().filter(|(p, n)| (1..=COLORS.len() as u8).contains(n) && Path::new(p).is_absolute() && std::fs::symlink_metadata(p).is_ok()).map(|(p, n)| (PathBuf::from(p), n)).collect();
        Tags { map, file: Some(file.to_path_buf()) }
    }

    pub fn get(&self, p: &Path) -> Option<u8> {
        self.map.get(p).copied()
    }

    /// поставить (None — снять); Err — не удалось записать
    pub fn set(&mut self, paths: &[PathBuf], tag: Option<u8>) -> Result<(), String> {
        for p in paths {
            match tag {
                Some(n) if (1..=COLORS.len() as u8).contains(&n) => {
                    self.map.insert(p.clone(), n);
                }
                _ => {
                    self.map.remove(p);
                }
            }
        }
        self.save()
    }

    fn save(&self) -> Result<(), String> {
        let Some(f) = &self.file else { return Ok(()) };
        let m: std::collections::BTreeMap<String, u8> = self.map.iter().map(|(p, n)| (p.to_string_lossy().to_string(), *n)).collect();
        let text = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        write_private(f, &text).map_err(|e| crate::fsx::err_text(&e))
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_survive_a_restart_are_private_and_drop_missing_files_and_bad_numbers() {
        use std::os::unix::fs::PermissionsExt;
        let d = neri_px::paths::private_tmp("tags").unwrap();
        let (a, b) = (d.join("a.txt"), d.join("b.txt"));
        std::fs::write(&a, "x").unwrap();
        std::fs::write(&b, "x").unwrap();
        let f = d.join("cfg/tags.json");
        let mut t = Tags { map: HashMap::new(), file: Some(f.clone()) };
        t.set(&[a.clone(), b.clone()], Some(3)).unwrap();
        t.set(&[b.clone()], Some(1)).unwrap();
        assert_eq!((t.get(&a), t.get(&b)), (Some(3), Some(1)));
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600, "the file is private");
        let back = Tags::from_file(&f);
        assert_eq!((back.get(&a), back.get(&b)), (Some(3), Some(1)));
        // файл исчез — метка не читается; номер вне диапазона — тоже
        std::fs::remove_file(&b).unwrap();
        std::fs::write(&f, format!("{{\"{}\":2,\"{}\":9,\"relative\":1}}", a.display(), a.with_file_name("c").display())).unwrap();
        std::fs::write(a.with_file_name("c"), "x").unwrap();
        let back = Tags::from_file(&f);
        assert_eq!((back.get(&a), back.get(&a.with_file_name("c")), back.len()), (Some(2), None, 1));
        // снять
        let mut back = back;
        back.set(&[a.clone()], None).unwrap();
        assert_eq!(Tags::from_file(&f).len(), 0);
        // мусор вместо файла — пусто, без паники
        std::fs::write(&f, "not json").unwrap();
        assert_eq!(Tags::from_file(&f).len(), 0);
        assert_eq!(Tags::from_file(&d.join("nope.json")).len(), 0);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn setting_a_wrong_number_clears_the_tag_instead_of_storing_garbage() {
        let mut t = Tags::default();
        let p = PathBuf::from("/x");
        t.set(&[p.clone()], Some(2)).unwrap();
        t.set(&[p.clone()], Some(77)).unwrap();
        assert_eq!(t.get(&p), None);
    }
}
