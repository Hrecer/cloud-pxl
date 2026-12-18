/// Straight-alpha compositing.
///
/// Behaviors:
/// - Layer opacity (u8) scales the source alpha: `A' = A * opacity / 255`.
///   Pixels with `A * opacity < 255` are skipped entirely (not blended).
/// - Layer `blend_mode` enum: 0 normal, 1 multiply, 2 screen,
///   3 add (clamped), 4 darken (min), 5 lighten (max).
/// - The core math is straight-alpha over, split into numerator/denominator:
///   `denom = A' + dstA * (255 - A') / 255` (the `*0x8081 >> 23` idiom is an
///   integer division by 255), `outC = numC / denom` with truncating
///   integer division. Normal mode: `numC = dstC * dstA * (255-A')/255 + srcC * A'`.
///   Blend modes 1-5:
///   `numC = srcC*(255-dstA)*A'/255 + dstC*dstA*(255-A')/255 + blend(dstC,srcC)*dstA*A'/255`.
/// - The rect form clamps the rect to the framebuffer and splits rows into
///   bands; computation is single-threaded. Display and export both use this
///   composite, so blend modes and opacity are identical on screen and in
///   the saved PNG (see export.rs).
use cloud_pxl_doc::Layer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum BlendMode {
    Normal = 0,
    Multiply = 1,
    Screen = 2,
    Add = 3,
    Darken = 4,
    Lighten = 5,
}

impl BlendMode {
    pub fn from_index(v: u32) -> BlendMode {
        match v {
            1 => BlendMode::Multiply,
            2 => BlendMode::Screen,
            3 => BlendMode::Add,
            4 => BlendMode::Darken,
            5 => BlendMode::Lighten,
            _ => BlendMode::Normal,
        }
    }
}

/// Blend one source pixel over a destination. Returns None when the source
/// alpha is 0 or the layer-opacity gate drops the pixel (`a * opacity < 255`).
/// Shared by the band compositor and `composite_pixel` so the two paths stay
/// byte-identical.
fn blend_pixel(src: u32, dst: u32, opacity: u32, mode: BlendMode) -> Option<u32> {
    let mut a = src >> 24;
    if a == 0 {
        return None;
    }
    if opacity != 255 {
        if a * opacity < 255 {
            return None;
        }
        a = a * opacity / 255;
    }
    let da = dst >> 24;
    // inv 保留未整除的原值，按 floor(dstC * inv / 255) 计算，避免提前整除带来的舍入偏差。
    let inv = (255 - a) * da;
    let den = (inv * 0x8081) >> 23;
    let d_r = ((dst >> 16) & 0xff) as u32;
    let d_g = ((dst >> 8) & 0xff) as u32;
    let d_b = (dst & 0xff) as u32;
    let s_r = ((src >> 16) & 0xff) as u32;
    let s_g = ((src >> 8) & 0xff) as u32;
    let s_b = (src & 0xff) as u32;
    // 乘积范围超出 32 位，使用 64 位整数精确除以 255。
    let div255 = |v: u32| ((v as u64 * 0x1010102) >> 32) as u32;
    let (num_r, num_g, num_b) = match mode {
        BlendMode::Normal => (
            div255(d_r * inv) + s_r * a,
            div255(d_g * inv) + s_g * a,
            div255(d_b * inv) + s_b * a,
        ),
        _ => {
            let t1 = ((255 - da) * a) / 255;
            let t3 = (da * a) / 255;
            let (c_r, c_g, c_b) = match mode {
                BlendMode::Multiply => ((s_r * d_r) / 255, (s_g * d_g) / 255, (s_b * d_b) / 255),
                BlendMode::Screen => (
                    255 - ((255 - s_r) * (255 - d_r)) / 255,
                    255 - ((255 - s_g) * (255 - d_g)) / 255,
                    255 - ((255 - s_b) * (255 - d_b)) / 255,
                ),
                BlendMode::Add => ((s_r + d_r).min(255), (s_g + d_g).min(255), (s_b + d_b).min(255)),
                BlendMode::Darken => (s_r.min(d_r), s_g.min(d_g), s_b.min(d_b)),
                BlendMode::Lighten => (s_r.max(d_r), s_g.max(d_g), s_b.max(d_b)),
                BlendMode::Normal => unreachable!(),
            };
            (
                s_r * t1 + div255(d_r * inv) + c_r * t3,
                s_g * t1 + div255(d_g * inv) + c_g * t3,
                s_b * t1 + div255(d_b * inv) + c_b * t3,
            )
        }
    };
    let a_out = a + den;
    Some(
        (a_out << 24)
            | ((num_b / a_out) & 0xff)
            | ((num_g / a_out) & 0xff) << 8
            | ((num_r / a_out) & 0xff) << 16,
    )
}

/// Composite a single pixel: the exact same blend chain as the full band
/// compositor, but only for one coordinate. Used by pick_color to avoid
/// allocating and compositing an entire framebuffer just to read one pixel.
pub fn composite_pixel(layers: &[Layer], x: i32, y: i32) -> u32 {
    let mut px = 0u32;
    for layer in layers {
        if !layer.visible || layer.opacity == 0 {
            continue;
        }
        let lw = layer.width as i32;
        let lh = layer.height as i32;
        if lw <= 0 || lh <= 0 || layer.pixels.len() != (lw as usize) * (lh as usize) {
            continue;
        }
        if x < 0 || y < 0 || x >= lw || y >= lh {
            continue;
        }
        let src = layer.pixels[(y * lw + x) as usize];
        if let Some(blended) = blend_pixel(src, px, layer.opacity as u32, BlendMode::from_index(layer.blend_mode)) {
            px = blended;
        }
    }
    px
}

/// Column-band composite: columns x0..x1, rows y0..y1 (row end clamped to
/// each layer's height, column end to min(x1, layer width)).
pub fn composite_straight_band(
    layers: &[Layer],
    fb: &mut [u32],
    fb_w: i32,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
) {
    for layer in layers {
        if !layer.visible || layer.opacity == 0 {
            continue;
        }
        let lw = layer.width as i32;
        let lh = layer.height as i32;
        if lw <= 0 || lh <= 0 || layer.pixels.len() != (lw as usize) * (lh as usize) {
            continue;
        }
        let col_end = x1.min(lw);
        let row_end = y1.min(lh);
        if y0 >= row_end {
            continue;
        }
        let opacity = layer.opacity as u32;
        let mode = BlendMode::from_index(layer.blend_mode);
        for y in y0..row_end {
            let mut fb_idx = (y * fb_w + x0) as usize;
            if fb_idx >= fb.len() {
                continue;
            }
            let mut src_idx = (y * lw + x0) as usize;
            for _x in x0..col_end {
                if src_idx >= layer.pixels.len() || fb_idx >= fb.len() {
                    break;
                }
                let src = layer.pixels[src_idx];
                fb_idx += 1;
                src_idx += 1;
                let dst = fb[fb_idx - 1];
                if let Some(px) = blend_pixel(src, dst, opacity, mode) {
                    fb[fb_idx - 1] = px;
                }
            }
        }
    }
}

/// Full-rect composite (single-threaded).
pub fn composite_straight_rect(
    layers: &[Layer],
    fb: &mut [u32],
    fb_w: i32,
    rect: (i32, i32, i32, i32), // x, y, w, h
) {
    let (rx, ry, rw, rh) = rect;
    if rw <= 0 || rh <= 0 || fb_w <= 0 {
        return;
    }
    let band_rows = fb.len() as i32 / fb_w;
    let x0 = rx.max(0);
    let x1 = (rx + rw).min(fb_w);
    let y0 = ry.max(0);
    let y1 = (ry + rh).min(band_rows);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    composite_straight_band(layers, fb, fb_w, x0, x1, y0, y1);
}
