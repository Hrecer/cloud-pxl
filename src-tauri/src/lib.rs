use base64::Engine as _;
use cloud_pxl_app::{edit, layers, persist, selection, state};
use cloud_pxl_compose::{composite_pixel, composite_straight_rect};
use cloud_pxl_core::{encode_png_deflate, Image};
use state::{document_state, DocumentState, EditorApp};
use std::sync::Mutex;
use tauri::State;

fn with_app<R>(state: &State<'_, Mutex<EditorApp>>, f: impl FnOnce(&mut EditorApp) -> R) -> R {
    let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

#[tauri::command]
fn document_new(state: State<'_, Mutex<EditorApp>>, w: u32, h: u32) -> DocumentState {
    with_app(&state, |app| {
        app.core.new_document(w as i32, h as i32);
        app.undo.clear();
        app.stroke = None;
        app.selection = None;
        app.floating = None;
        app.clipboard = None;
        app.recolor = None;
        app.meta_checkpoint = None;
        app.mark_saved();
        document_state(app)
    })
}

#[tauri::command]
fn document_close(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        app.core.close_document();
        app.undo.clear();
        app.stroke = None;
        app.selection = None;
        app.floating = None;
        app.clipboard = None;
        app.recolor = None;
        app.meta_checkpoint = None;
        app.saved_layers.clear();
        app.saved_structural.clear();
        document_state(app)
    })
}

#[tauri::command]
fn document_open(state: State<'_, Mutex<EditorApp>>, path: String) -> Result<DocumentState, String> {
    with_app(&state, |app| {
        if app.core.load(&path) {
            app.undo.clear();
            app.stroke = None;
            app.selection = None;
            app.floating = None;
            app.clipboard = None;
            app.recolor = None;
            app.meta_checkpoint = None;
            app.mark_saved();
            Ok(document_state(app))
        } else {
            let reason = app
                .core
                .load_failure_reason()
                .unwrap_or_else(|| "unknown error".to_string());
            Err(format!("无法加载 {path}: {reason}"))
        }
    })
}

#[tauri::command]
fn document_save(state: State<'_, Mutex<EditorApp>>, path: String) -> Result<DocumentState, String> {
    with_app(&state, |app| {
        // 保存为显式提交点：先提交浮动选区与重着色预览。
        selection::float_commit(app);
        edit::commit_recolor(app);
        app.core.save_result(&path)?;
        app.mark_saved();
        Ok(document_state(app))
    })
}

#[tauri::command]
fn document_export_png(state: State<'_, Mutex<EditorApp>>, path: String) -> Result<DocumentState, String> {
    with_app(&state, |app| {
        selection::float_commit(app);
        edit::commit_recolor(app);
        app.core.save_png_to(&path)?;
        Ok(document_state(app))
    })
}

#[tauri::command]
fn document_state_cmd(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| document_state(app))
}

#[tauri::command]
fn history_undo(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        app.meta_checkpoint = None;
        if app.floating.is_some() {
            selection::float_cancel(app);
            return document_state(app);
        }
        if app.recolor.is_some() {
            edit::cancel_recolor(app);
        }
        let mut w = app.core.doc.width;
        let mut h = app.core.doc.height;
        let mut active = app.core.doc.active_layer;
        if app
            .undo
            .undo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active)
        {
            app.core.doc.width = w;
            app.core.doc.height = h;
            app.core.doc.active_layer = active;
            app.selection = None;
            app.core.doc.dirty = app.is_dirty();
        }
        document_state(app)
    })
}

#[tauri::command]
fn history_redo(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        app.meta_checkpoint = None;
        if app.floating.is_some() {
            selection::float_commit(app);
        }
        if app.recolor.is_some() {
            edit::cancel_recolor(app);
        }
        let mut w = app.core.doc.width;
        let mut h = app.core.doc.height;
        let mut active = app.core.doc.active_layer;
        if app
            .undo
            .redo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active)
        {
            app.core.doc.width = w;
            app.core.doc.height = h;
            app.core.doc.active_layer = active;
            app.selection = None;
            app.core.doc.dirty = app.is_dirty();
        }
        document_state(app)
    })
}

#[derive(serde::Serialize)]
pub struct PickedColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(serde::Deserialize)]
pub struct ColorArgs {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[tauri::command]
fn stroke_begin(state: State<'_, Mutex<EditorApp>>) {
    with_app(&state, |app| {
        if app.core.doc.width == 0 {
            return;
        }
        edit::stroke_begin(app);
    })
}

#[tauri::command]
fn stroke_stamp(
    state: State<'_, Mutex<EditorApp>>,
    x: i32,
    y: i32,
    radius: i32,
    color: ColorArgs,
    erase: bool,
    mirror_x: Option<bool>,
    mirror_y: Option<bool>,
) {
    with_app(&state, |app| {
        edit::stroke_stamp_sym(
            app,
            x,
            y,
            radius,
            state::pack_color(color.r, color.g, color.b, color.a),
            erase,
            mirror_x.unwrap_or(false),
            mirror_y.unwrap_or(false),
        );
    })
}

#[tauri::command]
fn stroke_end(state: State<'_, Mutex<EditorApp>>) {
    with_app(&state, |app| edit::stroke_end(app));
}

#[tauri::command]
fn fill_at(
    state: State<'_, Mutex<EditorApp>>,
    x: i32,
    y: i32,
    color: ColorArgs,
    mirror_x: Option<bool>,
    mirror_y: Option<bool>,
) {
    with_app(&state, |app| {
        edit::fill_at_sym(
            app,
            x,
            y,
            state::pack_color(color.r, color.g, color.b, color.a),
            mirror_x.unwrap_or(false),
            mirror_y.unwrap_or(false),
        );
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn shape_commit(
    state: State<'_, Mutex<EditorApp>>,
    kind: String,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    color: ColorArgs,
    filled: bool,
    mirror_x: Option<bool>,
    mirror_y: Option<bool>,
) {
    with_app(&state, |app| {
        edit::shape_commit(
            app,
            &kind,
            x0,
            y0,
            x1,
            y1,
            radius,
            state::pack_color(color.r, color.g, color.b, color.a),
            filled,
            mirror_x.unwrap_or(false),
            mirror_y.unwrap_or(false),
        );
    })
}

#[tauri::command]
fn recolor_begin(state: State<'_, Mutex<EditorApp>>, r: u8, g: u8, b: u8) {
    with_app(&state, |app| edit::begin_recolor(app, r, g, b))
}

#[tauri::command]
fn recolor_update(state: State<'_, Mutex<EditorApp>>, r: u8, g: u8, b: u8) {
    with_app(&state, |app| edit::update_recolor(app, r, g, b))
}

#[tauri::command]
fn recolor_commit(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        edit::commit_recolor(app);
        document_state(app)
    })
}

#[tauri::command]
fn recolor_cancel(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        edit::cancel_recolor(app);
        document_state(app)
    })
}

#[tauri::command]
fn pick_color(state: State<'_, Mutex<EditorApp>>, x: i32, y: i32) -> Option<PickedColor> {
    with_app(&state, |app| {
        let doc = &app.core.doc;
        if doc.width == 0 || x < 0 || y < 0 || x >= doc.width as i32 || y >= doc.height as i32 {
            return None;
        }
        let layers = selection::effective_layers(app);
        let px = composite_pixel(&layers, x, y);
        let (r, g, b, a) = ((px >> 16) as u8, (px >> 8) as u8, px as u8, (px >> 24) as u8);
        Some(PickedColor { r, g, b, a })
    })
}

/// 二进制 RGBA 直传显示帧：[width: u32 le][height: u32 le][RGBA bytes...]，
/// 彻底省去每帧 PNG 压缩与 Base64 编解码开销。
#[tauri::command]
fn render_composite(state: State<'_, Mutex<EditorApp>>) -> tauri::ipc::Response {
    with_app(&state, |app| {
        let doc = &app.core.doc;
        if doc.width == 0 || doc.height == 0 {
            return tauri::ipc::Response::new(vec![0u8; 8]);
        }
        let (w, h) = (doc.width as usize, doc.height as usize);
        let layers = selection::effective_layers(app);
        let mut fb = vec![0u32; w * h];
        composite_straight_rect(
            &layers,
            &mut fb,
            doc.width as i32,
            (0, 0, doc.width as i32, doc.height as i32),
        );
        let mut out = Vec::with_capacity(8 + w * h * 4);
        out.extend_from_slice(&doc.width.to_le_bytes());
        out.extend_from_slice(&doc.height.to_le_bytes());
        for px in fb {
            out.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, px as u8, (px >> 24) as u8]);
        }
        tauri::ipc::Response::new(out)
    })
}

#[derive(serde::Serialize)]
pub struct LayerThumb {
    pub index: usize,
    pub width: u32,
    pub height: u32,
    pub png: String,
}

/// 单图层缩略图（每行渲染图层预览）
#[tauri::command]
fn render_layer_thumbnail(state: State<'_, Mutex<EditorApp>>, index: usize) -> LayerThumb {
    with_app(&state, |app| {
        let layers = selection::effective_layers(app);
        let Some(layer) = layers.get(index) else {
            return LayerThumb {
                index,
                width: 0,
                height: 0,
                png: String::new(),
            };
        };
        let mut rgba = Vec::with_capacity(layer.pixels.len() * 4);
        for px in &layer.pixels {
            rgba.extend_from_slice(&[(*px >> 16) as u8, (*px >> 8) as u8, *px as u8, (*px >> 24) as u8]);
        }
        let png = encode_png_deflate(&Image::from_rgba(layer.width, layer.height, rgba))
            .map(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes))
            .unwrap_or_default();
        LayerThumb {
            index,
            width: layer.width,
            height: layer.height,
            png,
        }
    })
}

#[tauri::command]
fn select_wand(state: State<'_, Mutex<EditorApp>>, x: i32, y: i32, tolerance: u32) -> DocumentState {
    with_app(&state, |app| {
        selection::select_wand(app, x, y, tolerance);
        document_state(app)
    })
}

#[tauri::command]
fn select_rect(
    state: State<'_, Mutex<EditorApp>>,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> DocumentState {
    with_app(&state, |app| {
        selection::select_rect(app, x0, y0, x1, y1);
        document_state(app)
    })
}

#[tauri::command]
fn select_lasso(state: State<'_, Mutex<EditorApp>>, points: Vec<f64>) -> DocumentState {
    let pts: Vec<(f64, f64)> = points.chunks_exact(2).map(|c| (c[0], c[1])).collect();
    with_app(&state, |app| {
        selection::select_lasso(app, &pts);
        document_state(app)
    })
}

#[tauri::command]
fn selection_clear(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        selection::selection_clear(app);
        document_state(app)
    })
}

#[tauri::command]
fn selection_copy(state: State<'_, Mutex<EditorApp>>) -> bool {
    with_app(&state, |app| selection::copy_selection(app))
}

#[tauri::command]
fn selection_cut(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        selection::cut_selection(app);
        document_state(app)
    })
}

#[tauri::command]
fn selection_paste(state: State<'_, Mutex<EditorApp>>, x: i32, y: i32) -> DocumentState {
    with_app(&state, |app| {
        selection::paste(app, x, y);
        document_state(app)
    })
}

#[tauri::command]
fn selection_clear_pixels(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        selection::clear_sel_pixels(app);
        document_state(app)
    })
}

#[tauri::command]
fn selection_move(state: State<'_, Mutex<EditorApp>>, dx: i32, dy: i32) -> DocumentState {
    with_app(&state, |app| {
        selection::move_selection(app, dx, dy);
        document_state(app)
    })
}

#[tauri::command]
fn selection_float_begin(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        selection::float_begin(app);
        document_state(app)
    })
}

#[tauri::command]
fn selection_float_move(state: State<'_, Mutex<EditorApp>>, dx: i32, dy: i32) -> DocumentState {
    with_app(&state, |app| {
        selection::float_move(app, dx, dy);
        document_state(app)
    })
}

#[tauri::command]
fn selection_float_commit(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        selection::float_commit(app);
        document_state(app)
    })
}

#[tauri::command]
fn selection_float_cancel(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        selection::float_cancel(app);
        document_state(app)
    })
}

#[tauri::command]
fn layer_add(state: State<'_, Mutex<EditorApp>>, prefix: Option<String>) -> DocumentState {
    with_app(&state, |app| {
        layers::add_layer_with_prefix(app, prefix.as_deref());
        document_state(app)
    })
}

#[tauri::command]
fn layer_duplicate(
    state: State<'_, Mutex<EditorApp>>,
    index: usize,
    suffix: Option<String>,
) -> DocumentState {
    with_app(&state, |app| {
        layers::duplicate_layer(app, index, suffix.as_deref());
        document_state(app)
    })
}

#[tauri::command]
fn layer_merge_down(state: State<'_, Mutex<EditorApp>>, index: usize) -> DocumentState {
    with_app(&state, |app| {
        layers::merge_down_layer(app, index);
        document_state(app)
    })
}

#[tauri::command]
fn layer_delete(state: State<'_, Mutex<EditorApp>>, index: usize) -> DocumentState {
    with_app(&state, |app| {
        layers::delete_layer(app, index);
        document_state(app)
    })
}

#[tauri::command]
fn layer_clear(state: State<'_, Mutex<EditorApp>>, index: Option<usize>) -> DocumentState {
    with_app(&state, |app| {
        layers::clear_layer_at(app, index);
        document_state(app)
    })
}

#[tauri::command]
fn layer_meta_begin(state: State<'_, Mutex<EditorApp>>) {
    with_app(&state, layers::meta_begin);
}

#[tauri::command]
fn layer_meta_commit(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        layers::meta_commit(app);
        document_state(app)
    })
}

/// 图层元数据与顺序的唯一写入口：前端是这些状态的真相，Rust 只被动应用。
/// 涉及像素的 add/delete/clear 仍走各自命令。
#[tauri::command]
fn sync_layer_view(
    state: State<'_, Mutex<EditorApp>>,
    views: Vec<layers::LayerView>,
    active: usize,
    order: Vec<usize>,
    record_undo: Option<bool>,
) -> DocumentState {
    with_app(&state, |app| {
        layers::sync_layer_view_opt(app, &views, active, &order, record_undo.unwrap_or(true));
        document_state(app)
    })
}

#[tauri::command]
fn canvas_resize(
    state: State<'_, Mutex<EditorApp>>,
    width: u32,
    height: u32,
    anchor_x: i32,
    anchor_y: i32,
) -> DocumentState {
    with_app(&state, |app| {
        layers::resize_canvas(app, width, height, anchor_x, anchor_y);
        document_state(app)
    })
}

#[tauri::command]
fn canvas_crop_selection(state: State<'_, Mutex<EditorApp>>) -> DocumentState {
    with_app(&state, |app| {
        layers::crop_to_selection(app);
        document_state(app)
    })
}

#[tauri::command]
fn canvas_transform(state: State<'_, Mutex<EditorApp>>, op: String) -> DocumentState {
    with_app(&state, |app| {
        layers::transform_canvas(app, &op);
        document_state(app)
    })
}

#[tauri::command]
fn palette_extract_canvas(state: State<'_, Mutex<EditorApp>>, max: Option<usize>) -> Vec<u32> {
    with_app(&state, |app| edit::extract_palette_colors(app, max.unwrap_or(90)))
}

#[tauri::command]
fn paths_exist(paths: Vec<String>) -> Vec<bool> {
    paths
        .into_iter()
        .map(|p| std::path::Path::new(&p).is_file())
        .collect()
}

/// 从指定文件读取调色板文本。
#[tauri::command]
fn palette_import_path(path: String) -> Result<String, String> {
    persist::palette_read_from_path(&path)
}

/// 将调色板文本写入指定文件。
#[tauri::command]
fn palette_export_path(path: String, text: String) -> Result<(), String> {
    persist::palette_write_to_path(&path, &text)
}

/// 按文件头魔数嗅探图片 MIME（比按扩展名更可靠）。
fn sniff_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] {
        Some("image/png")
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        Some("image/jpeg")
    } else if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 2 && &bytes[..2] == b"BM" {
        Some("image/bmp")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// 读取图片并按真实类型返回 `data:<mime>;base64,<...>`，供 <img> 直接使用。
#[tauri::command]
fn read_file_base64(path: String) -> Result<String, String> {
    const MAX_WALLPAPER_BYTES: u64 = 32 * 1024 * 1024;
    let p = std::path::Path::new(&path);
    // 安全约束：仅允许图片扩展名、常规文件，并限制大小上限。
    let ext_mime = match p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("bmp") => "image/bmp",
        Some("webp") => "image/webp",
        _ => return Err("unsupported image type".into()),
    };
    let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    if meta.len() > MAX_WALLPAPER_BYTES {
        return Err("image too large (limit 32MB)".into());
    }
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    let mime = sniff_image_mime(&bytes).unwrap_or(ext_mime);
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{mime};base64,{b64}"))
}

pub fn run() {
    // WebView2 数据目录按 exe 位置隔离（状态跟随 exe），
    // 避免不同实例因浏览器启动参数不一致而无法共用用户数据目录。
    let data_dir = persist::appdata_dir().join(".webview2");
    let _ = std::fs::create_dir_all(&data_dir);
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &data_dir);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(EditorApp::new()))
        .invoke_handler(tauri::generate_handler![
            document_new,
            document_close,
            document_open,
            document_save,
            document_export_png,
            document_state_cmd,
            render_composite,
            render_layer_thumbnail,
            stroke_begin,
            stroke_stamp,
            stroke_end,
            fill_at,
            shape_commit,
            recolor_begin,
            recolor_update,
            recolor_commit,
            recolor_cancel,
            pick_color,
            select_wand,
            select_rect,
            select_lasso,
            selection_clear,
            selection_copy,
            selection_cut,
            selection_paste,
            selection_clear_pixels,
            selection_move,
            selection_float_begin,
            selection_float_move,
            selection_float_commit,
            selection_float_cancel,
            layer_add,
            layer_duplicate,
            layer_merge_down,
            layer_delete,
            layer_clear,
            layer_meta_begin,
            layer_meta_commit,
            sync_layer_view,
            canvas_resize,
            canvas_crop_selection,
            canvas_transform,
            palette_extract_canvas,
            paths_exist,
            palette_import_path,
            palette_export_path,
            read_file_base64,
            history_undo,
            history_redo
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
