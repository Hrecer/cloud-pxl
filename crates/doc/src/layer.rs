use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_LAYER_ID: AtomicU64 = AtomicU64::new(1);

fn next_layer_id() -> u64 {
    NEXT_LAYER_ID.fetch_add(1, Ordering::Relaxed)
}

/// One layer: stable id, name, dimensions, opacity, visibility, blend mode, pixels.
///
/// Pixel packing is 0xAARRGGBB (alpha = bits 31:24, R = bits 23:16,
/// G = bits 15:8, B = bits 7:0). New layers are zero-filled (fully
/// transparent), opacity 255, visible, blend_mode 0; the compositor supports
/// blend modes 0..=5, see cloud-pxl-compose.
#[derive(Clone, Debug, Eq)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub opacity: u8,
    pub visible: bool,
    pub blend_mode: u32,
    /// packed 0xAARRGGBB, row-major, len = width * height
    pub pixels: Vec<u32>,
}

impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.width == other.width
            && self.height == other.height
            && self.opacity == other.opacity
            && self.visible == other.visible
            && self.blend_mode == other.blend_mode
            && self.pixels == other.pixels
    }
}

impl Layer {
    pub fn new(width: u32, height: u32, name: String) -> Self {
        Layer {
            id: next_layer_id(),
            name,
            width,
            height,
            opacity: 255,
            visible: true,
            blend_mode: 0,
            pixels: vec![0u32; width as usize * height as usize],
        }
    }

    pub fn get(&self, x: u32, y: u32) -> Option<u32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(self.pixels[y as usize * self.width as usize + x as usize])
    }

    pub fn set(&mut self, x: u32, y: u32, packed: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let i = y as usize * self.width as usize + x as usize;
        self.pixels[i] = packed;
    }
}

/// Convert one packed 0xAARRGGBB pixel to RGBA byte order (PNG file order).
pub const fn argb_to_rgba_bytes(p: u32) -> [u8; 4] {
    [
        ((p >> 16) & 0xff) as u8,
        ((p >> 8) & 0xff) as u8,
        (p & 0xff) as u8,
        ((p >> 24) & 0xff) as u8,
    ]
}

/// Convert RGBA bytes to packed 0xAARRGGBB.
pub const fn rgba_bytes_to_argb(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}
