// The Orbit look of the file manager: glass cards on one plate, a pill toolbar, tinted line-icon tiles. Everything here is derived from the
// Settings window of the shell (sidebar card, tinted selection pill with an accent bar, card anatomy, tile icons) with the same tokens
// (neri_px::tokens), so the programs read as one system with the desktop. The other looks never call into this file: `on()` is false for
// hybrid, pixel and plain, and the drawing code keeps its old branches.

use crate::act::Ui;
use crate::gfx::{C, R};
use neri_px::motion::{Frame, Group, Reveal};
use neri_px::tokens::{self, Plate, Tokens};
use neri_px::vicon::{self, St};

/// the window margin and the gap between two cards (the spacing scale: 8)
pub const M: i32 = tokens::GAP_ROW;
pub const TOOL_H: i32 = tokens::size::BAR_H;
pub const TAB_H: i32 = 30;
pub const STATUS_H: i32 = 26;
pub const SIDE_W: i32 = tokens::size::SIDEBAR_W;
pub const PICK_H: i32 = 56;
pub const ROW_H: i32 = 30;
pub const SIDE_ROW: i32 = 32;

pub fn on() -> bool {
    neri_px::style::is_orbit()
}

thread_local! {
    /// the tokens of the last theme asked for: deriving them walks lightness steps, a frame asks hundreds of times
    static TOK: std::cell::RefCell<Option<([u32; 6], Tokens)>> = const { std::cell::RefCell::new(None) };
}

/// the tokens of the theme in force (same colours as the shell: the theme is derived from the same ten roles)
pub fn tok(ui: &Ui) -> Tokens {
    tok_of(&ui.t, ui.cv.style.radius as i32)
}

pub fn tok_of(t: &crate::theme::Theme, radius: i32) -> Tokens {
    let key = [t.red.premul(), t.bg.premul(), t.surface.premul(), t.text.premul(), t.panel.premul(), radius as u32 | (t.light as u32) << 8];
    TOK.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((k, v)) = c.as_ref() {
            if *k == key {
                return *v;
            }
        }
        let v = Tokens::of_theme(t, radius);
        *c = Some((key, v));
        v
    })
}

/// a glass card: fill, 1 px border, 1 px highlight along the top; rows inside are clipped by the caller
pub fn card(ui: &mut Ui, r: R, fill: C) {
    let k = tok(ui);
    let rad = k.radii.lg.min(r.h / 2);
    ui.cv.glass(r, rad, fill, k.border.glass, k.border.highlight, 0);
}

pub fn card_fill(ui: &Ui) -> C {
    tok(ui).glass.card
}

/// the plate of the whole window: dense, so the files read on any wallpaper
pub fn plate(ui: &Ui) -> C {
    let c = tok(ui).glass.popup_solid;
    c.alpha((c.a() as f32 / 255.0).max(0.86))
}

/// the capsule of the toolbar (an island of the bar: pill, glass at the bar tier)
pub fn island(ui: &mut Ui, r: R) {
    let k = tok(ui);
    ui.cv.glass(r, tokens::pill(r.h), k.glass.bar, k.border.glass, k.border.highlight, 0);
}

/// a pill (fields, chips): `fill` and `line` from the tokens
pub fn pill(ui: &mut Ui, r: R, fill: C, line: C) {
    ui.cv.pxbox(r, &crate::gfx::BoxStyle { notch: 64, ..crate::gfx::BoxStyle::new(fill, line) });
}

/// the selection pill of the Settings sidebar: accent tint, 3 px accent bar on the left edge, centred on the row
pub fn select(ui: &mut Ui, r: R, bar: bool) {
    let k = tok(ui);
    let rad = k.radii.md.min(r.h / 2);
    ui.cv.rounded(r, rad, k.tile_on_fill);
    if bar {
        let h = (r.h - 12).max(6);
        ui.cv.rounded(R::new(r.x, r.y + (r.h - h) / 2, 3, h), 1, k.roles.accent);
    }
}

/// hover plate under a row
pub fn hover(ui: &mut Ui, r: R) {
    let k = tok(ui);
    ui.cv.rounded(r, k.radii.md.min(r.h / 2), k.glass.card_hover.alpha(0.55));
}

/// the colour family of a kind of file: accent for folders, the other roles for the rest, so a folder of mixed things reads at a glance
pub fn tone(k: &Tokens, name: &str) -> C {
    let r = &k.roles;
    match name {
        "folder" | "home" | "star" | "screen" => r.accent,
        "image" => r.success,
        "video" | "camera" => r.accent2,
        "music" => r.warning,
        "code" | "term" => r.accent2,
        "trash" => r.error,
        "disk" | "usb" | "phone" | "globe" => r.accent,
        _ => r.text_sub,
    }
}

/// a line icon of `size` px in the cell, in its ink (lifted to 3:1 on both grounds)
pub fn glyph(ui: &mut Ui, name: &str, cell: R, size: i32, c: C) {
    let k = tok(ui);
    glyph_on(&mut ui.cv, &k, name, cell, size, c);
}

pub fn glyph_on(cv: &mut crate::gfx::Canvas, k: &Tokens, name: &str, cell: R, size: i32, c: C) {
    let ink = k.roles.icon_ink(c);
    if !cv.icon_st(name, cell, size, ink, St::FULL) {
        let x = cell.x + vicon::centre(cell.w, size);
        let y = cell.y + vicon::centre(cell.h, size);
        cv.icon_px(name, x, y, size, ink);
    }
}

/// the tile of a file icon: a tinted rounded square with the line glyph centred in it (the Settings sidebar tile: 24 px tile, 14 px glyph).
/// `box_px` is the size the caller reserved (16 x the zoom); a small box gets its tile 6 px larger so the glyph keeps its air
pub fn file_tile(cv: &mut crate::gfx::Canvas, k: &Tokens, name: &str, at: R, c: C, strong: bool) -> R {
    let (x, y, box_px) = (at.x, at.y, at.w);
    let side = if box_px < 24 { box_px + 6 } else { box_px };
    let r = R::new(x + (box_px - side).div_euclid(2), y + (box_px - side).div_euclid(2), side, side);
    let rad = (side / 3).clamp(k.radii.sm.min(side / 2), k.radii.lg);
    cv.rounded(r, rad, c.alpha(if strong { 0.28 } else { 0.15 }));
    cv.round_outline(r, rad, c.alpha(0.5));
    glyph_on(cv, k, name, r, glyph_size(side), c);
    r
}

/// the glyph is 14 px in a small tile, else 5/8 of its tile, an even number so the gaps around it are equal
pub fn glyph_size(tile: i32) -> i32 {
    if tile <= 24 {
        // the Settings sidebar tile: 24 px tile, 14 px glyph
        14
    } else {
        (tile * 5 / 8 + 1) / 2 * 2
    }
}

/// an icon-only button of the toolbar: round, a hover tint, the accent tile when selected, the press shrinks it through the shared follow
/// motion, the line glyph is centred by the shared helper (so it sits on the same pixel at every scale)
pub fn icon_btn(ui: &mut Ui, r: R, icon: &str, sel: bool, enabled: bool, act: crate::act::Act) -> bool {
    use neri_px::ui::Cur;
    let k = tok(ui);
    ui.note(neri_px::a11y::Role::Button, icon, "", r, false, sel, enabled, 0.0);
    let hov = enabled && ui.hover(r);
    let down = hov && ui.down;
    let (p, run) = neri_px::motion::follow((r.x, r.y + 1_000_000), if down { 1.0 } else { 0.0 });
    ui.anim |= run;
    let pr = r.inset((p * 2.0).round() as i32);
    if sel {
        pill(ui, pr, k.tile_on_fill, k.tile_on_border);
    } else if hov {
        pill(ui, pr, k.glass.card_hover, C(0));
    }
    let ink = if !enabled {
        k.text_muted
    } else if sel {
        k.roles.accent
    } else if hov {
        k.roles.text
    } else {
        k.roles.icon()
    };
    let g = if r.h >= 28 { 16 } else { 12 };
    glyph(ui, menu_icon(icon), pr, g, ink);
    if enabled {
        ui.zone(r, act, Cur::Pointer);
    }
    hov
}

/// the frame of a reveal through the shared motion module (the same kinds the shell uses: dropdown/popup = Pop, window = Window, toast = Side);
/// the second value is true while it still runs. With animations off or reduced motion the duration is 0 and it is over at once
pub fn frame(fm: &crate::fm::Fm, kind: Reveal, group: Group, born: std::time::Instant, opening: bool) -> (Frame, bool) {
    let m = &fm.look.motion;
    let dur = if opening { m.normal(group) } else { m.close(group) };
    let el = born.elapsed().as_secs_f32() * 1000.0;
    (m.reveal(kind, el, dur, opening, 0.0), dur > 0.0 && el < dur)
}

/// the line glyph for a menu item's old icon name (the menus name their icons from the pixel set)
pub fn menu_icon(name: &str) -> &str {
    match name {
        "down" => "clipboard",
        "up" => "arrow-up",
        "min" => "minus",
        "right" => "chevron-right",
        n => n,
    }
}

/// the popup plate of the look for menus: glass at the popup tier with its soft shadow
pub fn popup(ui: &mut Ui, r: R) {
    let k = tok(ui);
    let p = k.plate(Plate::Popup);
    let spread = p.shadow.map_or(0, |s| s.blur.min(8));
    // a menu holds text over any picture: the dense tier of the popup plate, never thinner than the plate floor of the window
    let fill = k.glass.popup_solid;
    let fill = fill.alpha((fill.a() as f32 / 255.0).max(0.97));
    ui.cv.glass(r, p.radius.min(k.radii.md + 4), fill, p.border, k.border.highlight, spread);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spacing_is_on_the_scale() {
        for v in [M, TOOL_H, TAB_H, STATUS_H, SIDE_W, PICK_H, ROW_H, SIDE_ROW] {
            assert_eq!(v % 2, 0, "{v}: even, so a centred thing has equal gaps");
        }
        assert!(tokens::SPACE.contains(&M));
    }

    #[test]
    fn a_glyph_is_centred_in_its_tile_with_equal_gaps() {
        for tile in [22, 24, 32, 48, 64, 96, 128] {
            let g = glyph_size(tile);
            let o = vicon::centre(tile, g);
            assert_eq!(o, tile - g - o, "tile {tile} glyph {g}");
        }
        assert_eq!(glyph_size(22), 14);
        assert_eq!(glyph_size(24), 14);
    }
}
