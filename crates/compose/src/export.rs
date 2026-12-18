/// Export compositor.
///
/// Behaviors:
/// - Canvas size = max width/height over ALL layers (not just visible ones).
/// - Output is RGBA8 bytes (cloud_pxl_core::Image), zero-initialized where nothing
///   was drawn.
/// - Export shares the exact same composite as the display path: all six
///   blend modes and per-layer opacity are included in the saved PNG.
/// - The opacity gate skips pixels whose scaled alpha is zero
///   (`A * opacity < 255`), identical to the display compositor.
use cloud_pxl_core::Image;
use cloud_pxl_doc::Layer;

pub fn build_export_image(layers: &[Layer]) -> Image {
    let mut w = 0u32;
    let mut h = 0u32;
    for l in layers {
        w = w.max(l.width);
        h = h.max(l.height);
    }
    if w == 0 || h == 0 {
        return Image::new(w, h, cloud_pxl_core::Color::TRANSPARENT);
    }
    let mut fb = vec![0u32; w as usize * h as usize]; // 0xAARRGGBB
    crate::composite::composite_straight_rect(layers, &mut fb, w as i32, (0, 0, w as i32, h as i32));
    let mut rgba = Vec::with_capacity(fb.len() * 4);
    for px in fb {
        rgba.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, px as u8, (px >> 24) as u8]);
    }
    Image::from_rgba(w, h, rgba)
}
