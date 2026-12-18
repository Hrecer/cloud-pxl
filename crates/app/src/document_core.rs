/// Document-level operations over `cloud_pxl_doc::Document` (used by the GUI
/// edit layer).
/// - new: `Document::new` (dims clamped 1..=4096, one layer, zoom 8, brush).
/// - load: decode PNG or `.cpxl` multi-layer project, reset zoom to 8.
/// - save: export compressed PNG (composite) or save `.cpxl` project atomically.
use base64::Engine as _;
use cloud_pxl_compose::build_export_image;
use cloud_pxl_core::{atomic_write, decode_png, encode_png_deflate, Image};
use cloud_pxl_doc::{argb_to_rgba_bytes, rgba_bytes_to_argb, Document, Layer, Tool, MAX_CANVAS_DIM};
use serde::{Deserialize, Serialize};
use std::path::Path;

const PROJECT_FORMAT: &str = "cloud-pxl-project";
const PROJECT_VERSION: u32 = 1;
const MAX_FILE_BYTES: usize = 256 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[allow(non_snake_case)]
struct ProjectLayer {
    name: String,
    opacity: u8,
    visible: bool,
    blendMode: u32,
    png: String,
}

#[derive(Serialize, Deserialize)]
#[allow(non_snake_case)]
struct ProjectFile {
    format: String,
    version: u32,
    width: u32,
    height: u32,
    activeLayer: usize,
    layers: Vec<ProjectLayer>,
}

pub struct DocumentCore {
    pub doc: Document,
    /// 最近一次加载失败的原因（GUI 打开失败时提示用）。
    pub last_load_error: Option<String>,
}

impl DocumentCore {
    pub fn new() -> Self {
        DocumentCore {
            last_load_error: None,
            doc: Document {
                width: 0,
                height: 0,
                layers: Vec::new(),
                active_layer: 0,
                tool: Tool::Brush,
                zoom: 8,
                dirty: false,
            },
        }
    }
}

impl Default for DocumentCore {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentCore {
    pub fn new_document(&mut self, w: i32, h: i32) {
        // 新建画布保留当前工具。
        let tool = self.doc.tool;
        self.doc = Document::new(w.max(0) as u32, h.max(0) as u32, "图层");
        self.doc.tool = tool;
    }

    pub fn close_document(&mut self) {
        let tool = self.doc.tool;
        self.doc = Document {
            width: 0,
            height: 0,
            layers: Vec::new(),
            active_layer: 0,
            tool,
            zoom: 8,
            dirty: false,
        };
    }

    pub fn load(&mut self, path: &str) -> bool {
        self.last_load_error = None;
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.last_load_error = Some(format!("无法读取文件: {e}"));
                return false;
            }
        };
        if bytes.len() > MAX_FILE_BYTES {
            self.last_load_error = Some("file too large (limit 256MB)".into());
            return false;
        }
        if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] {
            return self.load_png_bytes(&bytes);
        }
        if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') {
            return self.load_project_bytes(&bytes);
        }
        self.last_load_error = Some("不支持或已损坏的文件格式（仅支持 .cpxl 工程与 .png 图片）".into());
        false
    }

    fn load_png_bytes(&mut self, bytes: &[u8]) -> bool {
        let img = match decode_png(bytes) {
            Ok(i) => i,
            Err(e) => {
                self.last_load_error = Some(format!("not a valid PNG or unsupported format ({})", e.0));
                return false;
            }
        };
        if img.width > MAX_CANVAS_DIM || img.height > MAX_CANVAS_DIM {
            self.last_load_error = Some(format!(
                "image {}x{} exceeds canvas limit {}",
                img.width, img.height, MAX_CANVAS_DIM
            ));
            return false;
        }
        let mut layer = Layer::new(img.width, img.height, "图层 1".to_string());
        for (i, px) in img.pixels.chunks_exact(4).enumerate() {
            layer.pixels[i] = rgba_bytes_to_argb(px[0], px[1], px[2], px[3]);
        }
        self.doc.width = img.width;
        self.doc.height = img.height;
        self.doc.layers = vec![layer];
        self.doc.active_layer = 0;
        self.doc.zoom = 8;
        self.doc.dirty = false;
        true
    }

    fn load_project_bytes(&mut self, bytes: &[u8]) -> bool {
        let proj: ProjectFile = match serde_json::from_slice(bytes) {
            Ok(p) => p,
            Err(e) => {
                self.last_load_error = Some(format!("工程文件解析失败: {e}"));
                return false;
            }
        };
        if proj.format != PROJECT_FORMAT || proj.version != PROJECT_VERSION {
            self.last_load_error = Some("不兼容的 .cpxl 工程版本".into());
            return false;
        }
        if proj.width == 0
            || proj.height == 0
            || proj.width > MAX_CANVAS_DIM
            || proj.height > MAX_CANVAS_DIM
            || proj.layers.is_empty()
        {
            self.last_load_error = Some("工程画布尺寸或图层无效".into());
            return false;
        }
        let mut layers = Vec::with_capacity(proj.layers.len());
        for pl in proj.layers {
            let Ok(png_bytes) = base64::engine::general_purpose::STANDARD.decode(&pl.png) else {
                self.last_load_error = Some("工程图层数据损坏".into());
                return false;
            };
            let Ok(img) = decode_png(&png_bytes) else {
                self.last_load_error = Some("工程图层 PNG 解码失败".into());
                return false;
            };
            if img.width != proj.width || img.height != proj.height {
                self.last_load_error = Some("工程图层尺寸与画布不一致".into());
                return false;
            }
            let mut layer = Layer::new(proj.width, proj.height, pl.name);
            layer.opacity = pl.opacity;
            layer.visible = pl.visible;
            layer.blend_mode = pl.blendMode;
            for (i, px) in img.pixels.chunks_exact(4).enumerate() {
                layer.pixels[i] = rgba_bytes_to_argb(px[0], px[1], px[2], px[3]);
            }
            layers.push(layer);
        }
        self.doc.width = proj.width;
        self.doc.height = proj.height;
        self.doc.active_layer = proj.activeLayer.min(layers.len().saturating_sub(1));
        self.doc.layers = layers;
        self.doc.zoom = 8;
        self.doc.dirty = false;
        true
    }

    pub fn save_png_to(&self, path: &str) -> Result<(), String> {
        let img = build_export_image(&self.doc.layers);
        let png = encode_png_deflate(&img).map_err(|e| e.0)?;
        atomic_write(Path::new(path), &png)
    }

    pub fn save_project_to(&self, path: &str) -> Result<(), String> {
        if self.doc.width == 0 || self.doc.height == 0 || self.doc.layers.is_empty() {
            return Err("当前没有可保存的文档".into());
        }
        let mut proj_layers = Vec::with_capacity(self.doc.layers.len());
        for l in &self.doc.layers {
            let mut rgba = Vec::with_capacity(l.pixels.len() * 4);
            for &px in &l.pixels {
                rgba.extend_from_slice(&argb_to_rgba_bytes(px));
            }
            let png = encode_png_deflate(&Image::from_rgba(l.width, l.height, rgba))
                .map_err(|e| e.0)?;
            proj_layers.push(ProjectLayer {
                name: l.name.clone(),
                opacity: l.opacity,
                visible: l.visible,
                blendMode: l.blend_mode,
                png: base64::engine::general_purpose::STANDARD.encode(png),
            });
        }
        let proj = ProjectFile {
            format: PROJECT_FORMAT.to_string(),
            version: PROJECT_VERSION,
            width: self.doc.width,
            height: self.doc.height,
            activeLayer: self.doc.active_layer,
            layers: proj_layers,
        };
        let json = serde_json::to_vec(&proj).map_err(|e| e.to_string())?;
        atomic_write(Path::new(path), &json)
    }

    pub fn save_result(&mut self, path: &str) -> Result<(), String> {
        let is_proj = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("cpxl"));
        if is_proj {
            self.save_project_to(path)?;
        } else {
            self.save_png_to(path)?;
        }
        self.doc.dirty = false;
        Ok(())
    }

    pub fn save(&mut self, path: &str) -> bool {
        self.save_result(path).is_ok()
    }

    pub fn load_failure_reason(&self) -> Option<String> {
        self.last_load_error.clone()
    }
}
