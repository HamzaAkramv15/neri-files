// Файлы: переходы (папка, назад, вперёд, вверх, корзина), выделение (щелчок, Ctrl/Shift,
// стрелки, рамка) и переименование на месте. Состояние — в fm.rs.

use crate::fm::*;
use crate::fsx;
use crate::ui::Field;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;

impl Fm {
    // ── переходы ───────────────────────────────────────────────────────────
    pub fn go(&mut self, dir: PathBuf) {
        let dir = if dir.as_os_str().is_empty() { crate::paths::home() } else { dir };
        if !dir.is_dir() {
            self.toast(crate::tf!("нет такой папки: {}", "no such folder: {}", "pasta inexistente: {}", dir.display()));
            return;
        }
        let v = self.vm();
        if v.dir == dir && !v.trash && v.search.is_none() {
            return;
        }
        let prev = v.dir.clone();
        let was_special = v.trash || v.search.is_some();
        if !was_special {
            v.back.push(prev.clone());
        }
        v.fwd.clear();
        self.enter(dir, Some(prev));
    }

    /// сменить папку панели без истории; select — что выделить (выход вверх: папку, откуда пришли)
    pub(crate) fn enter(&mut self, dir: PathBuf, select: Option<PathBuf>) {
        let v = self.vm();
        v.dir = dir;
        v.trash = false;
        v.search = None;
        v.all.clear();
        v.items.clear();
        v.sel.clear();
        v.cur = None;
        v.anchor = None;
        v.scroll = 0.0;
        v.target = 0.0;
        v.filter.clear();
        v.rename = None;
        v.fresh.clear();
        v.pending_sel = select.into_iter().collect();
        self.filter_f.clear();
        if self.focus == Focus::Filter {
            self.focus = Focus::Content;
        }
        if let Some(w) = &self.worker {
            w.clear();
        }
        let keep: HashSet<PathBuf> = self.tabs.iter().flat_map(|t| t.panes.iter().map(|p| p.dir.clone())).collect();
        self.thumbs.retain(|(p, _), _| p.parent().map(|d| keep.contains(d)).unwrap_or(false));
        self.thumb_bytes = self.thumbs.values().map(|t| if let Thumb::Ready(i, _) = t { i.px.len() * 4 } else { 0 }).sum();
        self.load_active();
        self.fx.push(Fx::Title(self.title()));
        if let Some(p) = &mut self.pick {
            p.overwrite = None;
        }
    }

    /// место боковой панели: корзина (её папка files) — особым видом, остальное — как папка
    pub fn go_place(&mut self, p: PathBuf) {
        if p == crate::trash::home_trash().join("files") {
            self.go_trash();
        } else {
            self.go(p);
        }
    }

    /// место — в новой вкладке (корзина тоже)
    pub fn open_place_tab(&mut self, p: PathBuf) {
        if p == crate::trash::home_trash().join("files") {
            self.open_tab(crate::paths::home());
            self.go_trash();
        } else if p.is_dir() {
            self.open_tab(p);
        }
    }

    /// «недавние»: список из recently-used.xbel в окне панели (как поиск: назад и вверх возвращают в папку)
    pub fn go_recent(&mut self) {
        self.go_listing(crate::recent::MARK.into());
    }

    /// поиск по имени в этой папке и вложенных; результаты — список, как у «недавних»
    pub fn go_search(&mut self, q: String) {
        let q = q.trim().to_string();
        if q.is_empty() || q == crate::recent::MARK {
            return;
        }
        self.go_listing(q);
    }

    pub(crate) fn go_listing(&mut self, search: String) {
        let v = self.vm();
        if !v.trash && v.search.is_none() {
            v.back.push(v.dir.clone());
        }
        v.trash = false;
        v.search = Some(search);
        v.all.clear();
        v.items.clear();
        v.sel.clear();
        v.cur = None;
        v.scroll = 0.0;
        v.target = 0.0;
        v.rename = None;
        v.filter.clear();
        self.filter_f.clear();
        self.load_active();
        self.fx.push(Fx::Title(self.title()));
    }

    pub fn go_trash(&mut self) {
        let v = self.vm();
        if !v.trash && v.search.is_none() {
            v.back.push(v.dir.clone());
        }
        v.trash = true;
        v.search = None;
        v.all.clear();
        v.items.clear();
        v.sel.clear();
        v.cur = None;
        v.scroll = 0.0;
        v.target = 0.0;
        v.rename = None;
        self.load_active();
        self.fx.push(Fx::Title(self.title()));
    }

    pub fn back(&mut self) {
        let v = self.vm();
        if v.trash || v.search.is_some() {
            let d = v.dir.clone();
            self.enter(d, None);
            return;
        }
        if let Some(p) = v.back.pop() {
            let cur = v.dir.clone();
            v.fwd.push(cur.clone());
            self.enter(p, Some(cur));
        }
    }

    pub fn forward(&mut self) {
        let v = self.vm();
        if let Some(p) = v.fwd.pop() {
            let cur = v.dir.clone();
            v.back.push(cur);
            self.enter(p, None);
        }
    }

    pub fn up(&mut self) {
        let v = self.vm();
        if v.trash || v.search.is_some() {
            let d = v.dir.clone();
            self.enter(d, None);
            return;
        }
        if let Some(p) = v.dir.parent().map(|p| p.to_path_buf()) {
            let cur = v.dir.clone();
            v.back.push(cur.clone());
            v.fwd.clear();
            self.enter(p, Some(cur));
        }
    }

    // ── выделение ──────────────────────────────────────────────────────────
    pub fn click_item(&mut self, i: usize, ctrl: bool, shift: bool) {
        let v = self.vm();
        let Some(path) = v.item(i).map(|e| e.path.clone()) else { return };
        if shift {
            let a = v.anchor.or(v.cur).unwrap_or(i);
            let (lo, hi) = (a.min(i), a.max(i));
            if !ctrl {
                v.sel.clear();
            }
            for k in lo..=hi {
                if let Some(e) = v.item(k) {
                    let p = e.path.clone();
                    v.sel.insert(p);
                }
            }
        } else if ctrl {
            if !v.sel.remove(&path) {
                v.sel.insert(path);
            }
            v.anchor = Some(i);
        } else {
            if !v.sel.contains(&path) {
                v.sel.clear();
                v.sel.insert(path);
            }
            v.anchor = Some(i);
        }
        v.cur = Some(i);
    }

    pub fn select_only(&mut self, i: usize) {
        let v = self.vm();
        if let Some(p) = v.item(i).map(|e| e.path.clone()) {
            v.sel.clear();
            v.sel.insert(p);
            v.cur = Some(i);
            v.anchor = Some(i);
        }
    }

    pub fn move_cursor(&mut self, d: i32, shift: bool, ctrl: bool) {
        let v = self.vm();
        let n = v.items.len() as i32;
        if n == 0 {
            return;
        }
        let c = v.cur.map(|c| c as i32).unwrap_or(-1);
        let to = if c < 0 { if d > 0 { 0 } else { n - 1 } } else { (c + d).clamp(0, n - 1) };
        let to = to as usize;
        if shift {
            // после фильтра или перечитывания папки якорь мог остаться за концом списка
            let a = v.anchor.unwrap_or(c.max(0) as usize).min(n as usize - 1);
            v.anchor = Some(a);
            v.sel.clear();
            for k in a.min(to)..=a.max(to) {
                if let Some(p) = v.item(k).map(|e| e.path.clone()) {
                    v.sel.insert(p);
                }
            }
            v.cur = Some(to);
        } else if ctrl {
            v.cur = Some(to);
        } else {
            v.cur = Some(to);
            v.anchor = Some(to);
            v.sel.clear();
            if let Some(p) = v.item(to).map(|e| e.path.clone()) {
                v.sel.insert(p);
            }
        }
        self.reveal_cursor();
    }

    /// прокрутить так, чтобы курсор был виден
    pub fn reveal_cursor(&mut self) {
        let mode = self.mode();
        let v = self.vm();
        let Some(c) = v.cur else { return };
        let g = v.geo.get();
        if g.ch <= 0 {
            return;
        }
        let (y0, y1) = match mode {
            Mode::Grid => {
                let row = c as i32 / g.cols.max(1);
                (row * g.ch, row * g.ch + g.ch)
            }
            Mode::List => (c as i32 * g.ch, c as i32 * g.ch + g.ch),
        };
        let vis = (g.area.h - g.top).max(g.ch);
        if (y0 as f32) < v.target {
            v.target = y0 as f32;
        } else if y1 as f32 > v.target + vis as f32 {
            v.target = (y1 - vis) as f32;
        }
        if v.target < 0.0 {
            v.target = 0.0;
        }
    }

    pub fn band_select(&mut self, ctrl: bool, base: &HashSet<PathBuf>) {
        let mode = self.mode();
        let v = self.vm();
        let Some((x0, y0, x1, y1)) = v.band else { return };
        let (ax, bx) = (x0.min(x1), x0.max(x1));
        let (ay, by) = (y0.min(y1), y0.max(y1));
        let g = v.geo.get();
        let mut sel: HashSet<PathBuf> = if ctrl { base.clone() } else { HashSet::new() };
        for (i, &k) in v.items.iter().enumerate() {
            let r = item_rect(mode, &g, i);
            let hit = (r.x as f64) < bx && (r.right() as f64) > ax && (r.y as f64) < by && (r.bottom() as f64) > ay;
            if hit {
                let p = v.all[k].path.clone();
                if ctrl && base.contains(&p) {
                    sel.remove(&p);
                } else {
                    sel.insert(p);
                }
            }
        }
        v.sel = sel;
    }

    // ── переименование на месте ────────────────────────────────────────────
    pub fn start_rename(&mut self) {
        // несколько выделенных — пакетное переименование
        let many: Vec<(PathBuf, bool)> = {
            let v = self.v();
            if v.trash { vec![] } else { v.selected().iter().map(|e| (e.path.clone(), e.dir)).collect() }
        };
        if many.len() >= 2 {
            let f = (0..4).map(|_| Field::default()).collect();
            self.dlg = Some((Dlg::Batch { items: many, f, field: 0, case: crate::batch::Case::Keep, num: crate::batch::Num::Off, err: String::new() }, Instant::now()));
            return;
        }
        let v = self.vm();
        if v.trash {
            return;
        }
        let Some(e) = v.cur_entry().cloned().or_else(|| v.selected().first().cloned().cloned()) else { return };
        let mut f = Field::default();
        f.set(&e.name);
        f.cur = fsx::stem_len(&e.name, e.dir);
        v.rename = Some(Rename { path: e.path.clone(), f, fresh: true });
    }

    pub fn finish_rename(&mut self) {
        let v = self.vm();
        let Some(r) = v.rename.take() else { return };
        let name = r.f.text.trim().to_string();
        let old = r.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if name.is_empty() || name == old {
            return;
        }
        if name.contains('/') {
            self.toast(crate::i18n::tr("в имени не может быть «/»"));
            return;
        }
        let to = r.path.with_file_name(&name);
        // на vfat/exfat «a.txt» и «A.txt» — одно имя: переименование только регистра допустимо, это тот же файл
        let ino = |p: &std::path::Path| std::fs::symlink_metadata(p).ok().map(|m| { use std::os::unix::fs::MetadataExt; (m.dev(), m.ino()) });
        if std::fs::symlink_metadata(&to).is_ok() && !case_only_rename(&old, &name, ino(&r.path) == ino(&to)) {
            self.toast(crate::tf!("«{}» уже есть", "“{}” already exists", "“{}” já existe", name));
            return;
        }
        match std::fs::rename(&r.path, &to) {
            Ok(()) => {
                self.undo.push(Undo::Renamed(r.path.clone(), to.clone()));
                self.vm().pending_sel = vec![to];
                let d = self.v().dir.clone();
                self.reload_all_of(&d);
            }
            Err(e) => self.toast(fsx::err_text(&e)),
        }
    }
}

/// переименование только регистра на файловой системе, где «a» и «A» — одно имя (то же самое устройство и inode)
pub fn case_only_rename(old: &str, new: &str, same_file: bool) -> bool {
    same_file && old != new && old.to_lowercase() == new.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::case_only_rename;

    #[test]
    fn only_a_case_change_of_the_same_file_may_take_an_existing_name() {
        assert!(case_only_rename("a.txt", "A.txt", true));
        assert!(case_only_rename("Фото.jpg", "фото.jpg", true)); // i18n-ok
        assert!(!case_only_rename("a.txt", "A.txt", false), "a different file with that name: refuse");
        assert!(!case_only_rename("a.txt", "b.txt", true), "another name is not a case change");
        assert!(!case_only_rename("a.txt", "a.txt", true));
    }

    use super::*;
    use crate::fm::Fm;
    use std::sync::Arc;

    /// окно файлов без экрана: папка с файлами, чтение сразу
    fn fm_in(names: &[&str], dirs: &[&str]) -> (Fm, PathBuf) {
        let root = neri_px::paths::private_tmp("nav-test").expect("tmp");
        for n in names {
            std::fs::write(root.join(n), n).unwrap();
        }
        for d in dirs {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let look = crate::look::Look::load_mode("files", None);
        let cfg = crate::cfg::Cfg { info: false, ..Default::default() };
        (Fm::new(look, cfg, vec![root.clone()], None), root)
    }

    fn names(fm: &mut Fm) -> Vec<String> {
        let v = fm.vm();
        (0..v.items.len()).filter_map(|i| v.item(i).map(|e| e.name.clone())).collect()
    }

    fn sel_names(fm: &mut Fm) -> Vec<String> {
        let mut s: Vec<String> = fm.vm().selected().iter().map(|e| e.name.clone()).collect();
        s.sort();
        s
    }

    #[test]
    fn the_list_is_sorted_naturally_with_folders_first_and_hidden_files_hidden() {
        let (mut fm, root) = fm_in(&["file10.txt", "file2.txt", ".secret", "B.txt", "a.txt"], &["zdir", "Adir"]);
        assert_eq!(names(&mut fm), ["Adir", "zdir", "a.txt", "B.txt", "file2.txt", "file10.txt"]);
        fm.cfg.hidden = true;
        fm.refilter_all();
        assert!(names(&mut fm).contains(&".secret".to_string()));
        fm.cfg.desc = true;
        fm.refilter_all();
        assert_eq!(names(&mut fm).first().map(String::as_str), Some("zdir"), "folders stay first when reversed");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn click_ctrl_and_shift_build_the_selection_like_every_file_manager() {
        let (mut fm, root) = fm_in(&["a", "b", "c", "d", "e"], &[]);
        fm.click_item(1, false, false);
        assert_eq!(sel_names(&mut fm), ["b"]);
        fm.click_item(3, false, true);
        assert_eq!(sel_names(&mut fm), ["b", "c", "d"], "shift from the anchor");
        fm.click_item(0, true, false);
        assert_eq!(sel_names(&mut fm), ["a", "b", "c", "d"], "ctrl adds");
        fm.click_item(2, true, false);
        assert_eq!(sel_names(&mut fm), ["a", "b", "d"], "ctrl on a selected one removes it");
        fm.click_item(1, false, false);
        assert_eq!(sel_names(&mut fm), ["a", "b", "d"], "a plain click inside the selection keeps it (drag start)");
        fm.click_item(99, false, false);
        assert_eq!(sel_names(&mut fm), ["a", "b", "d"], "a click past the end changes nothing");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn arrows_move_the_cursor_and_stop_at_both_ends() {
        let (mut fm, root) = fm_in(&["a", "b", "c"], &[]);
        fm.move_cursor(1, false, false);
        assert_eq!(fm.v().cur, Some(0), "from nothing the first down goes to the first item");
        fm.move_cursor(100000, false, false);
        assert_eq!(fm.v().cur, Some(2));
        fm.move_cursor(1, false, false);
        assert_eq!(fm.v().cur, Some(2), "stops at the end");
        fm.move_cursor(-100000, true, false);
        assert_eq!(fm.v().cur, Some(0));
        assert_eq!(sel_names(&mut fm), ["a", "b", "c"], "shift to the start selects the range");
        fm.move_cursor(1, false, true);
        assert_eq!(fm.v().cur, Some(1));
        assert_eq!(sel_names(&mut fm).len(), 3, "ctrl+arrow moves without touching the selection");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_stale_anchor_after_the_list_shrank_does_not_panic() {
        let (mut fm, root) = fm_in(&["a", "b", "c", "d"], &[]);
        fm.click_item(3, false, false);
        fm.filter_f.set("a");
        fm.apply_filter();
        assert_eq!(fm.v().items.len(), 1);
        fm.move_cursor(1, true, false);
        fm.move_cursor(-1, true, false);
        assert_eq!(fm.v().cur, Some(0));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn back_forward_and_up_walk_the_history_and_reselect_where_we_came_from() {
        let (mut fm, root) = fm_in(&["x"], &["sub"]);
        fm.go(root.join("sub"));
        assert_eq!(fm.v().dir, root.join("sub"));
        fm.up();
        assert_eq!(fm.v().dir, root);
        assert_eq!(sel_names(&mut fm), ["sub"], "coming up selects the folder we left");
        fm.back();
        assert_eq!(fm.v().dir, root.join("sub"));
        fm.forward();
        assert_eq!(fm.v().dir, root);
        fm.forward();
        assert_eq!(fm.v().dir, root, "forward at the end of history does nothing");
        fm.go(root.join("no-such-folder"));
        assert_eq!(fm.v().dir, root, "a missing folder is refused with a toast");
        fm.go(root.join("x"));
        assert_eq!(fm.v().dir, root, "a file is not a folder");
        fm.go(root.clone());
        assert!(fm.v().back.len() <= 3, "going to the same folder adds no history");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn up_from_the_root_stays_at_the_root() {
        let (mut fm, root) = fm_in(&[], &[]);
        fm.go(PathBuf::from("/"));
        fm.up();
        assert_eq!(fm.v().dir, PathBuf::from("/"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn renaming_in_place_refuses_a_slash_and_an_existing_name_and_accepts_a_unicode_name() {
        let (mut fm, root) = fm_in(&["a.txt", "b.txt"], &[]);
        let rename_to = |fm: &mut Fm, to: &str| {
            fm.select_only(0);
            fm.start_rename();
            let r = fm.vm().rename.as_mut().expect("rename started");
            r.f.set(to);
            fm.finish_rename();
        };
        rename_to(&mut fm, "x/y.txt");
        assert!(root.join("a.txt").exists() && !root.join("x").exists());
        rename_to(&mut fm, "b.txt");
        assert_eq!(std::fs::read_to_string(root.join("a.txt")).unwrap(), "a.txt", "an existing name is refused, nothing overwritten");
        assert_eq!(std::fs::read_to_string(root.join("b.txt")).unwrap(), "b.txt");
        rename_to(&mut fm, "  снимок 🌊.txt  "); // i18n-ok
        assert!(root.join("снимок 🌊.txt").exists(), "spaces around are trimmed"); // i18n-ok
        assert!(!root.join("a.txt").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_name_over_the_limit_is_an_error_toast_and_keeps_the_file() {
        let (mut fm, root) = fm_in(&["a.txt"], &[]);
        fm.select_only(0);
        fm.start_rename();
        fm.vm().rename.as_mut().unwrap().f.set(&"n".repeat(300));
        fm.finish_rename();
        assert!(root.join("a.txt").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_recent_view_lists_existing_files_newest_first_and_back_returns_to_the_folder() {
        let _env = crate::ops::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut fm, root) = fm_in(&["old.txt", "new.txt"], &[]);
        let share = root.join("share");
        std::fs::create_dir_all(&share).unwrap();
        let old_home = std::env::var_os("XDG_DATA_HOME");
        std::env::set_var("XDG_DATA_HOME", &share);
        let xbel = format!(
            "<xbel><bookmark href=\"file://{r}/old.txt\" visited=\"2026-12-01T10:00:00Z\"></bookmark><bookmark href=\"file://{r}/gone.txt\" visited=\"2026-12-08T10:00:00Z\"></bookmark><bookmark href=\"file://{r}/new.txt\" visited=\"2026-12-09T10:00:00Z\"></bookmark></xbel>",
            r = root.display()
        );
        std::fs::write(share.join("recently-used.xbel"), xbel).unwrap();
        fm.go_recent();
        fm.cfg.sort = "time".into();
        fm.cfg.desc = true;
        fm.refilter_all();
        let got = names(&mut fm);
        match old_home {
            Some(v) => std::env::set_var("XDG_DATA_HOME", v),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
        assert_eq!(got, ["new.txt", "old.txt"], "the vanished file is not listed");
        assert!(fm.v().search.is_some());
        fm.back();
        assert!(fm.v().search.is_none());
        assert_eq!(fm.v().dir, root);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_deep_search_lists_matches_from_subfolders_and_up_returns_to_the_folder() {
        let (mut fm, root) = fm_in(&["top.txt"], &["a/b"]);
        std::fs::write(root.join("a/b/top-secret.txt"), "x").unwrap();
        std::fs::write(root.join("a/other.png"), "x").unwrap();
        fm.go_search("  top ".into());
        assert_eq!(names(&mut fm), ["top-secret.txt", "top.txt"]);
        assert_eq!(fm.v().search.as_deref(), Some("top"));
        assert!(fm.title().contains("top"));
        fm.go_search("   ".into());
        assert_eq!(fm.v().search.as_deref(), Some("top"), "an empty query changes nothing");
        fm.up();
        assert!(fm.v().search.is_none());
        assert_eq!(fm.v().dir, root);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reloading_one_pane_does_not_stop_the_search_of_the_other_and_a_reload_stops_its_own() {
        use std::sync::atomic::Ordering;
        let (mut fm, root) = fm_in(&["a"], &[]);
        fm.run(crate::fm::Cmd::Split);
        assert!(fm.tabs[fm.tab].panes.len() >= 2);
        let t = fm.tab;
        fm.load(t, 0);
        fm.load(t, 1);
        let first = fm.tabs[t].panes[0].stop.clone();
        let second = fm.tabs[t].panes[1].stop.clone();
        assert!(!Arc::ptr_eq(&first, &second), "each pane has its own flag");
        fm.load(t, 1);
        assert!(second.load(Ordering::Relaxed), "a reload stops the old walk of the same pane");
        assert!(!first.load(Ordering::Relaxed), "and leaves the other pane's walk alone");
        fm.load(t, 0);
        assert!(first.load(Ordering::Relaxed));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn found_batches_add_up_keep_the_cursor_and_ignore_a_stale_generation() {
        let (mut fm, root) = fm_in(&["x"], &[]);
        fm.go_search("q".into());
        let (id, gen) = (fm.v().id, fm.v().gen);
        let mk = |n: &str| {
            let mut e = fsx::Entry::from_path(&root.join("x")).unwrap();
            e.name = n.into();
            e.path = root.join(n);
            e
        };
        fm.vm().loading = true;
        fm.on_found(id, gen, vec![mk("b")], false);
        fm.select_only(0);
        fm.on_found(id, gen, vec![mk("a"), mk("c")], false);
        assert_eq!(names(&mut fm), ["a", "b", "c"]);
        assert_eq!(fm.v().cur_entry().map(|e| e.name.clone()), Some("b".into()), "the cursor stays on the same file");
        assert!(fm.v().loading);
        fm.on_found(id, gen + 7, vec![mk("zz")], true);
        assert_eq!(names(&mut fm).len(), 3, "a batch of an old search is dropped");
        fm.on_found(id, gen, vec![], true);
        assert!(!fm.v().loading);
        let _ = std::fs::remove_dir_all(root);
    }
}
