//! What makes the window Stiva's: the two arrows in the title bar.

use crate::look::Accent;
pub use crate::skin::{ACCENT, ACCENT_DIM, ACCENT_DIM_HOVER, ACCENT_FILL, ACCENT_TEXT};
use crate::skin::{Ink, ON_ACCENT, polygon};
use gpui_kit::{Bounds, Pixels, Window, fill, point, px};

/// The tile of the icon, whatever accent the user has chosen.
const TILE: Ink = Ink::Hex(Accent::Magenta.shades().fill);

/// The icon of the program in small, with the measures of assets/icon.svg (on 512).
pub fn mark(b: Bounds<Pixels>, window: &mut Window) {
    window.paint_quad(fill(b, crate::skin::col(TILE)).corner_radii(px(4.0)));
    let (c, k) = (b.center(), b.size.width / 480.0);
    let at = |x: f32, y: f32| c + point(k * (x - 256.0), k * (y - 256.0));
    let white = ON_ACCENT;
    polygon(window, &[at(112.0, 162.0), at(326.0, 162.0), at(326.0, 214.0), at(112.0, 214.0)], white);
    polygon(window, &[at(298.0, 116.0), at(298.0, 260.0), at(410.0, 188.0)], white);
    polygon(window, &[at(186.0, 298.0), at(400.0, 298.0), at(400.0, 350.0), at(186.0, 350.0)], white);
    polygon(window, &[at(214.0, 252.0), at(214.0, 396.0), at(102.0, 324.0)], white);
}
