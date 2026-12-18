use crate::layer::Layer;
use crate::tool::Tool;

/// Editor document state. Canvas size = document width/height (the exporter
/// takes the max over layers, while a new document sets both to the same value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<Layer>,
    pub active_layer: usize,
    pub tool: Tool,
    /// Zoom level (8 for a new canvas).
    pub zoom: u32,
    pub dirty: bool,
}

pub const MAX_CANVAS_DIM: u32 = 4096;

impl Document {
    /// Creates a document: dims clamped to 1..=4096, exactly one
    /// default layer named `<prefix> <n>`, zoom 8, brush tool, clean dirty.
    pub fn new(width: u32, height: u32, layer_prefix: &str) -> Self {
        let w = width.clamp(1, MAX_CANVAS_DIM);
        let h = height.clamp(1, MAX_CANVAS_DIM);
        Document {
            width: w,
            height: h,
            layers: vec![Layer::new(w, h, format!("{layer_prefix} 1"))],
            active_layer: 0,
            tool: Tool::Brush,
            zoom: 8,
            dirty: false,
        }
    }
}
