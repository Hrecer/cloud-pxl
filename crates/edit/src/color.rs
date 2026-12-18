/// Packed color conversions between 0xAABBGGRR (R low byte, G, B, A high byte)
/// and the layer pixel buffer layout (0xAARRGGBB).
pub const fn color_to_buffer(c: u32) -> u32 {
    // swap low byte (R) with bits 23:16 (B); keep G and A.
    (c & 0xff00ff00) | ((c >> 16) & 0xff) | ((c & 0xff) << 16)
}

pub const fn buffer_to_color(p: u32) -> u32 {
    color_to_buffer(p) // the swap is its own inverse
}

/// Straight-alpha Porter-Duff "over" blend for two 0xAARRGGBB buffer pixels.
pub fn straight_alpha_over(src: u32, dst: u32) -> u32 {
    let sa = (src >> 24) & 0xff;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let da = (dst >> 24) & 0xff;
    if da == 0 {
        return src;
    }
    let inv = (255 - sa) * da;
    let den = (inv * 0x8081) >> 23;
    let a_out = sa + den;
    if a_out == 0 {
        return 0;
    }
    let div255 = |v: u32| ((v as u64 * 0x1010102) >> 32) as u32;
    let blend_ch = |sc: u32, dc: u32| ((div255(dc * inv) + sc * sa) / a_out).min(255);
    let r = blend_ch((src >> 16) & 0xff, (dst >> 16) & 0xff);
    let g = blend_ch((src >> 8) & 0xff, (dst >> 8) & 0xff);
    let b = blend_ch(src & 0xff, dst & 0xff);
    (a_out << 24) | (r << 16) | (g << 8) | b
}
