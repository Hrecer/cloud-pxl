use cloud_pxl_edit::{LayerMetaItem, Rect, UndoStack};

use crate::document_core::DocumentCore;
use crate::edit::Stroke;

/// Marquee/wand/lasso selection: full-layer mask + its bounding box.
#[derive(Clone)]
pub struct Selection {
    pub mask: Vec<u8>,
    pub rect: Rect,
}

/// Clipboard payload produced by `copy_masked` (bbox-cropped, transparent
/// outside the mask).
#[derive(Clone)]
pub struct Clipboard {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u32>,
}

/// Active floating selection (from Ctrl+T move or Ctrl+V paste) before commit.
#[derive(Clone)]
pub struct FloatingSelection {
    pub layer_id: u64,
    pub origin_rect: Rect,
    pub origin_mask: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u32>,
    pub dx: i32,
    pub dy: i32,
    pub from_paste: bool,
    pub original_pixels: Vec<u32>,
}

/// App-level editor state: document core + undo history +
/// in-progress stroke + selection/clipboard + persisted preferences.
pub struct EditorApp {
    pub core: DocumentCore,
    pub undo: UndoStack,
    pub stroke: Option<Stroke>,
    pub selection: Option<Selection>,
    pub floating: Option<FloatingSelection>,
    pub clipboard: Option<Clipboard>,
    pub saved_layers: Vec<Vec<u32>>,
    pub saved_structural: Vec<cloud_pxl_doc::Layer>,
    pub recolor: Option<RecolorState>,
    pub meta_checkpoint: Option<(Vec<LayerMetaItem>, usize)>,
}

pub struct RecolorState {
    pub source: u32,
    pub current: u32,
    pub snapshots: Vec<Vec<u32>>,
    pub positions: Vec<Vec<usize>>,
    pub changed: bool,
}

impl RecolorState {
    /// `order[new] = old index`：把每个图层的快照与像素位置重排到新的图层
    /// 顺序，使进行中的重着色在 `sync_layer_view` 之后仍写回原来的图层。
    /// 长度不符或索引越界时安全返回，保持原状。
    pub fn remap_layers(&mut self, order: &[usize]) {
        let n = self.snapshots.len();
        if order.len() != n || self.positions.len() != n || order.iter().any(|&o| o >= n) {
            return;
        }
        let snapshots: Vec<Vec<u32>> = order.iter().map(|&o| self.snapshots[o].clone()).collect();
        let positions: Vec<Vec<usize>> = order.iter().map(|&o| self.positions[o].clone()).collect();
        self.snapshots = snapshots;
        self.positions = positions;
    }
}

impl EditorApp {
    pub fn new() -> Self {
        EditorApp {
            core: DocumentCore::new(),
            undo: UndoStack::new(),
            stroke: None,
            selection: None,
            floating: None,
            clipboard: None,
            saved_layers: Vec::new(),
            saved_structural: Vec::new(),
            recolor: None,
            meta_checkpoint: None,
        }
    }

    pub fn mark_saved(&mut self) {
        self.saved_layers = self
            .core
            .doc
            .layers
            .iter()
            .map(|l| l.pixels.clone())
            .collect();
        self.saved_structural = self.core.doc.layers.clone();
        self.core.doc.dirty = false;
    }

    pub fn is_dirty(&self) -> bool {
        if let Some(f) = &self.floating {
            if f.from_paste || f.dx != 0 || f.dy != 0 {
                return true;
            }
        }
        if self.core.doc.layers.len() != self.saved_structural.len() {
            return true;
        }
        self.core.doc.layers.iter().zip(&self.saved_structural).any(|(cur, saved)| {
            cur.width != saved.width
                || cur.height != saved.height
                || cur.name != saved.name
                || cur.opacity != saved.opacity
                || cur.visible != saved.visible
                || cur.blend_mode != saved.blend_mode
        }) || self.core.doc.layers.iter().zip(&self.saved_layers).any(|(cur, saved)| cur.pixels != *saved)
    }

}

impl Default for EditorApp {
    fn default() -> Self {
        Self::new()
    }
}

/// Pack frontend RGBA into 0xAABBGGRR layout.
pub fn pack_color(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (a as u32) << 24 | (b as u32) << 16 | (g as u32) << 8 | r as u32
}

#[derive(serde::Serialize)]
#[allow(non_snake_case)]
pub struct LayerInfo {
    pub id: u64,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub opacity: u8,
    pub visible: bool,
    pub blendMode: u32,
}

#[derive(serde::Serialize)]
#[allow(non_snake_case)]
pub struct DocumentState {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<LayerInfo>,
    pub activeLayer: usize,
    pub tool: String,
    pub dirty: bool,
    pub zoom: u32,
    pub selection: Option<crate::selection::SelectionInfo>,
    pub canUndo: bool,
    pub canRedo: bool,
    pub recoloring: bool,
    pub floating: bool,
}

pub fn document_state(app: &EditorApp) -> DocumentState {
    let doc = &app.core.doc;
    DocumentState {
        width: doc.width,
        height: doc.height,
        activeLayer: doc.active_layer,
        tool: doc.tool.name().to_string(),
        dirty: doc.dirty,
        zoom: doc.zoom,
        selection: crate::selection::selection_info(app),
        canUndo: app.undo.can_undo(),
        canRedo: app.undo.can_redo(),
        recoloring: app.recolor.is_some(),
        floating: app.floating.is_some(),
        layers: doc
            .layers
            .iter()
            .map(|l| LayerInfo {
                id: l.id,
                name: l.name.clone(),
                width: l.width,
                height: l.height,
                opacity: l.opacity,
                visible: l.visible,
                blendMode: l.blend_mode,
            })
            .collect(),
    }
}
