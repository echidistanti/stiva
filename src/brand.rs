//! What makes the window Stiva's: a wine accent and the two arrows in the title bar.

use crate::skin::polygon;
use gpui_kit::{Bounds, Pixels, Window, fill, point, px};

/// Progress bar and outlines.
pub const ACCENT: u32 = 0xb0567a;
/// Fill of the main buttons and of the icon tile.
pub const ACCENT_FILL: u32 = 0x97405f;
/// The same fill under the pointer.
pub const ACCENT_FILL_HOVER: u32 = 0xa3486a;
/// The accent as text or outline on a dark background: lighter, so it stays readable.
pub const ACCENT_TEXT: u32 = 0xe7a6c0;
pub const ACCENT_DIM: u32 = 0x3a2230;
/// A selected choice under the pointer: a step lighter than the dim accent.
pub const ACCENT_DIM_HOVER: u32 = 0x4a2b3d;

/// The icon of the program in small, with the measures of assets/icon.svg (on 512).
pub fn mark(b: Bounds<Pixels>, window: &mut Window) {
    window.paint_quad(fill(b, crate::skin::col(ACCENT_FILL)).corner_radii(px(4.0)));
    let (c, k) = (b.center(), b.size.width / 480.0);
    let at = |x: f32, y: f32| c + point(k * (x - 256.0), k * (y - 256.0));
    let white = 0xffffff;
    polygon(window, &[at(112.0, 162.0), at(326.0, 162.0), at(326.0, 214.0), at(112.0, 214.0)], white);
    polygon(window, &[at(298.0, 116.0), at(298.0, 260.0), at(410.0, 188.0)], white);
    polygon(window, &[at(186.0, 298.0), at(400.0, 298.0), at(400.0, 350.0), at(186.0, 350.0)], white);
    polygon(window, &[at(214.0, 252.0), at(214.0, 396.0), at(102.0, 324.0)], white);
}
