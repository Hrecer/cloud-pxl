use cloud_pxl_compose::{build_export_image, composite_straight_band, composite_straight_rect, BlendMode};
use cloud_pxl_doc::Layer;

const RED: u32 = 0xFFFF0000; // buffer 0xAARRGGBB
const GREEN: u32 = 0xFF00FF00;

fn layer(w: u32, h: u32, fill: u32) -> Layer {
    let mut l = Layer::new(w, h, "L".into());
    for p in l.pixels.iter_mut() {
        *p = fill;
    }
    l
}

#[test]
fn opaque_source_replaces_destination() {
    let mut fb = vec![0u32; 4];
    let layers = vec![layer(2, 2, RED)];
    composite_straight_band(&layers, &mut fb, 2, 0, 2, 0, 2);
    assert!(fb.iter().all(|&p| p == RED));
}

#[test]
fn transparent_layer_leaves_framebuffer() {
    let mut fb = vec![0xFF00FF00u32; 4];
    let layers = vec![Layer::new(2, 2, "L".into())]; // all zero alpha
    composite_straight_band(&layers, &mut fb, 2, 0, 2, 0, 2);
    assert!(fb.iter().all(|&p| p == 0xFF00FF00));
}

#[test]
fn normal_over_matches_straight_alpha_formula() {
    // src A=128 red over dst A=255 green (straight alpha):
    // denom = 128 + 255*127/255 = 255
    // numR = 0*127 + 255*128 = 32640 -> 128
    // numG = 255*127 + 0*128 = 32385 -> 127
    let mut fb = vec![0xFF00FF00u32; 1];
    let mut src = Layer::new(1, 1, "s".into());
    src.pixels[0] = 0x80FF0000;
    composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0xFF807F00);
}

#[test]
fn opacity_gate_skips_low_alpha_pixels() {
    // A=1, opacity=100 -> A*opacity = 100 <= 254 -> pixel skipped entirely
    let mut fb = vec![0xFF00FF00u32; 1];
    let mut src = Layer::new(1, 1, "s".into());
    src.pixels[0] = 0x010000FF; // A=1
    src.opacity = 100;
    composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0xFF00FF00);
}

#[test]
fn opacity_scales_alpha_when_above_gate() {
    // A=255, opacity=128 -> A'=128; over transparent dst:
    // denom = 128 + 0 = 128; numR = 0 + 255*128 = 32640 -> 255 (straight alpha)
    let mut fb = vec![0u32; 1];
    let mut src = Layer::new(1, 1, "s".into());
    src.pixels[0] = 0xFFFF0000;
    src.opacity = 128;
    composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0x80FF0000);
}

#[test]
fn multiply_mode_matches_formula() {
    // src A=255 red (255,0,0) multiply over dst A=255 green (0,255,0):
    // blendR = (255*0)/255 = 0; blendG = (0*255)/255 = 0
    // num = sC*(255-255)*255/255 + dC*255*(255-255)/255 + cC*255*255/255 = cC*255
    // denom = 255 + 255*0/255 = 255
    // out = cC (all channels 0) -> black
    let mut fb = vec![0xFF00FF00u32; 1];
    let mut src = Layer::new(1, 1, "s".into());
    src.pixels[0] = 0xFFFF0000;
    src.blend_mode = BlendMode::Multiply as u32;
    composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0xFF000000);
}

#[test]
fn screen_mode_matches_formula() {
    // red over green, screen: blendR = 255-(0*255)/255 = 255; blendG = 255-(255*0)/255 = 255
    // -> numG = 255*255, denom 255 -> 255; out = yellow
    let mut fb = vec![0xFF00FF00u32; 1];
    let mut src = Layer::new(1, 1, "s".into());
    src.pixels[0] = 0xFFFF0000;
    src.blend_mode = BlendMode::Screen as u32;
    composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0xFFFFFF00);
}

#[test]
fn add_mode_clamps() {
    // red(255,0,0) + green(0,255,0): cR = min(255,255)=255, cG = min(255,255)=255 -> yellow
    let mut fb = vec![0xFF00FF00u32; 1];
    let mut src = Layer::new(1, 1, "s".into());
    src.pixels[0] = 0xFFFF0000;
    src.blend_mode = BlendMode::Add as u32;
    composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0xFFFFFF00);
}

#[test]
fn darken_lighten_modes() {
    // darken: min per channel of (255,0,0) and (0,255,0) = (0,0,0) -> black
    let mut fb = vec![0xFF00FF00u32; 1];
    let mut src = Layer::new(1, 1, "s".into());
    src.pixels[0] = 0xFFFF0000;
    src.blend_mode = BlendMode::Darken as u32;
    composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0xFF000000);
    // lighten: max = (255,255,0) -> yellow
    let mut fb2 = vec![0xFF00FF00u32; 1];
    let mut src2 = Layer::new(1, 1, "s".into());
    src2.pixels[0] = 0xFFFF0000;
    src2.blend_mode = BlendMode::Lighten as u32;
    composite_straight_band(&[src2], &mut fb2, 1, 0, 1, 0, 1);
    assert_eq!(fb2[0], 0xFFFFFF00);
}

#[test]
fn rect_clamps_to_framebuffer() {
    let mut fb = vec![0u32; 9]; // 3x3
    let layers = vec![layer(3, 3, RED)];
    // rect partially outside
    composite_straight_rect(&layers, &mut fb, 3, (2, 2, 10, 10));
    assert_eq!(fb[8], RED);
    assert_eq!(fb[4], 0);
    // fully outside: no panic, no change
    composite_straight_rect(&layers, &mut fb, 3, (10, 10, 5, 5));
    assert_eq!(fb[4], 0);
}

#[test]
fn band_clamps_to_layer_bounds() {
    // layer smaller than framebuffer: only its own extent is drawn
    let mut fb = vec![0u32; 9]; // 3x3
    let mut small = layer(2, 1, GREEN);
    small.pixels = vec![GREEN, GREEN];
    composite_straight_band(&[small], &mut fb, 3, 0, 3, 0, 3);
    assert_eq!(fb[0], GREEN);
    assert_eq!(fb[1], GREEN);
    assert_eq!(fb[2], 0);
    assert_eq!(fb[4], 0);
}

#[test]
fn export_canvas_from_max_layer_dims() {
    // two layers: 2x1 red visible, 4x2 green hidden -> canvas 4x2
    let mut l1 = layer(2, 1, RED);
    l1.pixels = vec![RED, 0x80FF0000]; // second px semi-transparent
    let mut l2 = layer(4, 2, GREEN);
    l2.visible = false;
    let img = build_export_image(&[l1, l2]);
    assert_eq!((img.width, img.height), (4, 2));
    assert_eq!(&img.pixels[0..4], &[255, 0, 0, 255]);
    // semi px: A=128 -> a_out=128; over transparent: denom=128+0=128;
    // r = (0 + 255*128)/128 = 255; a=128
    assert_eq!(&img.pixels[4..8], &[255, 0, 0, 128]);
    // hidden layer contributes nothing else
    assert!(img.pixels[8..].iter().all(|&b| b == 0));
}

#[test]
fn export_matches_display_composite_for_all_modes() {
    // Six layers, all blend modes, three opacity values and distinct colors:
    // the saved PNG must be byte-for-byte what the display framebuffer holds.
    const W: u32 = 3;
    const H: u32 = 2;
    let colors = [
        0xFF102030u32, // normal, opaque base
        0xC040A0C0u32, // multiply, opacity 200
        0x80FF8040u32, // screen, opacity 128
        0xFF00FF00u32, // add, opaque
        0x60FF00FFu32, // darken, opacity 200
        0xE0A0A0A0u32, // lighten, opacity 128
    ];
    let opacities = [255u8, 200, 128, 255, 200, 128];
    let mut layers = Vec::new();
    for i in 0..6 {
        let mut l = Layer::new(W, H, format!("L{i}"));
        for p in l.pixels.iter_mut() {
            *p = colors[i];
        }
        l.opacity = opacities[i];
        l.blend_mode = i as u32;
        layers.push(l);
    }
    let mut fb = vec![0u32; (W * H) as usize];
    composite_straight_rect(&layers, &mut fb, W as i32, (0, 0, W as i32, H as i32));
    let img = build_export_image(&layers);
    assert_eq!((img.width, img.height), (W, H));
    for (i, &px) in fb.iter().enumerate() {
        let expected = [(px >> 16) as u8, (px >> 8) as u8, px as u8, (px >> 24) as u8];
        assert_eq!(&img.pixels[i * 4..i * 4 + 4], &expected, "pixel {i} mismatch");
    }
}

#[test]
fn export_uses_blend_modes() {
    // Opaque green base + opaque red multiply => black in the exported PNG.
    // A normal-only export would stay red; this pins the shared composite.
    let green = layer(1, 1, GREEN);
    let mut red = layer(1, 1, RED);
    red.blend_mode = BlendMode::Multiply as u32;
    let img = build_export_image(&[green, red]);
    assert_eq!(img.pixels, [0, 0, 0, 255]);
}

#[test]
fn export_skips_low_alpha() {
    let mut l = Layer::new(1, 1, "L".into());
    l.pixels[0] = 0x020000FF; // A=2, opacity 100 -> A*opacity = 200 <= 254 -> skip
    l.opacity = 100;
    let img = build_export_image(&[l.clone()]);
    assert_eq!(img.pixels, [0, 0, 0, 0]);
    // same gate in the band compositor
    let mut fb = vec![0u32; 1];
    composite_straight_band(&[l], &mut fb, 1, 0, 1, 0, 1);
    assert_eq!(fb[0], 0);
}

#[test]
fn blend_mode_semi_transparent_no_overflow() {
    // 半透明红叠在不透明绿上：覆盖混合模式 1–5 的通道分子计算，校验输出 alpha 无溢出。
    for mode in [BlendMode::Multiply, BlendMode::Screen, BlendMode::Add, BlendMode::Darken, BlendMode::Lighten] {
        let mut fb = vec![0xFF00FF00u32; 1];
        let mut src = Layer::new(1, 1, "s".into());
        src.pixels[0] = 0x80FF0000;
        src.blend_mode = mode as u32;
        composite_straight_band(&[src], &mut fb, 1, 0, 1, 0, 1);
        assert_eq!(fb[0] >> 24, 255, "mode {mode:?} alpha out");
    }
}

#[test]
fn composite_pixel_matches_full_framebuffer() {
    use cloud_pxl_compose::composite_pixel;
    const W: i32 = 4;
    const H: i32 = 4;
    let mut layers = Vec::new();
    // 三层：不透明底、半透明 multiply、带不透明度的 screen
    for (mode, opacity, fill) in [
        (0u32, 255u8, 0xFF102030u32),
        (1, 200, 0x8040A0C0),
        (2, 128, 0xC0FF8040),
    ] {
        let mut l = layer(W as u32, H as u32, fill);
        l.blend_mode = mode;
        l.opacity = opacity;
        layers.push(l);
    }
    let mut fb = vec![0u32; (W * H) as usize];
    composite_straight_rect(&layers, &mut fb, W, (0, 0, W, H));
    for y in 0..H {
        for x in 0..W {
            assert_eq!(
                composite_pixel(&layers, x, y),
                fb[(y * W + x) as usize],
                "mismatch at ({x},{y})"
            );
        }
    }
}
