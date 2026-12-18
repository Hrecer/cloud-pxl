/// Circle brush stamp.
///
/// - `pixels` packed 0xAARRGGBB; `color` packed 0xAABBGGRR.
/// - Bounds: the circle box is clamped to the image; nothing outside is read.
/// - Draw (erase = false):
///   - alpha 255: pixel = color converted to buffer layout (opaque write).
///   - alpha 0: pixel untouched.
///   - 0 < alpha < 255: straight-alpha over blend preserving transparency when
///     painting over transparent pixels.
/// - Erase (erase = true): pixels inside the circle are set to 0.
pub fn stamp_brush(
    pixels: &mut [u32],
    w: i32,
    h: i32,
    cx: i32,
    cy: i32,
    radius: i32,
    color: u32,
    erase: bool,
) {
    let r = radius;
    let y_min = (cy - r).max(0);
    let y_max = (cy + r).min(h - 1);
    let x_min = (cx - r).max(0);
    let x_max = (cx + r).min(w - 1);
    if y_min > y_max || x_min > x_max {
        return;
    }
    let r2 = (r * r) as u32;
    let a = (color >> 24) as i32;
    let buf_color = color_to_buffer(color);

    for y in y_min..=y_max {
        let dy = y - cy;
        let row = y as usize * w as usize;
        for x in x_min..=x_max {
            let dx = x - cx;
            if (dx * dx + dy * dy) as u32 > r2 {
                continue;
            }
            let idx = row + x as usize;
            if erase {
                pixels[idx] = 0;
                continue;
            }
            if a == 255 {
                pixels[idx] = buf_color;
            } else if a > 0 {
                pixels[idx] = straight_alpha_over(buf_color, pixels[idx]);
            }
        }
    }
}

use crate::color::{color_to_buffer, straight_alpha_over};
