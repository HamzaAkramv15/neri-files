// Отрисовка окна файлов. Каждый кадр — заново, как в шелле: зоны щелчков записываются по ходу.
// Раскладка: панель инструментов (назад/вперёд/вверх, путь крошками, поиск, вид), вкладки,
// места слева, одна или две панели с файлами, сведения справа, строка состояния.

use crate::act::{Act, Ui};
use crate::fm::{Fm, Geo, Menu, Mode, View};
use crate::font::{Face, Fonts, PX};
use crate::fsx;
use crate::gfx::{BoxStyle, C, R};
use crate::mime::{self, Kind};
use crate::picons::{self, Special};
use crate::places::DevKind;
use crate::ui::{Cur, Tone};
use crate::orbit;
use std::time::Instant;

use crate::pane::{pane, thumb_of};

pub const TOOL_H: i32 = 44;
pub const TAB_H: i32 = 28;
pub const STATUS_H: i32 = 26;
pub const SIDE_W: i32 = 200;
pub const INFO_W: i32 = 270;
pub const PICK_H: i32 = 58;
pub const ROW_H: i32 = 24;
pub const HEAD_H: i32 = 24;

pub fn head_h() -> i32 {
    if orbit::on() {
        orbit::ROW_H - 4
    } else {
        HEAD_H
    }
}
pub const MENU_W: i32 = 236;
pub const MROW: i32 = 24;

pub struct Lay {
    pub tool: R,
    pub tabs: Option<R>,
    pub side: Option<R>,
    pub panes: Vec<R>,
    pub info: Option<R>,
    pub status: R,
    pub pick: Option<R>,
}

pub fn lay(fm: &Fm, w: i32, h: i32) -> Lay {
    if orbit::on() {
        return lay_orbit(fm, w, h);
    }
    let tool = R::new(0, 0, w, TOOL_H);
    let mut y = TOOL_H;
    let tabs = if fm.tabs.len() > 1 {
        let r = R::new(0, y, w, TAB_H);
        y += TAB_H;
        Some(r)
    } else {
        None
    };
    let pick = fm.pick.as_ref().map(|_| R::new(0, h - PICK_H, w, PICK_H));
    let bottom = h - STATUS_H - pick.map(|p| p.h).unwrap_or(0);
    let status = R::new(0, bottom, w, STATUS_H);
    let side_on = fm.cfg.sidebar && w > 560;
    let side = side_on.then(|| R::new(0, y, SIDE_W, bottom - y));
    let info_on = fm.cfg.info && w > 900;
    let info = info_on.then(|| R::new(w - INFO_W, y, INFO_W, bottom - y));
    let x0 = side.map(|s| s.right()).unwrap_or(0);
    let x1 = info.map(|i| i.x).unwrap_or(w);
    let n = fm.tabv().panes.len() as i32;
    let pw = (x1 - x0) / n.max(1);
    let panes = (0..n).map(|i| R::new(x0 + i * pw, y, if i == n - 1 { x1 - x0 - i * pw } else { pw }, bottom - y)).collect();
    Lay { tool, tabs, side, panes, info, status, pick }
}

/// Orbit: the toolbar is a capsule, the sidebar, each pane and the details are cards, with the window margin and one gap between them
fn lay_orbit(fm: &Fm, w: i32, h: i32) -> Lay {
    use orbit::*;
    let tool = R::new(M, M, w - 2 * M, TOOL_H);
    let mut y = tool.bottom() + M;
    let tabs = if fm.tabs.len() > 1 {
        let r = R::new(M, y, w - 2 * M, TAB_H);
        y += TAB_H + M;
        Some(r)
    } else {
        None
    };
    let status = R::new(M, h - STATUS_H - 2, w - 2 * M, STATUS_H);
    let mut bottom = status.y - 2;
    let pick = fm.pick.as_ref().map(|_| {
        bottom -= PICK_H;
        let r = R::new(M, bottom, w - 2 * M, PICK_H);
        bottom -= M;
        r
    });
    let bottom = if pick.is_some() { bottom } else { bottom - 2 };
    let side = (fm.cfg.sidebar && w > 560).then(|| R::new(M, y, SIDE_W, bottom - y));
    let info = (fm.cfg.info && w > 900).then(|| R::new(w - M - INFO_W, y, INFO_W, bottom - y));
    let x0 = side.map(|s| s.right() + M).unwrap_or(M);
    let x1 = info.map(|i| i.x - M).unwrap_or(w - M);
    let n = fm.tabv().panes.len() as i32;
    let pw = (x1 - x0 - (n - 1) * M) / n.max(1);
    let panes = (0..n).map(|i| R::new(x0 + i * (pw + M), y, if i == n - 1 { x1 - x0 - i * (pw + M) } else { pw }, bottom - y)).collect();
    Lay { tool, tabs, side, panes, info, status, pick }
}

pub(crate) fn ease(born: Instant, ms: f32, fm: &Fm) -> f32 {
    let d = fm.look.dur(ms);
    if d <= 0.0 {
        return 1.0;
    }
    let t = (born.elapsed().as_secs_f32() * 1000.0 / d).min(1.0);
    1.0 - (1.0 - t).powi(3)
}

/// текст без перевода (имена файлов, пути)
pub(crate) fn raw(ui: &mut Ui, face: Face, r: R, s: &str, c: C) -> i32 {
    ui.cv.text_in(ui.f, face, r, s, c)
}
pub(crate) fn raw_center(ui: &mut Ui, face: Face, r: R, s: &str, c: C) -> i32 {
    ui.cv.text_center(ui.f, face, r, s, c)
}

/// имя в две строки: перенос по словам, а длинные слова — по буквам; лишнее — многоточием
pub fn label_lines(f: &mut Fonts, face: Face, s: &str, w: i32, max: usize) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut lines = vec![];
    let mut start = 0;
    while start < chars.len() && lines.len() < max {
        let last = lines.len() + 1 == max;
        let rest: String = chars[start..].iter().collect();
        if f.width(face, &rest) <= w {
            lines.push(rest);
            break;
        }
        if last {
            lines.push(f.elide(face, &rest, w));
            break;
        }
        // самый длинный кусок, что влезает
        let mut end = start + 1;
        while end < chars.len() && f.width(face, &chars[start..=end].iter().collect::<String>()) <= w {
            end += 1;
        }
        // перенос после пробела, точки, дефиса, подчёркивания — если он не слишком рано
        let brk = (start + 1..end).rev().find(|&i| matches!(chars[i - 1], ' ' | '-' | '_' | '.')).filter(|&i| i > start + (end - start) / 2).unwrap_or(end);
        lines.push(chars[start..brk].iter().collect::<String>().trim_end().to_string());
        start = brk;
        while start < chars.len() && chars[start] == ' ' {
            start += 1;
        }
    }
    lines
}

pub fn geo(fm: &Fm, area: R, f: &mut Fonts) -> Geo {
    match fm.mode() {
        Mode::Grid => {
            let u = fm.cfg.icon_u();
            let icon = 16 * u;
            let lh = f.line(PX) + 1;
            let cw0 = (icon + 48).max(96);
            let cols = ((area.w - 16) / cw0).max(1);
            let cw = (area.w - 16) / cols;
            Geo { area, cols, cw, ch: icon + 14 + 2 * lh + 8, top: 8 }
        }
        Mode::List => Geo { area, cols: 1, cw: area.w, ch: if orbit::on() { orbit::ROW_H } else { ROW_H }, top: head_h() },
    }
}

pub fn content_h(fm: &Fm, v: &View, g: &Geo) -> i32 {
    let n = v.items.len() as i32;
    match fm.mode() {
        Mode::Grid => g.top + ((n + g.cols - 1) / g.cols.max(1)) * g.ch + 12,
        Mode::List => g.top + n * g.ch + 8,
    }
}

pub fn max_scroll(fm: &Fm, v: &View) -> f32 {
    let g = v.geo.get();
    (content_h(fm, v, &g) - g.area.h).max(0) as f32
}

// ═══ окно ═══════════════════════════════════════════════════════════════════
pub fn draw(ui: &mut Ui, fm: &Fm, w: i32, h: i32) {
    let t = ui.t;
    // фон: стекло темы, но плотнее панелей шелла — файлы должны читаться
    let ob = orbit::on();
    let open = orbit::frame(fm, neri_px::motion::Reveal::Window, neri_px::motion::Group::Window, fm.born, true);
    if ob {
        ui.cv.opacity = open.0.alpha;
    }
    ui.cv.clear(if ob { orbit::plate(ui) } else { t.bg.alpha(t.glass.max(0.86)) });
    if fm.look.blur {
        ui.cv.blur_rect(R::new(0, 0, w, h), 0);
    }
    let l = lay(fm, w, h);
    if ob {
        // the cards sit on the plate: sidebar, every pane, details, the picker bar (the toolbar capsule is drawn with its contents)
        let fill = orbit::card_fill(ui);
        for r in l.side.iter().chain(l.panes.iter()).chain(l.info.iter()).chain(l.pick.iter()) {
            orbit::card(ui, *r, fill);
        }
    }
    if let Some(s) = l.side {
        sidebar(ui, fm, s);
    }
    for (i, r) in l.panes.iter().enumerate() {
        pane(ui, fm, i, *r);
    }
    if let Some(r) = l.info {
        info(ui, fm, r);
    }
    toolbar(ui, fm, l.tool);
    if let Some(r) = l.tabs {
        tabs(ui, fm, r);
    }
    status(ui, fm, l.status);
    if let Some(r) = l.pick {
        pick_bar(ui, fm, r);
    }
    // всплывашка, диалог и меню ложатся поверх окна: для проверки вёрстки (shot --fit) это новый слой
    neri_px::gfx::text_layer();
    toast(ui, fm, w, l.status.y);
    if let Some((d, born)) = &fm.dlg {
        neri_px::gfx::text_layer();
        crate::dialogs::dialog(ui, fm, d, *born, w, h);
    }
    if let Some(m) = &fm.menu {
        neri_px::gfx::text_layer();
        menu(ui, fm, m, w, h);
    }
    // проявление окна целиком при открытии
    if ob {
        // the shared Window reveal: fade in and grow from 0.92 about the centre (the same as Settings and the power menu)
        let (fr, running) = open;
        ui.cv.opacity = 1.0;
        if running {
            ui.anim = true;
            ui.cv.zoom_about(w as f32 / 2.0, h as f32 / 2.0, fr.scale);
        }
        return;
    }
    let k = ease(fm.born, 260.0, fm);
    if k < 1.0 {
        ui.cv.dissolve(k, 2);
        ui.anim = true;
    }
}

// ── панель инструментов ─────────────────────────────────────────────────────
pub(crate) fn toolbar(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    let ob = orbit::on();
    if ob {
        orbit::island(ui, r);
    } else {
        ui.cv.fill(r, t.panel.alpha(0.94));
        ui.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.border);
    }
    ui.zone(r, Act::Drag, Cur::Default);
    let v = fm.v();
    let bs = if ob { 32 } else { 30 };
    let by = r.y + (r.h - bs) / 2 - if ob { 0 } else { 1 };
    let mut x = r.x + if ob { 4 } else { 8 };
    if let Some(p) = &fm.pick {
        if ob {
            orbit::glyph(ui, if p.save { "download" } else { "folder" }, R::new(x + 4, r.y, 20, r.h), 16, orbit::tok(ui).roles.accent);
        } else {
            ui.cv.icon(if p.save { "down" } else { "folder" }, x + 2, r.cy() - 7, 2, t.red);
        }
        x += if ob { 28 } else { 22 };
        let tw = ui.cv.text_in(ui.f, PX, R::new(x, r.y, 220, r.h), &p.title, t.text);
        x += tw + 14;
    }
    let can_back = !v.back.is_empty() || v.trash || v.search.is_some();
    gbtn(ui, R::new(x, by, bs, bs), "left", false, can_back, Act::Back);
    x += bs + 2;
    gbtn(ui, R::new(x, by, bs, bs), "right", false, !v.fwd.is_empty(), Act::Fwd);
    x += bs + 2;
    gbtn(ui, R::new(x, by, bs, bs), "up", false, v.dir.parent().is_some() || v.trash, Act::Up);
    x += bs + 8;
    // справа налево: меню, сведения, разделение, вид, поиск
    let mut rx = r.right() - if ob { 4 } else { 8 };
    let rb = |ui: &mut Ui, rx: &mut i32, icon: &str, sel: bool, act: Act| {
        *rx -= bs;
        gbtn(ui, R::new(*rx, by, bs, bs), icon, sel, true, act);
        *rx -= 2;
    };
    if fm.pick.is_some() {
        rb(ui, &mut rx, "close", false, Act::PickCancel);
    }
    rb(ui, &mut rx, "menu", fm.menu.as_ref().map(|m| m.title == "≡").unwrap_or(false), Act::MenuBtn);
    if fm.pick.is_none() {
        rb(ui, &mut rx, "about", fm.cfg.info, Act::InfoBtn);
        rb(ui, &mut rx, "tile", fm.tabv().panes.len() > 1, Act::SplitBtn);
    }
    rx -= 4;
    let grid_sel = fm.mode() == Mode::Grid;
    rb(ui, &mut rx, "lines_", ob && !grid_sel, Act::ModeBtn(Mode::List));
    let list_x = rx + 2;
    rb(ui, &mut rx, "grid", ob && grid_sel, Act::ModeBtn(Mode::Grid));
    let grid_x = rx + 2;
    if ob {
        // the list glyph: three rounded bars with dots, centred in the 32 px button by the shared helper
        let ink = if grid_sel { t.text_dim } else { orbit::tok(ui).roles.accent };
        let g = 14; // the keyline of the neighbouring glyphs (menu, grid): 14 px of ink in the 16 box
        let cell = R::new(list_x, by, bs, bs);
        let (gx, gy) = (cell.x + neri_px::vicon::centre(bs, g), cell.y + neri_px::vicon::centre(bs, 16));
        for k in 0..3 {
            let yy = gy + 2 + k * 5;
            ui.cv.rounded(R::new(gx, yy, 2, 2), 1, ink);
            ui.cv.rounded(R::new(gx + 4, yy, g - 4, 2), 1, ink);
        }
    } else {
        // список рисуем своим глифом: три полосы с точками
        for k in 0..3 {
            let yy = by + 9 + k * 5;
            ui.cv.fill(R::new(list_x + 8, yy, 2, 2), t.text_dim);
            ui.cv.fill(R::new(list_x + 12, yy, 10, 2), t.text_dim);
        }
        // отметить текущий вид: черта под кнопкой
        let sel_x = if grid_sel { grid_x } else { list_x };
        ui.cv.fill(R::new(sel_x + 6, by + bs + 1, bs - 12, 2), t.red);
    }
    rx -= if ob { 4 } else { 6 };
    // поиск: поле фильтра
    let fw = if fm.focus == crate::fm::Focus::Filter || !fm.filter_f.text.is_empty() { 220 } else { 30 };
    let fr = R::new(rx - fw, by, fw, bs);
    if fw > 30 {
        if ob {
            orbit::pill(ui, fr, t.code_bg, if fm.focus == crate::fm::Focus::Filter { orbit::tok(ui).border.focus } else { orbit::tok(ui).border.soft });
            orbit::glyph(ui, "search", R::new(fr.x + 6, fr.y, 20, fr.h), 14, t.text_dim);
        } else {
            ui.cv.pxbox(fr, &BoxStyle::new(t.code_bg, if fm.focus == crate::fm::Focus::Filter { t.red } else { t.border }));
            ui.cv.icon("search", fr.x + 8, fr.cy() - 7, 2, t.text_faint);
        }
        let inner = R::new(fr.x + 28, fr.y, fr.w - 54, fr.h);
        field_text(ui, inner, &fm.filter_f, "имя или :картинки :видео :код", fm.focus == crate::fm::Focus::Filter);
        ui.zone(fr, Act::FilterField, Cur::Text);
        if !fm.filter_f.text.is_empty() {
            gbtn(ui, R::new(fr.right() - 24, fr.y + 5, 20, 20), "close", false, true, Act::FilterClear);
        }
    } else {
        gbtn(ui, fr, "search", false, true, Act::SearchBtn);
    }
    rx = fr.x - 8;
    // путь
    let pr = R::new(x, by, (rx - x).max(60), bs);
    path_bar(ui, fm, pr);
}

/// an icon-only button: the Orbit round one, or the old ghost button
pub(crate) fn gbtn(ui: &mut Ui, r: R, icon: &str, sel: bool, enabled: bool, act: Act) {
    if orbit::on() {
        orbit::icon_btn(ui, r, icon, sel, enabled, act);
    } else {
        ui.button(r, "", icon, Tone::Ghost, sel, enabled, act);
    }
}

pub(crate) fn field_text(ui: &mut Ui, inner: R, f: &crate::ui::Field, ph: &str, focused: bool) {
    let t = ui.t;
    let before: String = f.text.chars().take(f.cur).collect();
    let bw = ui.f.width(PX, &before);
    let shift = (bw - (inner.w - 10)).max(0);
    ui.cv.push_clip(inner);
    if f.text.is_empty() {
        if !focused {
            ui.text_in(PX, inner, ph, t.text_faint);
        } else {
            ui.text_in(PX, inner, ph, t.text_faint.fade(0.6));
        }
    } else {
        let y = inner.y + (inner.h - ui.f.line(PX)) / 2;
        ui.cv.text(ui.f, PX, inner.x - shift, y, &f.text, t.text);
    }
    if focused && ui.blink {
        let lh = ui.f.line(PX);
        ui.cv.fill(R::new(inner.x - shift + bw, inner.y + (inner.h - lh) / 2, 2, lh), t.ember);
    }
    ui.cv.pop_clip();
}

pub(crate) fn path_bar(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    let v = fm.v();
    let editing = fm.focus == crate::fm::Focus::Path;
    if orbit::on() {
        let k = orbit::tok(ui);
        orbit::pill(ui, r, t.code_bg, if editing { k.border.focus } else { k.border.soft });
    } else {
        ui.cv.pxbox(r, &BoxStyle::new(t.code_bg, if editing { t.red } else { t.border }));
    }
    if editing {
        field_text(ui, R::new(r.x + 10, r.y, r.w - 20, r.h), &fm.path_f, "путь", true);
        ui.zone(r, Act::PathField, Cur::Text);
        return;
    }
    ui.zone(r, Act::PathBar, Cur::Text);
    if v.trash || v.search.is_some() {
        let icon = if v.trash { "trash" } else { "search" };
        if orbit::on() {
            orbit::glyph(ui, icon, R::new(r.x + 10, r.y, 20, r.h), 14, orbit::tok(ui).roles.accent);
        } else {
            ui.cv.icon(icon, r.x + 10, r.cy() - 7, 2, t.red);
        }
        ui.text_in(PX, R::new(r.x + 32, r.y, r.w - 40, r.h), &v.title(), t.text);
        return;
    }
    // крошки: ⌂ / home / user / … ; не влезают — левые прячутся за «…»
    let home = crate::paths::home();
    let mut parts: Vec<(String, std::path::PathBuf)> = vec![];
    let mut acc = std::path::PathBuf::new();
    let rel = v.dir.strip_prefix(&home).ok();
    if let Some(rel) = rel {
        acc = home.clone();
        parts.push((crate::i18n::tr("дом").to_string(), acc.clone()));
        for c in rel.components() {
            acc.push(c);
            parts.push((c.as_os_str().to_string_lossy().to_string(), acc.clone()));
        }
    } else {
        for c in v.dir.components() {
            acc.push(c);
            let s = c.as_os_str().to_string_lossy().to_string();
            parts.push((if s == "/" { "/".into() } else { s }, acc.clone()));
        }
    }
    let sep_w = 14;
    let widths: Vec<i32> = parts.iter().map(|(s, _)| ui.f.width(PX, s) + 12).collect();
    let avail = r.w - 16 - if rel.is_some() { 18 } else { 0 };
    let mut first = 0;
    while first < parts.len() - 1 && widths[first..].iter().sum::<i32>() + sep_w * (parts.len() - first) as i32 > avail {
        first += 1;
    }
    let mut x = r.x + 6;
    if rel.is_some() {
        // глиф дома есть только в значках файлов — рисуем свой
        if orbit::on() {
            orbit::glyph(ui, "home", R::new(x, r.y, 16, r.h), 14, orbit::tok(ui).roles.accent);
        } else {
            picons_glyph(ui, x + 2, r.cy() - 7, t.red);
        }
        x += 18;
    }
    if first > 0 {
        ui.text_in(PX, R::new(x + 2, r.y, 20, r.h), "…", t.text_faint);
        x += 18;
    }
    for (i, (name, p)) in parts.iter().enumerate().skip(first) {
        let wdt = widths[i];
        let cr = R::new(x, r.y + 4, wdt, r.h - 8);
        let last = i == parts.len() - 1;
        let hov = ui.hover(cr);
        if hov {
            if orbit::on() {
                orbit::hover(ui, cr);
            } else {
                ui.cv.fill(cr, t.selection.alpha(0.6));
            }
        }
        let c = if last || hov { t.text } else { t.text_dim };
        raw(ui, PX, R::new(x + 6, r.y, wdt - 8, r.h), name, c);
        if !last {
            ui.zone(cr, Act::Crumb(p.clone()), Cur::Pointer);
        }
        if !last && name != "/" {
            if orbit::on() {
                orbit::glyph(ui, "chevron-right", R::new(x + wdt - 1, r.y, sep_w, r.h), 10, t.text_faint);
            } else {
                // разделитель — пиксельная косая
                let sx = x + wdt + 3;
                for k in 0..4 {
                    ui.cv.fill(R::new(sx + 3 - k, r.cy() - 4 + k * 2, 2, 2), t.text_faint);
                }
            }
        }
        x += wdt + if name == "/" { 2 } else { sep_w };
    }
}

pub(crate) fn picons_glyph(ui: &mut Ui, x: i32, y: i32, c: C) {
    const H: [&str; 7] = ["...#...", "..###..", ".#####.", "#######", ".#...#.", ".#.#.#.", ".#.#.#."];
    ui.cv.fill(R::new(x, y, 14, 14), C(0));
    for (j, row) in H.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                ui.cv.fill(R::new(x + i as i32 * 2, y + j as i32 * 2, 2, 2), c);
            }
        }
    }
}

// ── вкладки ─────────────────────────────────────────────────────────────────
pub(crate) fn tabs(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    if orbit::on() {
        return tabs_orbit(ui, fm, r);
    }
    ui.cv.fill(r, t.panel.alpha(0.9));
    ui.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.border);
    let n = fm.tabs.len() as i32;
    let tw = ((r.w - 40) / n).min(220);
    for (i, tab) in fm.tabs.iter().enumerate() {
        let x = r.x + 6 + i as i32 * tw;
        let tr = R::new(x, r.y + 3, tw - 4, r.h - 4);
        let cur = i == fm.tab;
        let hov = ui.hover(tr);
        let fill = if cur { t.surface_hi } else if hov { t.surface } else { C(0) };
        ui.cv.pxbox(tr, &BoxStyle::new(fill, if cur { t.red } else { C(0) }));
        if cur {
            ui.cv.fill(R::new(tr.x + 2, tr.y, tr.w - 4, 2), t.red);
        }
        let v = &tab.panes[tab.active];
        ui.zone(tr, Act::Tab(i), Cur::Pointer);
        let title = v.title();
        ui.cv.icon(if v.trash { "trash" } else { "folder" }, tr.x + 8, tr.cy() - 7, 2, if cur { t.red } else { t.text_faint });
        raw(ui, PX, R::new(tr.x + 28, tr.y, tr.w - 54, tr.h), &title, if cur { t.text } else { t.text_dim });
        if hov || cur {
            gbtn(ui, R::new(tr.right() - 22, tr.y + 3, 18, tr.h - 6), "close", false, true, Act::TabClose(i));
        }
    }
    let nx = r.x + 6 + n * tw;
    gbtn(ui, R::new(nx, r.y + 3, 26, r.h - 6), "plus", false, true, Act::TabNew);
}

/// Orbit tabs: a row of pills; the open one is tinted with the accent (the Settings page pills)
fn tabs_orbit(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    let k = orbit::tok(ui);
    let n = fm.tabs.len() as i32;
    let gap = 4;
    let tw = ((r.w - 36 - gap * n) / n).min(220);
    for (i, tab) in fm.tabs.iter().enumerate() {
        let tr = R::new(r.x + i as i32 * (tw + gap), r.y, tw, r.h);
        let cur = i == fm.tab;
        let hov = ui.hover(tr);
        if cur {
            orbit::pill(ui, tr, k.tile_on_fill, k.tile_on_border);
        } else if hov {
            orbit::pill(ui, tr, k.glass.card_hover, C(0));
        }
        let v = &tab.panes[tab.active];
        ui.zone(tr, Act::Tab(i), Cur::Pointer);
        orbit::glyph(ui, if v.trash { "trash" } else { "folder" }, R::new(tr.x + 8, tr.y, 18, tr.h), 14, if cur { k.roles.accent } else { t.text_dim });
        raw(ui, PX, R::new(tr.x + 30, tr.y, tr.w - 56, tr.h), &v.title(), if cur { t.text_hi } else { t.text_dim });
        if hov || cur {
            gbtn(ui, R::new(tr.right() - 24, tr.y + (tr.h - 20) / 2, 20, 20), "close", false, true, Act::TabClose(i));
        }
    }
    gbtn(ui, R::new(r.x + n * (tw + gap), r.y + (r.h - 26) / 2, 26, 26), "plus", false, true, Act::TabNew);
}

// ── места ───────────────────────────────────────────────────────────────────
#[allow(clippy::too_many_arguments)]
pub(crate) fn side_row(ui: &mut Ui, fm: &Fm, r: R, name: &str, sp: Special, active: bool, act: Act, translate: bool) {
    let t = ui.t;
    let hov = ui.hover(r);
    let drop = fm.drop_hint.is_some() && hov;
    if orbit::on() {
        let k = orbit::tok(ui);
        if active {
            orbit::select(ui, r, true);
        } else if drop {
            orbit::pill(ui, r, k.tile_on_fill, k.tile_on_border);
        } else if hov {
            orbit::hover(ui, r);
        }
        picons::draw(&mut ui.cv, &t, Kind::Dir, sp, r.x + 8, r.y + (r.h - 16) / 2, 1, picons::Look { dim: false, link: false, selected: active });
        let tr = R::new(r.x + 40, r.y, r.w - 48, r.h);
        let c = if active { t.text_hi } else { t.text };
        if translate {
            ui.text_in(PX, tr, name, c);
        } else {
            raw(ui, PX, tr, name, c);
        }
        ui.zone(r, act, Cur::Pointer);
        return;
    }
    if active {
        ui.cv.pxbox(r, &BoxStyle::new(t.blood.alpha(0.85), C(0)));
        ui.cv.fill(R::new(r.x, r.y + 3, 2, r.h - 6), t.ember);
    } else if drop {
        ui.cv.pxbox(r, &BoxStyle::new(t.selection, t.red));
    } else if hov {
        ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, C(0)));
    }
    picons::draw(&mut ui.cv, &t, Kind::Dir, sp, r.x + 8, r.y + (r.h - 16) / 2, 1, picons::Look { dim: false, link: false, selected: active });
    let tr = R::new(r.x + 32, r.y, r.w - 40, r.h);
    let c = if active { t.text_hi } else { t.text };
    if translate {
        ui.text_in(PX, tr, name, c);
    } else {
        raw(ui, PX, tr, name, c);
    }
    ui.zone(r, act, Cur::Pointer);
}

/// заголовок группы без сворачивания (окно настроек)
pub(crate) fn heading(ui: &mut Ui, x: i32, y: i32, w: i32, s: &str) {
    let t = ui.t;
    if orbit::on() {
        ui.cv.rounded(R::new(x, y + 7, 4, 4), 2, orbit::tok(ui).roles.accent);
    } else {
        ui.cv.fill(R::new(x, y + 7, 4, 4), t.red);
    }
    ui.text_in(PX, R::new(x + 10, y, w - 10, 18), s, t.text_faint);
}

/// заголовок раздела: квадрат, имя, стрелка; щелчок сворачивает. Отдаёт y под ним
pub(crate) fn section(ui: &mut Ui, x: i32, y: i32, w: i32, s: &str, key: &'static str, open: bool) -> i32 {
    let t = ui.t;
    let r = R::new(x - 4, y - 2, w + 8, 20);
    let hov = ui.hover(r);
    if orbit::on() {
        // a caption: small, spaced, in the muted text role (the section labels of the Settings cards)
        let k = orbit::tok(ui);
        let cap = crate::i18n::tr(s).to_uppercase();
        ui.cv.text_in(ui.f, PX, R::new(x + 4, y, w - 30, 18), &cap, if hov { t.text_dim } else { k.text_muted.lerp(t.text_dim, 0.5) });
        if hov || !open {
            orbit::glyph(ui, if open { "chevron-down" } else { "chevron-right" }, R::new(x + w - 20, y, 16, 18), 10, t.text_faint);
        }
        ui.zone(r, Act::Section(key), Cur::Pointer);
        return y + 24;
    }
    ui.cv.fill(R::new(x, y + 7, 4, 4), if hov { t.ember } else { t.red });
    ui.text_in(PX, R::new(x + 10, y, w - 30, 18), s, if hov { t.text_dim } else { t.text_faint });
    if hov || !open {
        ui.cv.icon(if open { "down" } else { "right" }, x + w - 14, y + 2, 2, t.text_faint);
    }
    ui.zone(r, Act::Section(key), Cur::Pointer);
    y + 22
}

/// высота строки места и устройства в боковой панели
pub(crate) const SIDE_RH: i32 = 26;

pub(crate) fn side_rh() -> i32 {
    if orbit::on() {
        orbit::SIDE_ROW
    } else {
        SIDE_RH
    }
}
const DEV_RH: i32 = 36;
/// in Orbit the two-line device row is taller: the name and the small line under it must not touch
fn dev_rh() -> i32 {
    if orbit::on() { 42 } else { DEV_RH }
}

/// куда встанет место, которое тянут: номер щели между строками по y курсора
pub(crate) fn side_slot(fm: &Fm, top: i32, py: f64) -> usize {
    let k = ((py as i32 - top + side_rh() / 2) / side_rh()).max(0) as usize;
    k.min(fm.side.len())
}

/// верх первой строки мест (с учётом прокрутки): по нему и рисуем, и ловим перетаскивание
pub(crate) fn side_top(fm: &Fm, r: R) -> i32 {
    r.y + 10 + if orbit::on() { 24 } else { 22 } - side_off(fm, r.h)
}

/// how far the sidebar is scrolled now: the stored offset, held inside what the last drawing found (a section that was folded shortens the list
/// and left the offset past the end: an empty panel)
pub(crate) fn side_off(fm: &Fm, view_h: i32) -> i32 {
    clamp_side(fm.side_scroll, fm.side_h.get(), view_h)
}

/// `off` moved by `delta` or just held, inside 0..=(content - view)
pub(crate) fn clamp_side(off: i32, content_h: i32, view_h: i32) -> i32 {
    off.clamp(0, (content_h - view_h).max(0))
}

pub(crate) fn sidebar(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    let ob = orbit::on();
    if !ob {
        ui.cv.fill(r, t.panel.alpha(0.6));
        ui.cv.fill(R::new(r.right() - 1, r.y, 1, r.h), t.border);
    }
    ui.zone(r, Act::Side, Cur::Default);
    let v = fm.v();
    let x = r.x + if ob { 10 } else { 8 };
    let w = r.w - if ob { 20 } else { 16 };
    let rh = side_rh();
    ui.cv.push_clip(r);
    let open = |k: &str| !fm.cfg.collapsed.iter().any(|c| c == k);
    let mut y = section(ui, x, r.y + 10 - side_off(fm, r.h), w, "места", "places", open("places"));
    if open("places") {
        let top = y;
        for (i, p) in fm.side.iter().enumerate() {
            let active = if p.trash() { v.trash } else { !v.trash && v.search.is_none() && v.dir == p.path };
            let dragged = fm.side_drag.is_some_and(|(f, _)| f == i);
            let sp = if p.trash() && fm.trash_n > 0 { picons::Special::TrashFull } else { p.sp };
            let rr = R::new(x, y, w, rh);
            if dragged {
                // строку несут: на её месте — пунктир, сама она едет за курсором (ниже)
                ui.cv.ants(rr.inset(1), t.border, 2, 0);
            } else {
                side_row(ui, fm, rr, &p.name, sp, active, Act::Place(i), !p.user);
                if p.trash() && fm.trash_n > 0 {
                    let n = fm.trash_n.to_string();
                    let nw = ui.f.width(PX, &n) + 10;
                    let br = R::new(x + w - nw - 4, y + 5, nw, rh - 10);
                    ui.cv.pxbox(br, &BoxStyle::new(t.surface_hi, C(0)));
                    raw_center(ui, PX, br, &n, t.text_dim);
                }
            }
            y += rh;
        }
        if let Some((from, py)) = fm.side_drag {
            // щель, куда встанет, — полоса акцента; несомая строка — под курсором
            let slot = side_slot(fm, top, py);
            if slot != from && slot != from + 1 {
                ui.cv.fill(R::new(x, top + slot as i32 * rh - 1, w, 2), t.red);
            }
            if let Some(p) = fm.side.get(from) {
                neri_px::gfx::text_layer();
                let gr = R::new(x, (py as i32 - rh / 2).clamp(top - rh / 2, top + fm.side.len() as i32 * rh - rh / 2), w, rh);
                ui.cv.pxbox(gr, &BoxStyle::new(t.surface_hi, t.red));
                picons::draw(&mut ui.cv, &t, Kind::Dir, p.sp, gr.x + 8, gr.y + (rh - 16) / 2, 1, picons::Look { dim: false, link: false, selected: true });
                let tr = R::new(gr.x + 32, gr.y, gr.w - 40, rh);
                if p.user {
                    raw(ui, PX, tr, &p.name, t.text_hi);
                } else {
                    ui.text_in(PX, tr, &p.name, t.text_hi);
                }
            }
        }
    }
    y += 12;
    let shown = |d: &crate::places::Dev| !fm.cfg.devs_hidden.contains(&d.key());
    let local: Vec<usize> = (0..fm.devs.len()).filter(|&i| fm.devs[i].kind != DevKind::Net && shown(&fm.devs[i])).collect();
    if !local.is_empty() {
        y = section(ui, x, y, w, "устройства", "devices", open("devices"));
        if open("devices") {
            for i in local {
                y = dev_row(ui, fm, i, x, y, w, rh);
            }
        }
    }
    if fm.cfg.network {
        y += 2;
        y = section(ui, x, y, w, "сеть", "network", open("network"));
        if open("network") {
            for i in (0..fm.devs.len()).filter(|&i| fm.devs[i].kind == DevKind::Net && shown(&fm.devs[i])) {
                y = dev_row(ui, fm, i, x, y, w, rh);
            }
            side_row(ui, fm, R::new(x, y, w, rh), "подключиться…", Special::Net, false, Act::Connect, true);
            y += rh;
        }
    }
    // высота содержимого — для прокрутки колесом; полоса справа, если не влезло
    let off = side_off(fm, r.h);
    let full = y + off + 10 - r.y;
    fm.side_h.set(full);
    if full > r.h {
        let th = (r.h * r.h / full).max(16);
        let ty = r.y + (r.h - th) * off / (full - r.h).max(1);
        if ob {
            // a track and a thumb inside the card, wide enough to see and to aim at
            ui.cv.rounded(R::new(r.right() - 9, r.y + 4, 4, r.h - 8), 2, t.text_faint.alpha(0.10));
            ui.cv.rounded(R::new(r.right() - 9, ty.clamp(r.y + 4, r.bottom() - 4 - th), 4, th.min(r.h - 8)), 2, t.text_faint.alpha(0.55));
        } else {
            ui.cv.fill(R::new(r.right() - 4, ty, 2, th), t.border);
        }
    }
    ui.cv.pop_clip();
}

/// строка устройства: значок, имя, заполненность или «не подключён», кнопка «извлечь»
pub(crate) fn dev_row(ui: &mut Ui, fm: &Fm, i: usize, x: i32, y: i32, w: i32, rh: i32) -> i32 {
    let t = ui.t;
    let v = fm.v();
    let d = &fm.devs[i];
    let _ = rh;
    let rr = R::new(x, y, w, dev_rh() - 2);
    let root = d.mount.as_deref() == Some(std::path::Path::new("/"));
    let active = d.mount.as_ref().map(|m| !v.trash && v.dir.starts_with(m) && (m != std::path::Path::new("/") || !fm.devs.iter().any(|o| o.mount.as_ref().map(|om| om != m && v.dir.starts_with(om)).unwrap_or(false)) && !v.dir.starts_with(crate::paths::home()))).unwrap_or(false);
    let hov = ui.hover(rr);
    let ob = orbit::on();
    if active {
        if ob {
            orbit::select(ui, rr, true);
        } else {
            ui.cv.pxbox(rr, &BoxStyle::new(t.blood.alpha(0.85), C(0)));
            ui.cv.fill(R::new(rr.x, rr.y + 3, 2, rr.h - 6), t.ember);
        }
    } else if hov {
        if ob {
            orbit::hover(ui, rr);
        } else {
            ui.cv.pxbox(rr, &BoxStyle::new(t.surface_hi, C(0)));
        }
    }
    let tx = rr.x + if ob { 40 } else { 32 };
    let sp = match d.kind {
        DevKind::Phone => Special::Phone,
        DevKind::Camera => Special::Camera,
        DevKind::Net => Special::Net,
        DevKind::Disk if root => Special::Root,
        DevKind::Disk if d.removable => Special::Usb,
        DevKind::Disk => Special::Drive,
    };
    picons::draw(&mut ui.cv, &t, Kind::Other, sp, rr.x + 8, rr.y + if ob { 8 } else { 4 }, 1, picons::Look { dim: d.mount.is_none(), link: false, selected: active });
    let title = d.title();
    let tc = if d.mount.is_none() { t.text_dim } else if active { t.text_hi } else { t.text };
    let eject = d.mount.is_some() && !root && (d.removable || hov);
    raw(ui, PX, R::new(tx, rr.y + if ob { 4 } else { 1 }, rr.w - (tx - rr.x) - 8 - if eject { 22 } else { 0 }, 18), &title, tc);
    match &d.mount {
        // заполненность — шкала из клеток (у сети и телефонов её может не быть)
        Some(_) => match d.free {
            Some((free, total)) if total > 0 => {
                let used = 1.0 - free as f32 / total as f32;
                let c = if used > 0.9 { t.warn } else { t.red };
                if ob {
                    let g = R::new(tx, rr.y + 27, rr.w - (tx - rr.x) - 12, 4);
                    ui.cv.rounded(g, 2, t.surface_hi);
                    let fw = ((g.w as f32 * used).round() as i32).max(4).min(g.w);
                    ui.cv.rounded(R::new(g.x, g.y, fw, g.h), 2, c);
                } else {
                    ui.cv.gauge(R::new(tx, rr.y + 21, rr.w - 44, 6), 12, used, c, t.surface.lerp(t.border, 0.4), 1);
                }
            }
            _ => {
                let s = if d.kind == DevKind::Net { d.uri.split("://").next().filter(|s| !s.is_empty()).unwrap_or(&d.fstype).to_string() } else { String::new() };
                raw(ui, PX, R::new(tx, rr.y + if ob { 21 } else { 16 }, rr.w - (tx - rr.x) - 8, 16), &s, t.text_faint);
            }
        },
        None => {
            let s = if d.kind != DevKind::Disk && d.uri.is_empty() {
                "нужен gvfs-mtp"
            } else if d.locked {
                "зашифрован"
            } else {
                "не подключён"
            };
            ui.text_in(PX, R::new(tx, rr.y + if ob { 21 } else { 16 }, rr.w - (tx - rr.x) - 8, 16), s, t.text_faint);
        }
    }
    ui.zone(rr, Act::Dev(i), Cur::Pointer);
    if eject {
        gbtn(ui, R::new(rr.right() - 24, rr.y + 4, 20, 20), "up", false, true, Act::Eject(i));
    }
    y + dev_rh()
}

// ── сведения ────────────────────────────────────────────────────────────────
pub(crate) fn info(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    if !orbit::on() {
        ui.cv.fill(r, t.panel.alpha(0.6));
        ui.cv.fill(R::new(r.x, r.y, 1, r.h), t.border);
    }
    ui.zone(r, Act::Block, Cur::Default);
    let v = fm.v();
    let sel = v.selected();
    let x = r.x + 14;
    let w = r.w - 28;
    let mut y = r.y + 14;
    if sel.len() > 1 {
        let total: u64 = sel.iter().map(|e| e.size).sum();
        picons::draw(&mut ui.cv, &t, Kind::Other, Special::None, x + (w - 96) / 2, y, 6, picons::Look { dim: false, link: false, selected: false });
        y += 110;
        ui.text_center(PX, R::new(x, y, w, 20), &crate::tf!("выбрано: {}", "selected: {}", "selecionados: {}", sel.len()), t.text);
        y += 22;
        ui.cv.text_center(ui.f, PX, R::new(x, y, w, 20), &fsx::human(total), t.text_dim);
        return;
    }
    let e = sel.first().copied().or(v.cur_entry());
    let Some(e) = e else {
        ui.text_center(PX, R::new(x, r.y + r.h / 2 - 10, w, 20), "выбери файл", t.text_faint);
        return;
    };
    let big = 128;
    let shown_thumb = thumb_of(fm, e, 192);
    match shown_thumb {
        Some(img) => {
            let s = (w as f32 / img.w as f32).min(1.0);
            let (dw, dh) = ((img.w as f32 * s) as i32, (img.h as f32 * s) as i32);
            let tx = x + (w - dw) / 2;
            ui.cv.fill(R::new(tx - 3, y - 3, dw + 6, dh + 6), t.code_bg);
            ui.cv.image_scaled(&img, R::new(tx, y, dw, dh), 1.0);
            ui.cv.outline(R::new(tx - 3, y - 3, dw + 6, dh + 6), t.border, 1);
            y += dh + 14;
        }
        None => {
            let sp = if e.dir { crate::places::special_of(&e.path) } else { Special::None };
            picons::draw(&mut ui.cv, &t, mime::kind(e.mime), sp, x + (w - big) / 2, y, 8, picons::Look { dim: false, link: e.link, selected: false });
            y += big + 12;
        }
    }
    let lines = label_lines(ui.f, PX, &e.name, w, 3);
    for l in &lines {
        raw_center(ui, PX, R::new(x, y, w, 18), l, t.text);
        y += 18;
    }
    y += 8;
    ui.cv.fill(R::new(x, y, w, 1), t.border);
    y += 10;
    let mut kv = |ui: &mut Ui, k: &str, val: &str| {
        ui.text_in(PX, R::new(x, y, 90, 18), k, t.text_faint);
        raw(ui, PX, R::new(x + 92, y, w - 92, 18), val, t.text_dim);
        y += 20;
    };
    kv(ui, "тип", &mime::label(e.mime, &e.name));
    if !e.dir {
        kv(ui, "размер", &fsx::human(e.size));
    }
    kv(ui, "изменён", &fsx::when(e.mtime));
    if let Some(o) = &e.orig {
        kv(ui, "откуда", &o.parent().map(fsx::pretty).unwrap_or_default());
        kv(ui, "удалён", &fsx::when(e.deleted));
    }
    kv(ui, "права", &fsx::perm_str(e.mode));
    if e.link {
        if let Ok(tg) = std::fs::read_link(&e.path) {
            kv(ui, "ссылка на", &tg.display().to_string());
        }
    }
    // архив: что внутри (верхний уровень), не распаковывая; список читается в нити, пока ждём — кадры идут
    if !e.dir && crate::kinds::is_kind("archive", e) {
        y += 6;
        ui.cv.fill(R::new(x, y, w, 1), t.border);
        y += 10;
        match crate::archive::get(&e.path) {
            crate::archive::Prev::Loading => {
                ui.anim = true;
                let room = (r.bottom() - y - 12).clamp(0, 150);
                if room >= 70 {
                    neri_px::states::loading_state(ui, R::new(x - 6, y, w + 12, room), "читаю архив…");
                } else {
                    ui.text_in(PX, R::new(x, y, w, 18), "читаю архив…", t.text_faint);
                }
            }
            crate::archive::Prev::Failed(m) => {
                use neri_px::states::{self, Size, State};
                let line = if m.is_empty() { crate::i18n::tr("файл повреждён или это не архив").to_string() } else { m.clone() };
                states::show(ui, R::new(x - 6, y, w + 12, (r.bottom() - y - 12).clamp(60, 120)), State::error("архив не читается", &line).size(Size::Compact));
            }
            crate::archive::Prev::Done(s) => {
                let total = if s.more { format!("{}+", s.total) } else { s.total.to_string() };
                ui.text_in(PX, R::new(x, y, 90, 18), "внутри", t.text_faint);
                raw(ui, PX, R::new(x + 92, y, w - 92, 18), &crate::tf!("записей: {}", "entries: {}", "entradas: {}", total), t.text_dim);
                y += 24;
                let room = ((r.bottom() - y - 12) / 18).max(0) as usize;
                for (name, dir) in s.top.iter().take(room.saturating_sub(1).min(14)) {
                    if orbit::on() {
                        orbit::glyph(ui, if *dir { "folder" } else { "file" }, R::new(x, y, 16, 18), 14, t.text_faint);
                    } else {
                        ui.cv.icon(if *dir { "folder" } else { "copy" }, x, y + 2, 1, t.text_faint);
                    }
                    raw(ui, PX, R::new(x + 18, y, w - 18, 18), &if *dir { format!("{name}/") } else { name.clone() }, t.text_dim);
                    y += 18;
                }
                if s.top.len() > room.saturating_sub(1).min(14) {
                    ui.text_in(PX, R::new(x, y, w, 18), "…и другое", t.text_faint);
                }
            }
        }
        return;
    }
    // начало текстового файла — моноширинно не нужно: пиксельный шрифт и так ровный
    let k = mime::kind(e.mime);
    if matches!(k, Kind::Text | Kind::Code) && e.size < 2_000_000 {
        let mut pv = fm.preview.borrow_mut();
        if pv.as_ref().map(|p| p.0 != e.path).unwrap_or(true) {
            let lines: Vec<String> = std::fs::read(&e.path).ok().map(|b| String::from_utf8_lossy(&b[..b.len().min(4096)]).lines().take(40).map(|l| l.replace('\t', "  ")).collect()).unwrap_or_default();
            *pv = Some((e.path.clone(), lines));
        }
        if let Some((_, lines)) = pv.as_ref() {
            y += 8;
            let box_r = R::new(x - 4, y, w + 8, r.bottom() - y - 10);
            if box_r.h > 40 {
                ui.cv.pxbox(box_r, &BoxStyle::new(t.code_bg, t.border));
                ui.cv.push_clip(box_r.inset(4));
                let mut ly = box_r.y + 6;
                for l in lines {
                    if ly > box_r.bottom() {
                        break;
                    }
                    ui.cv.text(ui.f, PX, box_r.x + 8, ly, l, t.text_dim);
                    ly += 17;
                }
                ui.cv.pop_clip();
            }
        }
    }
}

// ── строка состояния ────────────────────────────────────────────────────────
pub(crate) fn status(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    let ob = orbit::on();
    if !ob {
        ui.cv.fill(r, t.panel.alpha(0.94));
        ui.cv.fill(R::new(r.x, r.y, r.w, 1), t.border);
    }
    ui.zone(r, Act::Block, Cur::Default);
    let v = fm.v();
    let dirs = v.items.iter().filter(|&&k| v.all[k].dir).count();
    let files = v.items.len() - dirs;
    let sel = v.selected();
    let mut s = crate::tf!("папок {} · файлов {}", "{} folders · {} files", "{} pastas · {} arquivos", dirs, files);
    if !sel.is_empty() {
        let size: u64 = sel.iter().filter(|e| !e.dir).map(|e| e.size).sum();
        if sel.iter().any(|e| !e.dir) {
            s += &crate::tf!("  ·  выбрано {} ({})", "  ·  {} selected ({})", "  ·  {} selecionados ({})", sel.len(), fsx::human(size));
        } else {
            s += &crate::tf!("  ·  выбрано {}", "  ·  {} selected", "  ·  {} selecionados", sel.len());
        }
    }
    if ob {
        ui.cv.text_in(ui.f, PX, R::new(r.x + 8, r.y, r.w / 2, r.h), &s, t.text_dim);
    } else {
        ui.cv.fill(R::new(r.x + 10, r.cy() - 2, 4, 4), t.red);
        ui.cv.text_in(ui.f, PX, R::new(r.x + 20, r.y, r.w / 2, r.h), &s, t.text_dim);
    }
    // справа: свободно на диске
    let mut rx = r.right() - if ob { 8 } else { 10 };
    if let Some((free, total)) = v.free.filter(|_| !v.trash) {
        let gw = 90;
        let used = 1.0 - free as f32 / total.max(1) as f32;
        if ob {
            let g = R::new(rx - gw, r.cy() - 2, gw, 4);
            ui.cv.rounded(g, 2, t.surface_hi);
            ui.cv.rounded(R::new(g.x, g.y, ((gw as f32 * used).round() as i32).clamp(4, gw), g.h), 2, if used > 0.9 { t.warn } else { t.red });
        } else {
            ui.cv.gauge(R::new(rx - gw, r.cy() - 4, gw, 8), 10, used, if used > 0.9 { t.warn } else { t.red }, t.surface.lerp(t.border, 0.4), 1);
        }
        rx -= gw + 8;
        let fs = crate::tf!("свободно {}", "{} free", "{} livres", fsx::human(free));
        let fw = ui.f.width(PX, &fs);
        ui.cv.text_in(ui.f, PX, R::new(rx - fw, r.y, fw, r.h), &fs, t.text_faint);
        rx -= fw + 16;
    }
    // задачи: шкала, имя, отмена
    if let Some(j) = fm.jobs.first() {
        let jw = 330.min(rx - r.x - r.w / 2 + 120).max(160);
        let jx = rx - jw;
        let what = match j.kind {
            crate::ops::Kind::Copy => "копирую",
            crate::ops::Kind::Move => "переношу",
            crate::ops::Kind::Trash => "в корзину",
            crate::ops::Kind::Delete => "удаляю",
            crate::ops::Kind::Extract => "распаковываю",
            crate::ops::Kind::Compress => "сжимаю",
            crate::ops::Kind::Restore => "возвращаю",
            crate::ops::Kind::Link => "ссылки",
        };
        let paused = j.pause.load(std::sync::atomic::Ordering::Relaxed);
        let lw = ui.text_in(PX, R::new(jx, r.y, 110, r.h), if paused { "на паузе" } else { what }, if paused { t.warn } else { t.text });
        let gx = jx + lw + 8;
        // пауза — у долгих дел, где есть что остановить: копирование, перенос, распаковка, сжатие
        let can_pause = matches!(j.kind, crate::ops::Kind::Copy | crate::ops::Kind::Move | crate::ops::Kind::Extract | crate::ops::Kind::Compress);
        let bar_w = jw - lw - if can_pause { 66 } else { 40 };
        let k = if j.total > 0 { j.done as f32 / j.total as f32 } else { ((fm.born.elapsed().as_millis() / 120) % 12) as f32 / 12.0 };
        if ob {
            let g = R::new(gx, r.cy() - 2, bar_w, 4);
            ui.cv.rounded(g, 2, t.surface_hi);
            ui.cv.rounded(R::new(g.x, g.y, ((bar_w as f32 * k).round() as i32).clamp(4, bar_w), g.h), 2, if paused { t.warn } else { t.red });
        } else {
            ui.cv.gauge(R::new(gx, r.cy() - 4, bar_w, 8), 14, k, if paused { t.warn } else { t.ember }, t.surface.lerp(t.border, 0.4), 1);
        }
        if can_pause {
            gbtn(ui, R::new(jx + jw - 52, r.y + 3, 20, r.h - 6), if paused { "play" } else { "pause" }, paused, true, Act::JobPause(j.id));
        }
        gbtn(ui, R::new(jx + jw - 26, r.y + 3, 20, r.h - 6), "close", false, true, Act::JobCancel(j.id));
        ui.anim = true;
    }
}

pub(crate) fn toast(ui: &mut Ui, fm: &Fm, w: i32, bottom: i32) {
    let Some((s, born)) = &fm.toast else { return };
    let t = ui.t;
    let el = born.elapsed().as_millis() as f32;
    if el > 3200.0 {
        return;
    }
    ui.anim = true;
    let tw = ui.w(PX, s).min(w - 80) + 36;
    let r = R::new((w - tw) / 2, bottom - 46, tw, 32);
    if orbit::on() {
        let k = orbit::tok(ui);
        ui.cv.glass(r, neri_px::tokens::pill(r.h), k.glass.popup_solid, k.border.glass, k.border.highlight, 6);
        orbit::glyph(ui, "info", R::new(r.x + 10, r.y, 18, r.h), 14, k.roles.accent);
    } else {
        ui.cv.pxbox(r, &BoxStyle::new(t.panel.alpha(0.97), t.red).shadow(3));
        ui.cv.fill(R::new(r.x + 12, r.cy() - 3, 6, 6), t.red);
    }
    ui.text_in(PX, R::new(r.x + 26, r.y, r.w - 32, r.h), s, t.text);
    ui.zone(r, Act::Toast, Cur::Pointer);
    if orbit::on() {
        return;
    }
    let k = if el < 2800.0 { ease(*born, 180.0, fm) } else { 1.0 - (el - 2800.0) / 400.0 };
    if k < 1.0 {
        ui.cv.dissolve_rect(R::new(r.x, r.y, r.w + 4, r.h + 4), k.max(0.0), 2);
    }
}

// ── выбор файлов: имя, фильтр, кнопки ───────────────────────────────────────
pub(crate) fn pick_bar(ui: &mut Ui, fm: &Fm, r: R) {
    let t = ui.t;
    let Some(p) = &fm.pick else { return };
    let ob = orbit::on();
    if !ob {
        ui.cv.fill(r, t.panel.alpha(0.96));
        ui.cv.fill(R::new(r.x, r.y, r.w, 1), t.border);
    }
    ui.zone(r, Act::Block, Cur::Default);
    let bh = 32;
    let by = r.y + (r.h - bh) / 2 + if ob { 0 } else { -1 };
    let mut rx = r.right() - 12;
    let ok_w = ui.w(PX, &p.accept).max(60) + 36;
    rx -= ok_w;
    ui.button(R::new(rx, by, ok_w, bh), &p.accept, "check", Tone::Primary, false, true, Act::PickOk);
    rx -= 8;
    let cw = ui.w(PX, "отмена") + 30;
    rx -= cw;
    ui.button(R::new(rx, by, cw, bh), "отмена", "", Tone::Plain, false, true, Act::PickCancel);
    rx -= 16;
    let mut x = r.x + 12;
    if !p.filters.is_empty() {
        let name = p.filters.get(p.filter).map(|f| f.0.clone()).unwrap_or_default();
        let fw = (ui.f.width(PX, &name) + 44).clamp(120, 260);
        rx -= fw;
        let fr = R::new(rx, by, fw, bh);
        let hov = ui.hover(fr);
        if ob {
            let k = orbit::tok(ui);
            orbit::pill(ui, fr, k.glass.card_hover.alpha(if hov { 0.9 } else { 0.6 }), if hov { k.border.glass_hover } else { k.border.soft });
            ui.cv.text_in(ui.f, PX, R::new(fr.x + 14, fr.y, fr.w - 40, fr.h), &name, t.text);
            orbit::glyph(ui, "chevron-down", R::new(fr.right() - 28, fr.y, 20, fr.h), 12, t.text_dim);
        } else {
            ui.cv.pxbox(fr, &BoxStyle::new(t.surface, if hov { t.red } else { t.border }).shadow(2).bevel(true));
            ui.cv.text_in(ui.f, PX, R::new(fr.x + 10, fr.y, fr.w - 34, fr.h), &name, t.text);
            ui.cv.icon("down", fr.right() - 22, fr.cy() - 7, 2, t.text_dim);
        }
        ui.zone(fr, Act::PickFilter, Cur::Pointer);
        rx -= 10;
    }
    if p.save {
        // подпись шириной в само слово на языке интерфейса
        let lw = ui.w(PX, "имя");
        ui.text_in(PX, R::new(x, by, lw + 2, bh), "имя", t.text_dim);
        x += lw + 12;
        let nr = R::new(x, by, (rx - x).max(80), bh);
        if ob {
            let k = orbit::tok(ui);
            orbit::pill(ui, nr, t.code_bg, if p.name_focus { k.border.focus } else { k.border.soft });
        } else {
            ui.cv.pxbox(nr, &BoxStyle::new(t.code_bg, if p.name_focus { t.red } else { t.border }));
        }
        field_text(ui, R::new(nr.x + if ob { 14 } else { 10 }, nr.y, nr.w - 28, nr.h), &p.name, "имя файла", p.name_focus);
        ui.zone(nr, Act::PickName, Cur::Text);
        if let Some(o) = &p.overwrite {
            let s = crate::tf!("«{}» уже есть — нажми ещё раз, чтобы заменить", "“{}” exists — press again to replace", "“{}” já existe — pressione novamente para substituir", o.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
            let sw = ui.f.width(PX, &s) + 24;
            let wr = R::new(nr.x, r.y - 34, sw, 28);
            ui.cv.pxbox(wr, &BoxStyle::new(t.panel, t.warn).shadow(3));
            ui.cv.text_in(ui.f, PX, R::new(wr.x + 12, wr.y, wr.w - 16, wr.h), &s, t.warn);
        }
    } else {
        let sel = fm.v().selected();
        let s = if sel.is_empty() {
            crate::i18n::tr(if p.dirs { "выбери папку (или открой её и нажми «выбрать»)" } else { "выбери файл двойным щелчком или кнопкой" }).to_string()
        } else {
            sel.iter().map(|e| e.name.clone()).collect::<Vec<_>>().join(", ")
        };
        ui.cv.text_in(ui.f, PX, R::new(x, by, rx - x, bh), &s, t.text_dim);
    }
}

// ── меню ────────────────────────────────────────────────────────────────────
pub fn menu_rect(m: &Menu, items: &[crate::fm::MItem], x: i32, y: i32, w: i32, h: i32, mw: i32) -> R {
    let mh = menu_h(items) + if m.title.is_empty() || m.title == "≡" { 0 } else { 26 };
    let mut mx = x;
    let mut my = y;
    if mx + mw > w - 4 {
        mx = (w - mw - 4).max(4);
    }
    if my + mh > h - 4 {
        my = (y - mh).max(4);
    }
    R::new(mx, my, mw, mh)
}

/// ширина меню по самому длинному пункту
pub(crate) fn menu_w(ui: &mut Ui, items: &[crate::fm::MItem]) -> i32 {
    let mut w = 0;
    for it in items.iter().filter(|i| !i.is_sep()) {
        let lw = ui.w(PX, &it.label);
        let kw = if it.key.is_empty() { if it.sub.is_empty() { 0 } else { 16 } } else { ui.f.width(PX, it.key) };
        w = w.max(lw + kw + 64);
    }
    w.clamp(170, 380)
}

pub fn menu_h(items: &[crate::fm::MItem]) -> i32 {
    items.iter().map(|i| if i.is_sep() { 9 } else { MROW }).sum::<i32>() + 8
}

pub(crate) fn menu_items(ui: &mut Ui, items: &[crate::fm::MItem], r: R, hover: Option<usize>, open_sub: Option<usize>, sub: bool) {
    let t = ui.t;
    let mut y = r.bottom() - menu_h(items) + 4;
    for (i, it) in items.iter().enumerate() {
        if it.is_sep() {
            ui.cv.fill(R::new(r.x + 8, y + 4, r.w - 16, 1), t.border);
            y += 9;
            continue;
        }
        let row = R::new(r.x + 4, y, r.w - 8, MROW);
        let hov = it.on && (ui.hover(row) || hover == Some(i) || open_sub == Some(i));
        if orbit::on() {
            let k = orbit::tok(ui);
            if hov {
                orbit::hover(ui, row);
            }
            let fg = if !it.on { t.text_faint } else { t.text };
            if let Some(c) = it.check {
                let b = R::new(row.x + 8, row.cy() - 7, 14, 14);
                if c {
                    ui.cv.rounded(b, 4, k.roles.accent);
                    orbit::glyph_fill(ui, "check", b, 10, k.on_accent);
                } else {
                    ui.cv.round_outline(b, 4, k.border.glass);
                }
            } else if !it.icon.is_empty() {
                orbit::glyph(ui, orbit::menu_icon(it.icon), R::new(row.x + 6, row.y, 18, row.h), 14, if it.on { k.roles.accent } else { t.text_faint });
            }
            let kw = if it.key.is_empty() { 20 } else { ui.f.width(PX, it.key) + 16 };
            ui.text_in(PX, R::new(row.x + 30, row.y, row.w - 30 - kw, row.h), &it.label, fg);
            if !it.sub.is_empty() {
                orbit::glyph(ui, "chevron-right", R::new(row.right() - 22, row.y, 16, row.h), 10, t.text_dim);
            } else if !it.key.is_empty() {
                ui.cv.text_right(ui.f, PX, R::new(row.x, row.y, row.w - 10, row.h), it.key, t.text_faint);
            }
            if it.on {
                ui.zone(row, if sub { Act::MSub(i) } else { Act::MItem(i) }, Cur::Pointer);
            }
            y += MROW;
            continue;
        }
        if hov {
            ui.cv.pxbox(row, &BoxStyle::new(t.blood, C(0)));
            ui.cv.fill(R::new(row.x, row.y + 3, 2, row.h - 6), t.ember);
        }
        let fg = if !it.on { t.text_faint } else if hov { t.text_hi } else { t.text };
        if let Some(c) = it.check {
            let b = R::new(row.x + 8, row.cy() - 5, 10, 10);
            ui.cv.outline(b, if hov { fg } else { t.border.lerp(t.red, 0.5) }, 1);
            if c {
                ui.cv.fill(b.inset(2), t.ember);
            }
        } else if !it.icon.is_empty() {
            ui.cv.icon(it.icon, row.x + 7, row.cy() - 7, 2, if hov { fg } else { t.red });
        }
        let kw = if it.key.is_empty() { 20 } else { ui.f.width(PX, it.key) + 16 };
        ui.text_in(PX, R::new(row.x + 28, row.y, row.w - 28 - kw, row.h), &it.label, fg);
        if !it.sub.is_empty() {
            ui.cv.icon("right", row.right() - 16, row.cy() - 4, 1, fg);
        } else if !it.key.is_empty() {
            ui.cv.text_right(ui.f, PX, R::new(row.x, row.y, row.w - 8, row.h), it.key, if hov { t.text } else { t.text_faint });
        }
        if it.on {
            ui.zone(row, if sub { Act::MSub(i) } else { Act::MItem(i) }, Cur::Pointer);
        }
        y += MROW;
    }
}

pub(crate) fn menu(ui: &mut Ui, fm: &Fm, m: &Menu, w: i32, h: i32) {
    let t = ui.t;
    ui.zone(R::new(0, 0, w, h), Act::MenuBg, Cur::Default);
    let mw = menu_w(ui, &m.items);
    let r = menu_rect(m, &m.items, m.x, m.y, w, h, mw);
    let ob = orbit::on();
    // Orbit: the shared Pop reveal (fade, rise, small overshoot); the old looks keep their pixel dissolve
    let (fr, running) = orbit::frame(fm, neri_px::motion::Reveal::Pop, neri_px::motion::Group::Popup, m.born, true);
    let k = if ob { 1.0 } else { ease(m.born, 150.0, fm) };
    let rise = if ob { fr.dy.round() as i32 } else { ((1.0 - k) * 6.0) as i32 };
    let r = R::new(r.x, r.y + rise, r.w, r.h);
    if ob {
        ui.cv.opacity = fr.alpha;
        ui.anim |= running;
        orbit::popup(ui, r);
    } else {
        ui.cv.pxbox(r, &BoxStyle::new(t.panel.alpha(0.98), t.border.lerp(t.red, 0.5)).shadow(4));
    }
    ui.zone(r, Act::Block, Cur::Default);
    if !m.title.is_empty() && m.title != "≡" && ob {
        let hr = R::new(r.x + 1, r.y + 4, r.w - 2, 22);
        let cap = crate::i18n::tr(&m.title).to_uppercase();
        ui.cv.text_in(ui.f, PX, R::new(hr.x + 14, hr.y, hr.w - 20, hr.h), &cap, orbit::tok(ui).text_muted.lerp(t.text_dim, 0.5));
    } else if !m.title.is_empty() && m.title != "≡" {
        let hr = R::new(r.x + 1, r.y + 1, r.w - 2, 24);
        ui.cv.fill(R::new(hr.x + 8, hr.cy() - 2, 4, 4), t.red);
        ui.cv.text_in(ui.f, PX, R::new(hr.x + 18, hr.y, hr.w - 24, hr.h), &m.title, t.red);
        ui.cv.fill(R::new(hr.x + 6, hr.bottom(), hr.w - 12, 1), t.border);
    }
    menu_items(ui, &m.items, r, m.hover, m.sub.map(|s| s.0), false);
    ui.cv.opacity = 1.0;
    if !ob && k < 1.0 {
        ui.cv.dissolve_rect(R::new(r.x, r.y, r.w + 4, r.h + 4), k, 2);
        ui.anim = true;
    }
    // подменю справа от пункта (не влезает — слева)
    if let Some((si, born)) = m.sub {
        let it = &m.items[si];
        if it.sub.is_empty() {
            return;
        }
        let mut y = r.bottom() - menu_h(&m.items) + 4;
        for item in &m.items[..si] {
            y += if item.is_sep() { 9 } else { MROW };
        }
        let sh = menu_h(&it.sub);
        let sw = menu_w(ui, &it.sub);
        let mut sx = r.right() - 4;
        if sx + sw > w - 4 {
            sx = r.x - sw + 4;
        }
        let sy = (y - 4).min(h - sh - 4).max(4);
        let sr = R::new(sx, sy, sw, sh);
        if ob {
            orbit::popup(ui, sr);
        } else {
            ui.cv.pxbox(sr, &BoxStyle::new(t.panel.alpha(0.98), t.border.lerp(t.red, 0.5)).shadow(4));
        }
        ui.zone(sr, Act::Block, Cur::Default);
        menu_items(ui, &it.sub, sr, m.sub_hover, None, true);
        let k = if ob { 1.0 } else { ease(born, 120.0, fm) };
        if k < 1.0 {
            ui.cv.dissolve_rect(R::new(sr.x, sr.y, sr.w + 4, sr.h + 4), k, 2);
            ui.anim = true;
        }
    }
}

#[cfg(test)]
mod side_tests {
    use super::*;

    #[test]
    fn the_sidebar_offset_stays_inside_the_content() {
        // content 900 tall in a 600 view: 0..=300
        assert_eq!(clamp_side(-40, 900, 600), 0);
        assert_eq!(clamp_side(120, 900, 600), 120);
        assert_eq!(clamp_side(999, 900, 600), 300);
        // it all fits (or was folded shorter): no offset, never negative
        assert_eq!(clamp_side(80, 500, 600), 0);
        assert_eq!(clamp_side(80, 0, 600), 0);
    }
}
