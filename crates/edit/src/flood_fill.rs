use crate::color::color_to_buffer;

/// Scanline flood fill.
///
/// - `pixels` is the layer buffer, packed 0xAARRGGBB, indexed [y * w + x].
/// - `color` is packed 0xAABBGGRR; it is converted to the buffer
///   layout before comparing/writing.
/// - Bounds: returns when y >= h, x >= w, or x/y negative.
/// - Early return when the seed pixel already equals the fill color.
/// - 4-connected; scanline spans with per-side "already seeded this vertical
///   run" flags (the flag stays true while the neighbor row keeps matching,
///   resetting on mismatch).
pub fn flood_fill(pixels: &mut [u32], w: i32, h: i32, sx: i32, sy: i32, color: u32) {
    flood_fill_masked(pixels, w, h, sx, sy, color, None);
}

/// Scanline flood fill optionally constrained to a selection mask (`mask[idx] != 0`).
pub fn flood_fill_masked(
    pixels: &mut [u32],
    w: i32,
    h: i32,
    sx: i32,
    sy: i32,
    color: u32,
    mask: Option<&[u8]>,
) {
    if sy >= h || sx >= w || (sx | sy) < 0 {
        return;
    }
    let valid_mask = mask.filter(|m| m.len() == (w as usize) * (h as usize));
    let can_fill = |idx: usize| -> bool { valid_mask.map_or(true, |m| m[idx] != 0) };
    if !can_fill((sy * w + sx) as usize) {
        return;
    }
    let target = pixels[(sy * w + sx) as usize];
    let fill = color_to_buffer(color);
    if target == fill {
        return;
    }

    // Seeds are pushed as (x, y) pairs.
    let mut stack: Vec<(i32, i32)> = Vec::with_capacity(w as usize);
    stack.push((sx, sy));

    while let Some((x0, y)) = stack.pop() {
        // Scan left to the start of the contiguous target span.
        let mut x = x0;
        while x > 0 {
            let left_idx = (y * w + x - 1) as usize;
            if pixels[left_idx] != target || !can_fill(left_idx) {
                break;
            }
            x -= 1;
        }

        if x >= w {
            continue;
        }
        let row = y as usize * w as usize;
        let mut up_added = false;
        let mut down_added = false;
        let mut xi = x;
        while xi < w {
            let cur_idx = row + xi as usize;
            if pixels[cur_idx] != target || !can_fill(cur_idx) {
                break;
            }
            pixels[cur_idx] = fill;

            if y > 0 {
                let up_idx = ((y - 1) as usize) * w as usize + xi as usize;
                let match_up = pixels[up_idx] == target && can_fill(up_idx);
                if !match_up || up_added {
                    up_added = up_added && match_up;
                } else {
                    stack.push((xi, y - 1));
                    up_added = true;
                }
            }
            if y + 1 < h {
                let down_idx = ((y + 1) as usize) * w as usize + xi as usize;
                let match_down = pixels[down_idx] == target && can_fill(down_idx);
                if !match_down || down_added {
                    down_added = down_added && match_down;
                } else {
                    stack.push((xi, y + 1));
                    down_added = true;
                }
            }
            xi += 1;
        }
    }
}
