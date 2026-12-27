//! The program's icon for its windows. The one Explorer and shortcuts show comes from the
//! executable's resources instead (build.rs).

pub const PNG: &[u8] = include_bytes!("../assets/icon-128.png");

/// The picture as GPUI takes it, for the windows of an X11 desktop.
pub fn rgba() -> Option<image::RgbaImage> {
    Some(image::load_from_memory_with_format(PNG, image::ImageFormat::Png).ok()?.to_rgba8())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_embedded_icon_decodes_to_a_square_with_a_transparent_corner() {
        let img = super::rgba().expect("icon decodes");
        assert_eq!(img.dimensions(), (128, 128));
        let px = img.into_raw();
        assert_eq!(px.len(), 128 * 128 * 4);
        assert_eq!(px[3], 0, "the corner of the rounded tile is transparent");
        let mid = (64 * 128 + 64) * 4;
        assert_eq!(px[mid + 3], 255, "the middle is opaque");
    }
}
