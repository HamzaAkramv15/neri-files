// Значки файлов. В сглаженных стилях — из системного набора значков (если в нём нашёлся нужный).
// В пиксельном — битмапы 16×16 в цветах темы, масштаб — целыми клетками.
// Папка — в акценте, документ — светлый лист с загнутым углом и глифом типа (те же 7×7, что
// в шелле). Особые папки (дом, загрузки…) несут свой глиф, ссылки — стрелку в углу.

use crate::gfx::{icon7, Canvas, C, R};
use crate::mime::Kind;
use crate::theme::Theme;

const FOLDER: [&str; 16] = [
    "................",
    ".OOOOO..........",
    "ODDDDDO.........",
    "ODDDDDO.........",
    "ODDDDDDOOOOOOOO.",
    "OEEEEEEEEEEEEEEO",
    "OAAAAAAAAAAAAAAO",
    "OAAAAAAAAAAAAAAO",
    "OAAAAAAAAAAAAAAO",
    "OAAAAAAAAAAAAAAO",
    "OAAAAAAAAAAAAAAO",
    "OAAAAAAAAAAAAAAO",
    "OAAAAAAAAAAAAAAO",
    "ODDDDDDDDDDDDDDO",
    ".OOOOOOOOOOOOOO.",
    "................",
];

const PAGE: [&str; 16] = [
    ".OOOOOOOOOO.....",
    ".OPPPPPPPPOO....",
    ".OPPPPPPPPOFO...",
    ".OPPPPPPPPOFFO..",
    ".OPPPPPPPPOOOOO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OPPPPPPPPPPPPO.",
    ".OFFFFFFFFFFFFO.",
    ".OOOOOOOOOOOOOO.",
];

const TRASH: [&str; 16] = [
    "................",
    "......OOOO......",
    ".OOOOOOOOOOOOOO.",
    ".OEEEEEEEEEEEEO.",
    ".OOOOOOOOOOOOOO.",
    "..OAAAAAAAAAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OAAAAAAAAAAO..",
    "..ODDDDDDDDDDO..",
    "...OOOOOOOOOO...",
    "................",
];

const TRASH_FULL: [&str; 16] = [
    "................",
    "....PP..FP......",
    "...PFP.PPF.P....",
    ".OOOOOOOOOOOOOO.",
    ".OEEEEEEEEEEEEO.",
    ".OOOOOOOOOOOOOO.",
    "..OAAAAAAAAAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OADAADAADAAO..",
    "..OAAAAAAAAAAO..",
    "..ODDDDDDDDDDO..",
    "...OOOOOOOOOO...",
    "................",
];

const DRIVE: [&str; 16] = [
    "................",
    "................",
    "................",
    ".OOOOOOOOOOOOOO.",
    "OPPPPPPPPPPPPPPO",
    "OPPPPPPPPPPPPPPO",
    "OPPPPPPPPPPPPPPO",
    "OPPPPPPPPPPPPPPO",
    "OOOOO......OOOOO",
    "OFFFFFFFFFFFFFFO",
    "OFFFFFFFFFFAAFFO",
    "OFFFFFFFFFFFFFFO",
    ".OOOOOOOOOOOOOO.",
    "................",
    "................",
    "................",
];

const USB: [&str; 16] = [
    "................",
    "....OOOOOOOO....",
    "....OPPPPPPO....",
    "....OPFPPFPO....",
    "....OPPPPPPO....",
    "...OOOOOOOOOO...",
    "...OEEEEEEEEO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...ODDDDDDDDO...",
    "....OOOOOOOO....",
    "................",
];

const PHONE: [&str; 16] = [
    "................",
    "....OOOOOOOO....",
    "...OPPPPPPPPO...",
    "...OPPOOOOPPO...",
    "...OAAAAAAAAO...",
    "...OAEEEEEEAO...",
    "...OAEAAAAAAO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...OAAAAAAAAO...",
    "...ODDDDDDDDO...",
    "...OPPPPPPPPO...",
    "...OPPPOOPPPO...",
    "....OOOOOOOO....",
    "................",
];

const CAMERA: [&str; 16] = [
    "................",
    "................",
    ".....OOOOOO.....",
    "....OPPPPPPO....",
    "....OPPPPPPO....",
    ".OOOOOOOOOOOOOO.",
    "OPPPPPOOOOPPEEPO",
    "OPPPPOAAAAOPPPPO",
    "OPPPOAAEEAAOPPPO",
    "OPPPOAAEAAAOPPPO",
    "OPPPOAAAAAAOPPPO",
    "OPPPPOAAAAOPPPPO",
    "OFFFFFOOOOFFFFFO",
    ".OOOOOOOOOOOOOO.",
    "................",
    "................",
];

const NET: [&str; 16] = [
    "................",
    "..OOOOOOOOOOOO..",
    "..OPPPPPPPPPPO..",
    "..OPAAAAAAAAPO..",
    "..OPAEEAAAAAPO..",
    "..OPAAAAAAAAPO..",
    "..OPAAAAAAAAPO..",
    "..OPAAAAAAAAPO..",
    "..OPPPPPPPPPPO..",
    "..OOOOOOOOOOOO..",
    ".......OO.......",
    ".......OO.......",
    "OOOOO......OOOOO",
    "OFFFO......OFFFO",
    "OOOOO......OOOOO",
    "................",
];

/// дополнительные глифы 7×7 для типов файлов
fn glyph(name: &str) -> Option<&'static [&'static str; 7]> {
    Some(match name {
        "lines" => &["#####..", ".......", "######.", ".......", "####...", ".......", "#####.."],
        "code" => &[".......", "..#.#..", ".#..#..", "#...#..", ".#.#...", "..##.#.", "...#..."],
        "zip" => &["...#...", "..#....", "...#...", "..#....", "..###..", "..#.#..", "..###.."],
        "term" => &["#......", ".#.....", "..#....", ".#.....", "#......", ".......", "...####"],
        "font" => &["..#....", ".#.#...", "#...#..", "#####..", "#...#..", "#...#.#", ".....##"],
        "disc" => &["..###..", ".#...#.", "#..#..#", "#.#.#.#", "#..#..#", ".#...#.", "..###.."],
        "box" => &["..###..", ".#...#.", "#######", "#..#..#", "#..#..#", "#..#..#", "#######"],
        "globe" => &["..###..", ".#.#.#.", "#######", "#..#..#", "#######", ".#.#.#.", "..###.."],
        "pdf" => &["###....", "#.#....", "###....", "#......", "#..###.", "...#..#", "...###."],
        "house" => &["...#...", "..###..", ".#####.", "#######", ".#...#.", ".#.#.#.", ".#.#.#."],
        "screen" => &["#######", "#.....#", "#.....#", "#.....#", "#######", "...#...", "..###.."],
        "film" => &["#.###.#", "#######", "#.....#", "#.....#", "#.....#", "#######", "#.###.#"],
        "star" => &["...#...", "...#...", "#######", ".#####.", "..###..", ".##.##.", "#.....#"],
        "root" => &["#######", "#.....#", "#.###.#", "#.....#", "#.###.#", "#.....#", "#######"],
        _ => return icon7(name),
    })
}

/// особая папка: свой глиф на значке
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Special {
    None,
    Home,
    Desktop,
    Docs,
    Downloads,
    Music,
    Pictures,
    Videos,
    Trash,
    TrashFull,
    Drive,
    Usb,
    Root,
    Star,
    Phone,
    Camera,
    Net,
}

fn bitmap(cv: &mut Canvas, rows: &[&str; 16], x: i32, y: i32, u: i32, pal: &dyn Fn(u8) -> Option<C>) {
    for (j, row) in rows.iter().enumerate() {
        let b = row.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let ch = b[i];
            let Some(c) = pal(ch) else {
                i += 1;
                continue;
            };
            // одинаковые клетки подряд — одним прямоугольником
            let mut k = i + 1;
            while k < b.len() && b[k] == ch {
                k += 1;
            }
            cv.fill(R::new(x + i as i32 * u, y + j as i32 * u, (k - i) as i32 * u, u), c);
            i = k;
        }
    }
}

/// the ink box of a 7x7 glyph: (first column, first row, width, height) in cells
fn ink_box(rows: &[&str; 7]) -> (i32, i32, i32, i32) {
    let (mut x0, mut y0, mut x1, mut y1) = (7, 7, -1, -1);
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                (x0, y0, x1, y1) = (x0.min(i as i32), y0.min(j as i32), x1.max(i as i32), y1.max(j as i32));
            }
        }
    }
    (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
}

/// where the top left cell of a glyph goes so that its ink is centred on (cx2, cy2) / 2 cells (rounded to a pixel: at most half a pixel off)
fn glyph_origin(rows: &[&str; 7], u: i32, cx2: i32, cy2: i32) -> (i32, i32) {
    let (ix, iy, iw, ih) = ink_box(rows);
    ((cx2 * u - iw * u) / 2 - ix * u, (cy2 * u - ih * u) / 2 - iy * u)
}

/// a glyph whose INK is centred on (cx2, cy2), both in cells of the 16 grid times two (so half cells can be asked for)
fn glyph_at(cv: &mut Canvas, name: &str, (x, y): (i32, i32), u: i32, (cx2, cy2): (i32, i32), c: C) {
    if let Some(rows) = glyph(name) {
        let (gx, gy) = glyph_origin(rows, u, cx2, cy2);
        let (gx, gy) = (x + gx, y + gy);
        for (j, row) in rows.iter().enumerate() {
            for (i, ch) in row.bytes().enumerate() {
                if ch == b'#' {
                    cv.fill(R::new(gx + i as i32 * u, gy + j as i32 * u, u, u), c);
                }
            }
        }
    }
}

pub fn kind_glyph(k: Kind) -> &'static str {
    match k {
        Kind::Image => "image",
        Kind::Video => "film",
        Kind::Audio => "music",
        Kind::Text => "lines",
        Kind::Code => "code",
        Kind::Doc => "lines",
        Kind::Pdf => "pdf",
        Kind::Archive => "zip",
        Kind::Exec => "term",
        Kind::Font => "font",
        Kind::Disk => "disc",
        Kind::Package => "box",
        Kind::Web => "globe",
        Kind::Dir | Kind::Other => "",
    }
}

thread_local! {
    /// системный набор значков для сглаженных стилей: заводится при первом значке
    static SYSTEM: std::cell::RefCell<Option<neri_px::icons::Icons>> = const { std::cell::RefCell::new(None) };
}

/// имя значка по спецификации freedesktop
fn system_name(kind: Kind, sp: Special) -> &'static str {
    match sp {
        Special::Home => return "user-home",
        Special::Desktop => return "user-desktop",
        Special::Docs => return "folder-documents",
        Special::Downloads => return "folder-download",
        Special::Music => return "folder-music",
        Special::Pictures => return "folder-pictures",
        Special::Videos => return "folder-videos",
        Special::Trash => return "user-trash",
        Special::TrashFull => return "user-trash-full",
        Special::Drive | Special::Root => return "drive-harddisk",
        Special::Usb => return "drive-removable-media",
        Special::Phone => return "phone",
        Special::Camera => return "camera-photo",
        Special::Net => return "folder-remote",
        Special::Star | Special::None => {}
    }
    match kind {
        Kind::Dir => "folder",
        Kind::Image => "image-x-generic",
        Kind::Video => "video-x-generic",
        Kind::Audio => "audio-x-generic",
        Kind::Code => "text-x-script",
        Kind::Doc => "x-office-document",
        Kind::Pdf => "application-pdf",
        Kind::Archive | Kind::Package => "package-x-generic",
        Kind::Exec => "application-x-executable",
        Kind::Font => "font-x-generic",
        Kind::Disk => "media-optical",
        Kind::Web => "text-html",
        Kind::Text | Kind::Other => "text-x-generic",
    }
}

/// значок из системного набора; false — такого нет, рисуем свой
fn draw_system(cv: &mut Canvas, kind: Kind, sp: Special, x: i32, y: i32, size: i32, k: f32) -> bool {
    let img = SYSTEM.with(|s| {
        let mut s = s.borrow_mut();
        let ic = s.get_or_insert_with(|| neri_px::icons::Icons::new(&neri_px::icons::system_theme()));
        ic.get(system_name(kind, sp), size)
    });
    match img {
        Some(i) => {
            cv.image(&i, x + (size - i.w) / 2, y + (size - i.h) / 2, k);
            true
        }
        None => false,
    }
}

/// забыть набор значков: сменилась тема
pub fn reset_system() {
    SYSTEM.with(|s| *s.borrow_mut() = None);
}

pub struct Look {
    pub dim: bool,
    pub link: bool,
    pub selected: bool,
}

/// значок размера 16·u в (x, y)
#[allow(clippy::too_many_arguments)]
pub fn draw(cv: &mut Canvas, t: &Theme, kind: Kind, sp: Special, x: i32, y: i32, u: i32, lk: Look) {
    let u = u.max(1);
    if crate::orbit::on() {
        return orbit_icon(cv, t, kind, sp, x, y, 16 * u, lk);
    }
    let k = if lk.dim { 0.55 } else { 1.0 };
    let dark = t.blood.lerp(C(0xff000000), 0.45);
    if cv.style.smooth && draw_system(cv, kind, sp, x, y, 16 * u, k) {
        if lk.link {
            let b = R::new(x, y + 10 * u, 6 * u, 6 * u);
            cv.fill(b, t.panel.fade(k));
            cv.icon_in("arrow", b, u.max(1) / 2 + (u == 1) as i32, t.text.fade(k));
        }
        return;
    }
    let accent = if lk.selected { t.ember } else { t.red };
    // бумага — светлая в обеих темах (в светлой текст тёмный, брать его нельзя)
    let (paper, fold) = if t.light {
        (t.code_bg.lerp(t.bg, 0.3).alpha(1.0), t.surface_hi.lerp(t.text_faint, 0.25).alpha(1.0))
    } else {
        (t.text.lerp(t.surface_hi, 0.18), t.text_dim.lerp(t.surface_hi, 0.2))
    };
    let pal = |ch: u8| -> Option<C> {
        let c = match ch {
            b'O' => dark,
            b'A' => accent,
            b'D' => t.blood,
            b'E' => t.ember.lerp(C(0xffffffff), 0.15),
            b'P' => paper,
            b'F' => fold,
            _ => return None,
        };
        Some(c.fade(k))
    };
    let (rows, g, gc): (&[&str; 16], &str, C) = match (kind, sp) {
        (_, Special::Trash) => (&TRASH, "", dark),
        (_, Special::TrashFull) => (&TRASH_FULL, "", dark),
        (_, Special::Drive) => (&DRIVE, "", dark),
        (_, Special::Root) => (&DRIVE, "", dark),
        (_, Special::Usb) => (&USB, "", dark),
        (_, Special::Phone) => (&PHONE, "", dark),
        (_, Special::Camera) => (&CAMERA, "", dark),
        (_, Special::Net) => (&NET, "", dark),
        (Kind::Dir, s) => (
            &FOLDER,
            match s {
                Special::Home => "house",
                Special::Desktop => "screen",
                Special::Docs => "lines",
                Special::Downloads => "down",
                Special::Music => "music",
                Special::Pictures => "image",
                Special::Videos => "film",
                Special::Star => "star",
                _ => "",
            },
            t.blood.lerp(C(0xff000000), 0.25),
        ),
        (k2, _) => (&PAGE, kind_glyph(k2), accent),
    };
    bitmap(cv, rows, x, y, u, &pal);
    if !g.is_empty() {
        // the glyph sits in the middle of the box across, and in the middle of the body below the lid (rows 6..13) down
        glyph_at(cv, g, (x, y), u, (16, 19), gc.fade(k));
    }
    if lk.link {
        // стрелка ссылки: тёмная плашка 6×6 в левом нижнем углу
        let b = R::new(x, y + 10 * u, 6 * u, 6 * u);
        cv.fill(b, dark.fade(k));
        cv.fill(R::new(b.x + u, b.y + u, 4 * u, 4 * u), t.ember.fade(k));
        cv.fill(R::new(b.x + 2 * u, b.y + 3 * u, u, u), dark.fade(k));
        cv.fill(R::new(b.x + 2 * u, b.y + 2 * u, 2 * u, u), dark.fade(k));
    }
}

/// the line glyph that stands for a place or a kind of file in the Orbit look
fn orbit_name(kind: Kind, sp: Special) -> &'static str {
    match sp {
        Special::Home => return "home",
        Special::Desktop => return "screen",
        Special::Docs => return "file",
        Special::Downloads => return "download",
        Special::Music => return "music",
        Special::Pictures => return "image",
        Special::Videos => return "video",
        Special::Trash | Special::TrashFull => return "trash",
        Special::Drive | Special::Root => return "disk",
        Special::Usb => return "usb",
        Special::Phone => return "phone",
        Special::Camera => return "camera",
        Special::Net => return "globe",
        Special::Star => return "star",
        Special::None => {}
    }
    match kind {
        Kind::Dir => "folder",
        Kind::Image => "image",
        Kind::Video => "video",
        Kind::Audio => "music",
        Kind::Text | Kind::Doc => "notes",
        Kind::Code => "code",
        Kind::Pdf | Kind::Other => "file",
        Kind::Archive | Kind::Package => "clipboard",
        Kind::Exec => "term",
        Kind::Font => "text",
        Kind::Disk => "disc",
        Kind::Web => "globe",
    }
}

/// Orbit: a tinted tile with a line glyph (derived from the Settings sidebar tiles); a link gets a small arrow badge
#[allow(clippy::too_many_arguments)]
fn orbit_icon(cv: &mut Canvas, t: &Theme, kind: Kind, sp: Special, x: i32, y: i32, size: i32, lk: Look) {
    let k = crate::orbit::tok_of(t, cv.style.radius as i32);
    let name = orbit_name(kind, sp);
    let c = crate::orbit::tone(&k, name);
    let was = cv.opacity;
    if lk.dim {
        cv.opacity = was * 0.55;
    }
    let tile = crate::orbit::file_tile(cv, &k, name, R::new(x, y, size, size), c, lk.selected);
    if lk.link {
        let b = (tile.w / 3).max(12) / 2 * 2;
        let br = R::new(tile.x - 2, tile.bottom() - b + 2, b, b);
        cv.rounded(br, b / 2, k.bg_crust.alpha(1.0));
        cv.round_outline(br, b / 2, k.border.glass);
        crate::orbit::glyph_on(cv, &k, "arrow-right", br, (b - 4) / 2 * 2, k.roles.accent);
    }
    cv.opacity = was;
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETS: [(&str, &[&str; 16]); 9] = [("FOLDER", &FOLDER), ("PAGE", &PAGE), ("TRASH", &TRASH), ("TRASH_FULL", &TRASH_FULL), ("DRIVE", &DRIVE), ("USB", &USB), ("PHONE", &PHONE), ("CAMERA", &CAMERA), ("NET", &NET)];

    fn ink(rows: &[&str; 16]) -> (usize, usize, usize, usize) {
        let (mut x0, mut y0, mut x1, mut y1) = (16, 16, 0, 0);
        for (j, r) in rows.iter().enumerate() {
            for (i, c) in r.bytes().enumerate() {
                if c != b'.' {
                    (x0, y0, x1, y1) = (x0.min(i), y0.min(j), x1.max(i + 1), y1.max(j + 1));
                }
            }
        }
        (x0, y0, x1, y1)
    }

    #[test]
    fn every_bitmap_is_16_by_16() {
        for (n, rows) in SETS {
            assert!(rows.iter().all(|r| r.len() == 16), "{n}");
        }
    }

    #[test]
    fn every_bitmap_ink_is_centred_in_the_box() {
        for (n, rows) in SETS {
            let (x0, y0, x1, y1) = ink(rows);
            assert_eq!(x0 + x1, 16, "{n}: ink columns {x0}..{x1} are off the centre");
            assert_eq!(y0 + y1, 16, "{n}: ink rows {y0}..{y1} are off the centre");
        }
    }

    #[test]
    fn bitmaps_that_are_symmetric_by_design_are_mirror_images() {
        for (n, rows) in SETS {
            if !["TRASH", "DRIVE", "USB", "PHONE", "NET"].contains(&n) {
                continue;
            }
            for (j, r) in rows.iter().enumerate() {
                let sil: Vec<bool> = r.bytes().map(|c| c != b'.').collect();
                let mirror: Vec<bool> = sil.iter().rev().copied().collect();
                assert_eq!(sil, mirror, "{n} row {j}");
            }
        }
    }

    #[test]
    fn the_page_sits_inside_the_grid_with_even_margins() {
        let (x0, _, x1, _) = ink(&PAGE);
        assert_eq!((x0, 16 - x1), (1, 1));
        assert_eq!((x1 - x0) % 2, 0, "an even width centres on the 16 grid");
    }

    #[test]
    fn glyphs_are_centred_by_their_ink_at_every_scale() {
        for name in ["lines", "code", "zip", "term", "font", "disc", "box", "globe", "pdf", "house", "screen", "film", "star", "root", "image", "music", "down"] {
            let rows = glyph(name).unwrap_or_else(|| panic!("{name}"));
            let (ix, iy, iw, ih) = ink_box(rows);
            for u in 1..=6 {
                let (gx, gy) = glyph_origin(rows, u, 16, 19);
                let (cx2, cy2) = (2 * (gx + ix * u) + iw * u, 2 * (gy + iy * u) + ih * u);
                assert!((cx2 - 16 * u).abs() <= 1, "{name} x at {u}x: {cx2}");
                assert!((cy2 - 19 * u).abs() <= 1, "{name} y at {u}x: {cy2}");
            }
        }
    }
}
