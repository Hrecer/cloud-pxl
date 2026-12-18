/// Selection primitives: `flood_mask`, `polygon_mask`, `copy_masked`,
/// `move_masked`.
///
/// Mask layout: row-major `Vec<u8>`, one byte per pixel, nonzero = selected.
///
/// - `flood_mask`: 4-connected stack flood from (sx, sy). A pixel matches the
///   seed when ALL FOUR channels (A, R, G, B of the 0xAARRGGBB buffer) differ
///   from the seed by <= tolerance. Pixels are marked as visited when pushed.
/// - `polygon_mask`: even-odd scanline fill; the sample point is the pixel
///   CENTER (x + 0.5, y + 0.5); edges iterate with wraparound (prev = last
///   vertex); crossing test `(y1 > yc) != (y0 > yc)` and `yc` used in the
///   x-intersection. Requires > 2 points; bbox clamped to the image.
/// - `copy_masked`: crops the mask bbox from `pixels` (masked-on pixels only,
///   others transparent), returns (w, h, pixels) — None when mask is empty.
/// - `move_masked`: shifts masked pixels by (dx, dy) IN PLACE: source pixels
///   are cleared to 0 first (all sources collected before any write), then
///   written to dest; out-of-bounds destinations are dropped.
/// - `mask_bbox`: bounding box of nonzero mask bytes.

use crate::undo::Rect;

pub fn mask_bbox(mask: &[u8], w: i32, h: i32) -> Option<Rect> {
    if w <= 0 || h <= 0 || mask.len() != (w * h) as usize {
        return None;
    }
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = -1;
    let mut max_y = -1;
    for y in 0..h {
        let row = (y * w) as usize;
        for x in 0..w {
            if mask[row + x as usize] != 0 {
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }
    if max_x < 0 {
        return None;
    }
    Some(Rect {
        x: min_x as u32,
        y: min_y as u32,
        w: (max_x - min_x + 1) as u32,
        h: (max_y - min_y + 1) as u32,
    })
}

pub fn flood_mask(pixels: &[u32], w: i32, h: i32, sx: i32, sy: i32, tolerance: u32) -> Vec<u8> {
    let mut mask = vec![0u8; ((w.max(0) as i64 * h.max(0) as i64).max(0)) as usize];
    if w <= 0 || h <= 0 {
        return mask;
    }
    if sx < 0 || sy < 0 || sx >= w || sy >= h {
        return mask;
    }
    let seed = pixels[(sy * w + sx) as usize];
    let s_a = (seed >> 24) as i32;
    let s_r = ((seed >> 16) & 0xff) as i32;
    let s_g = ((seed >> 8) & 0xff) as i32;
    let s_b = (seed & 0xff) as i32;
    let tol = tolerance as i64;

    let mut stack: Vec<(i32, i32)> = vec![(sx, sy)];
    mask[(sy * w + sx) as usize] = 1;
    while let Some((x, y)) = stack.pop() {
        let try_push = |x: i32, y: i32, mask: &mut Vec<u8>, stack: &mut Vec<(i32, i32)>| {
            if x < 0 || y < 0 || x >= w || y >= h {
                return;
            }
            let idx = (y * w + x) as usize;
            if mask[idx] != 0 {
                return;
            }
            let c = pixels[idx];
            let d_a = ((c >> 24) as i32 - s_a).abs() as i64;
            let d_r = (((c >> 16) & 0xff) as i32 - s_r).abs() as i64;
            let d_g = (((c >> 8) & 0xff) as i32 - s_g).abs() as i64;
            let d_b = ((c & 0xff) as i32 - s_b).abs() as i64;
            if d_a <= tol && d_r <= tol && d_g <= tol && d_b <= tol {
                mask[idx] = 1;
                stack.push((x, y));
            }
        };
        try_push(x - 1, y, &mut mask, &mut stack);
        try_push(x + 1, y, &mut mask, &mut stack);
        try_push(x, y - 1, &mut mask, &mut stack);
        try_push(x, y + 1, &mut mask, &mut stack);
    }
    mask
}

pub fn polygon_mask(pts: &[(f64, f64)], w: i32, h: i32) -> Vec<u8> {
    let mut mask = vec![0u8; ((w.max(0) as i64 * h.max(0) as i64).max(0)) as usize];
    if w <= 0 || h <= 0 || pts.len() <= 2 {
        return mask;
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(x, y) in pts {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let x0 = (min_x.floor() as i32).max(0);
    let x1 = (max_x.ceil() as i32).min(w - 1);
    let y0 = (min_y.floor() as i32).max(0);
    let y1 = (max_y.ceil() as i32).min(h - 1);
    if x0 > x1 || y0 > y1 {
        return mask;
    }
    let n = pts.len();
    for y in y0..=y1 {
        let yc = y as f64 + 0.5;
        for x in x0..=x1 {
            let xc = x as f64 + 0.5;
            let mut inside = false;
            let mut j = n - 1;
            for i in 0..n {
                let (xi, yi) = pts[i];
                let (xj, yj) = pts[j];
                if (yi > yc) != (yj > yc) {
                    let x_int = (yc - yi) * (xj - xi) / (yj - yi) + xi;
                    if xc < x_int {
                        inside = !inside;
                    }
                }
                j = i;
            }
            if inside {
                mask[(y * w + x) as usize] = 1;
            }
        }
    }
    mask
}

pub fn copy_masked(pixels: &[u32], w: i32, h: i32, mask: &[u8]) -> Option<(u32, u32, Vec<u32>)> {
    let rect = mask_bbox(mask, w, h)?;
    let mut out = vec![0u32; (rect.w * rect.h) as usize];
    for row in 0..rect.h {
        for col in 0..rect.w {
            let mx = rect.x + col;
            let my = rect.y + row;
            let m_idx = (my * w as u32 + mx) as usize;
            if mask[m_idx] != 0 {
                out[(row * rect.w + col) as usize] = pixels[m_idx];
            }
        }
    }
    Some((rect.w, rect.h, out))
}

pub fn move_masked(pixels: &mut [u32], w: i32, h: i32, mask: &[u8], dx: i32, dy: i32) {
    if w <= 0 || h <= 0 || mask.len() != (w * h) as usize {
        return;
    }
    let mut moved: Vec<(i32, i32, u32)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if mask[idx] != 0 {
                moved.push((x + dx, y + dy, pixels[idx]));
                pixels[idx] = 0;
            }
        }
    }
    for (x, y, v) in moved {
        if x >= 0 && x < w && y >= 0 && y < h {
            pixels[(y * w + x) as usize] = v;
        }
    }
}

/// Shifts a full-layer mask by (dx, dy): out-of-bounds pixels are dropped.
pub fn shift_mask(mask: &[u8], w: i32, h: i32, dx: i32, dy: i32) -> Vec<u8> {
    let mut out = vec![0u8; mask.len()];
    if w <= 0 || h <= 0 || mask.len() != (w * h) as usize {
        return out;
    }
    for y in 0..h {
        let ny = y + dy;
        if ny < 0 || ny >= h {
            continue;
        }
        for x in 0..w {
            let nx = x + dx;
            if nx < 0 || nx >= w {
                continue;
            }
            if mask[(y * w + x) as usize] != 0 {
                out[(ny * w + nx) as usize] = 1;
            }
        }
    }
    out
}
