// The Orbit look of the file manager: glass cards on one plate, a pill toolbar, tinted line-icon tiles. The drawing kit is shared with the
// other programs (neri_px::orbit, derived from the Settings window of the shell with the same tokens); this file holds only the sizes of the
// file manager's own layout. The other looks never call into it: `on()` is false for hybrid, pixel and plain.

pub use neri_px::orbit::*;

/// the window margin and the gap between two cards (the spacing scale: 8)
pub const M: i32 = neri_px::tokens::GAP_ROW;
pub const TOOL_H: i32 = neri_px::tokens::size::BAR_H;
pub const TAB_H: i32 = 30;
pub const STATUS_H: i32 = 26;
pub const SIDE_W: i32 = neri_px::tokens::size::SIDEBAR_W;
pub const PICK_H: i32 = 56;
pub const ROW_H: i32 = 30;
pub const SIDE_ROW: i32 = 32;

/// the frame of a reveal for this window's look
pub fn frame(fm: &crate::fm::Fm, kind: neri_px::motion::Reveal, group: neri_px::motion::Group, born: std::time::Instant, opening: bool) -> (neri_px::motion::Frame, bool) {
    neri_px::orbit::frame(&fm.look.motion, kind, group, born, opening)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spacing_is_on_the_scale() {
        for v in [M, TOOL_H, TAB_H, STATUS_H, SIDE_W, PICK_H, ROW_H, SIDE_ROW] {
            assert_eq!(v % 2, 0, "{v}: even, so a centred thing has equal gaps");
        }
        assert!(neri_px::tokens::SPACE.contains(&M));
    }

    #[test]
    fn the_toolbar_buttons_sit_centred_in_the_capsule() {
        // 32 px buttons in a 40 px capsule: 4 px above and below
        assert_eq!((TOOL_H - 32) / 2, 4);
        assert_eq!(TOOL_H - 32 - (TOOL_H - 32) / 2, 4);
    }
}
