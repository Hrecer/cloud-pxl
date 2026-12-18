use cloud_pxl_compose::composite_straight_rect;
use cloud_pxl_doc::{Layer, MAX_CANVAS_DIM};
use cloud_pxl_edit::{diff_rect_edit, LayerMetaItem, SnapshotEdit};

use crate::state::EditorApp;

#[derive(serde::Deserialize)]
#[allow(non_snake_case)]
pub struct LayerView {
    pub name: String,
    pub opacity: u8,
    pub visible: bool,
    pub blendMode: u32,
}

pub fn snapshot_meta(layers: &[Layer]) -> Vec<LayerMetaItem> {
    layers
        .iter()
        .map(|l| LayerMetaItem {
            id: l.id,
            name: l.name.clone(),
            opacity: l.opacity,
            visible: l.visible,
            blend_mode: l.blend_mode,
        })
        .collect()
}

pub fn meta_begin(app: &mut EditorApp) {
    if app.meta_checkpoint.is_none() {
        app.meta_checkpoint = Some((snapshot_meta(&app.core.doc.layers), app.core.doc.active_layer));
    }
}

pub fn meta_commit(app: &mut EditorApp) {
    let Some((before_meta, before_active)) = app.meta_checkpoint.take() else {
        return;
    };
    let after_meta = snapshot_meta(&app.core.doc.layers);
    let after_active = app.core.doc.active_layer;
    app.undo
        .push_layer_meta(before_meta, before_active, after_meta, after_active);
    app.core.doc.dirty = app.is_dirty();
}

/// 把前端持有的图层视图（元数据、顺序、激活图层）应用到像素文档。
/// `order[new] = old index`：像素按该顺序重排，元数据由 `views` 覆盖，
/// 同时重映射撤销历史的图层索引。
pub fn sync_layer_view(app: &mut EditorApp, views: &[LayerView], active: usize, order: &[usize]) {
    sync_layer_view_opt(app, views, active, order, false);
}

pub fn sync_layer_view_opt(
    app: &mut EditorApp,
    views: &[LayerView],
    active: usize,
    order: &[usize],
    record_undo: bool,
) {
    let before_meta = if record_undo && app.meta_checkpoint.is_none() {
        Some((snapshot_meta(&app.core.doc.layers), app.core.doc.active_layer))
    } else {
        None
    };

    let old_to_new = {
        let doc = &mut app.core.doc;
        if doc.width == 0 || views.len() != doc.layers.len() || order.len() != doc.layers.len() {
            return;
        }
        let n = doc.layers.len();
        let mut seen = vec![false; n];
        for &o in order {
            if o >= n || seen[o] {
                return;
            }
            seen[o] = true;
        }

        let old = std::mem::take(&mut doc.layers);
        let mut reordered: Vec<Layer> = Vec::with_capacity(n);
        for &o in order {
            reordered.push(old[o].clone());
        }
        for (layer, view) in reordered.iter_mut().zip(views.iter()) {
            layer.name = view.name.clone();
            layer.opacity = view.opacity;
            layer.visible = view.visible;
            layer.blend_mode = view.blendMode;
        }
        let mut old_to_new = vec![0usize; n];
        for (new_pos, &o) in order.iter().enumerate() {
            old_to_new[o] = new_pos;
        }
        doc.layers = reordered;
        doc.active_layer = active.min(n.saturating_sub(1));
        old_to_new
    };
    app.undo.remap_layer_indices(&old_to_new);
    if let Some(rs) = app.recolor.as_mut() {
        rs.remap_layers(order);
    }
    if let Some((b_meta, b_active)) = before_meta {
        let a_meta = snapshot_meta(&app.core.doc.layers);
        // Pure activeLayer clicks do not push undo steps; metadata or order changes do.
        if b_meta != a_meta {
            app.undo
                .push_layer_meta(b_meta, b_active, a_meta, app.core.doc.active_layer);
        }
    }
    let dirty = app.is_dirty();
    app.core.doc.dirty = dirty;
}

/// 生成 `prefix N`：N 取现有图层名中最大编号 + 1 与当前图层数 + 1 的较大值。
fn next_layer_name(layers: &[Layer], prefix: &str) -> String {
    let mut max_num = 0usize;
    for l in layers {
        for p in [prefix, "图层", "Layer"] {
            if let Some(rest) = l.name.strip_prefix(p) {
                if let Ok(n) = rest.trim().parse::<usize>() {
                    max_num = max_num.max(n);
                }
            }
        }
    }
    format!("{prefix} {}", max_num.max(layers.len()) + 1)
}

pub fn add_layer(app: &mut EditorApp) {
    add_layer_with_prefix(app, None);
}

pub fn add_layer_with_prefix(app: &mut EditorApp, prefix: Option<&str>) {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let prefix_str = prefix.filter(|p| !p.trim().is_empty()).unwrap_or("图层");
    let (at, prev_active, layer) = {
        let doc = &mut app.core.doc;
        if doc.width == 0 {
            return;
        }
        let prev_active = doc.active_layer;
        let name = next_layer_name(&doc.layers, prefix_str);
        let layer = Layer::new(doc.width, doc.height, name);
        let at = (doc.active_layer + 1).min(doc.layers.len());
        doc.layers.insert(at, layer.clone());
        doc.active_layer = at;
        (at, prev_active, layer)
    };
    app.undo.push_layer_insert(at, layer, prev_active, at);
    app.core.doc.dirty = app.is_dirty();
    app.selection = None;
}

pub fn duplicate_layer(app: &mut EditorApp, index: usize, suffix: Option<&str>) {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let copy_suffix = suffix.filter(|s| !s.trim().is_empty()).unwrap_or("副本");
    let (at, prev_active, dup) = {
        let doc = &mut app.core.doc;
        let Some(src) = doc.layers.get(index).cloned() else {
            return;
        };
        let prev_active = doc.active_layer;
        let mut dup = Layer::new(src.width, src.height, format!("{} {}", src.name, copy_suffix));
        dup.opacity = src.opacity;
        dup.visible = src.visible;
        dup.blend_mode = src.blend_mode;
        dup.pixels = src.pixels;
        let at = index + 1;
        doc.layers.insert(at, dup.clone());
        doc.active_layer = at;
        (at, prev_active, dup)
    };
    app.undo.push_layer_insert(at, dup, prev_active, at);
    app.core.doc.dirty = app.is_dirty();
    app.selection = None;
}

pub fn merge_down_layer(app: &mut EditorApp, index: usize) {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let doc = &mut app.core.doc;
    if doc.width == 0 || index == 0 || index >= doc.layers.len() {
        return;
    }
    let before_w = doc.width;
    let before_h = doc.height;
    let before_layers = doc.layers.clone();
    let before_active = doc.active_layer;

    let upper = doc.layers.remove(index);
    let lower = &mut doc.layers[index - 1];
    let w = lower.width as usize;
    let h = lower.height as usize;

    // Composite `upper` over `lower` pixels regardless of `lower`'s own opacity/visibility,
    // preserving `lower`'s layer metadata after merge.
    let mut base = lower.clone();
    base.visible = true;
    base.opacity = 255;
    base.blend_mode = 0;

    let mut fb = vec![0u32; w * h];
    composite_straight_rect(
        &[base, upper],
        &mut fb,
        lower.width as i32,
        (0, 0, lower.width as i32, lower.height as i32),
    );
    lower.pixels = fb;
    doc.active_layer = index - 1;

    let after_layers = doc.layers.clone();
    let after_active = doc.active_layer;
    app.undo.push_doc_snapshot(
        before_w,
        before_h,
        before_layers,
        before_active,
        doc.width,
        doc.height,
        after_layers,
        after_active,
    );
    app.core.doc.dirty = app.is_dirty();
    app.selection = None;
}

pub fn delete_layer(app: &mut EditorApp, index: usize) {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let (removed, prev_active, next_active) = {
        let doc = &mut app.core.doc;
        if doc.layers.len() <= 1 || index >= doc.layers.len() {
            return;
        }
        let prev_active = doc.active_layer;
        let removed = doc.layers.remove(index);
        if doc.active_layer >= doc.layers.len() {
            doc.active_layer = doc.layers.len() - 1;
        } else if doc.active_layer > index {
            doc.active_layer -= 1;
        }
        (removed, prev_active, doc.active_layer)
    };
    app.undo
        .push_layer_remove(index, removed, prev_active, next_active);
    app.core.doc.dirty = app.is_dirty();
    app.selection = None;
}

pub fn clear_layer_at(app: &mut EditorApp, target_index: Option<usize>) {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let idx = target_index.unwrap_or(app.core.doc.active_layer);
    let Some(layer) = app.core.doc.layers.get_mut(idx) else {
        return;
    };
    let layer_id = layer.id;
    let before = layer.pixels.clone();
    if layer.pixels.iter().all(|&p| p == 0) {
        return;
    }
    for p in layer.pixels.iter_mut() {
        *p = 0;
    }
    let edit = diff_rect_edit(idx as i32, layer.width, layer.height, &before, &layer.pixels)
        .unwrap_or_else(|| SnapshotEdit {
            layer_index: idx as i32,
            w_after: layer.width,
            h_after: layer.height,
            w_before: layer.width,
            h_before: layer.height,
            is_rect: false,
            rect: cloud_pxl_edit::Rect::default(),
            after_pixels: layer.pixels.clone(),
            before_pixels: before,
            compound: Vec::new(),
        });
    app.undo.push_for_layer(layer_id, edit);
    app.core.doc.dirty = app.is_dirty();
    app.selection = None;
}

pub fn clear_layer(app: &mut EditorApp) {
    clear_layer_at(app, None);
}

/// Resizes the canvas and all layers to `(new_w, new_h)` anchored by `anchor_x, anchor_y` in `{-1, 0, 1}`.
pub fn resize_canvas(app: &mut EditorApp, new_w: u32, new_h: u32, anchor_x: i32, anchor_y: i32) {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let nw = new_w.clamp(1, MAX_CANVAS_DIM);
    let nh = new_h.clamp(1, MAX_CANVAS_DIM);
    let doc = &mut app.core.doc;
    if doc.width == 0 || (doc.width == nw && doc.height == nh) {
        return;
    }
    let before_w = doc.width;
    let before_h = doc.height;
    let before_layers = doc.layers.clone();
    let before_active = doc.active_layer;

    let ox = match anchor_x.signum() {
        -1 => 0,
        1 => nw as i32 - before_w as i32,
        _ => (nw as i32 - before_w as i32) / 2,
    };
    let oy = match anchor_y.signum() {
        -1 => 0,
        1 => nh as i32 - before_h as i32,
        _ => (nh as i32 - before_h as i32) / 2,
    };

    for l in &mut doc.layers {
        let mut next = vec![0u32; (nw as usize) * (nh as usize)];
        for sy in 0..l.height as i32 {
            let dy = sy + oy;
            if dy < 0 || dy >= nh as i32 {
                continue;
            }
            for sx in 0..l.width as i32 {
                let dx = sx + ox;
                if dx < 0 || dx >= nw as i32 {
                    continue;
                }
                next[(dy as usize) * (nw as usize) + (dx as usize)] =
                    l.pixels[(sy as usize) * (l.width as usize) + (sx as usize)];
            }
        }
        l.width = nw;
        l.height = nh;
        l.pixels = next;
    }
    doc.width = nw;
    doc.height = nh;

    let after_layers = doc.layers.clone();
    let after_active = doc.active_layer;
    app.undo.push_doc_snapshot(
        before_w,
        before_h,
        before_layers,
        before_active,
        nw,
        nh,
        after_layers,
        after_active,
    );
    app.selection = None;
    app.core.doc.dirty = app.is_dirty();
}

/// Crops canvas and all layers to the current selection bounding box.
pub fn crop_to_selection(app: &mut EditorApp) -> bool {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let Some(sel) = app.selection.clone() else {
        return false;
    };
    let rect = sel.rect;
    if rect.w == 0 || rect.h == 0 {
        return false;
    }
    let doc = &mut app.core.doc;
    if doc.width == 0 || (rect.x == 0 && rect.y == 0 && rect.w == doc.width && rect.h == doc.height) {
        return false;
    }
    let before_w = doc.width;
    let before_h = doc.height;
    let before_layers = doc.layers.clone();
    let before_active = doc.active_layer;

    for l in &mut doc.layers {
        let mut next = vec![0u32; (rect.w as usize) * (rect.h as usize)];
        for ry in 0..rect.h {
            let sy = rect.y + ry;
            if sy >= l.height {
                continue;
            }
            for rx in 0..rect.w {
                let sx = rect.x + rx;
                if sx >= l.width {
                    continue;
                }
                next[(ry * rect.w + rx) as usize] = l.pixels[(sy * l.width + sx) as usize];
            }
        }
        l.width = rect.w;
        l.height = rect.h;
        l.pixels = next;
    }
    doc.width = rect.w;
    doc.height = rect.h;

    let after_layers = doc.layers.clone();
    let after_active = doc.active_layer;
    app.undo.push_doc_snapshot(
        before_w,
        before_h,
        before_layers,
        before_active,
        rect.w,
        rect.h,
        after_layers,
        after_active,
    );
    app.selection = None;
    app.core.doc.dirty = app.is_dirty();
    true
}

/// Flips or rotates the entire canvas (`"flip_h"`, `"flip_v"`, `"rotate_cw"`, `"rotate_ccw"`, `"rotate_180"`).
pub fn transform_canvas(app: &mut EditorApp, op: &str) {
    crate::selection::float_commit(app);
    crate::edit::cancel_recolor(app);
    let doc = &mut app.core.doc;
    if doc.width == 0 || doc.height == 0 {
        return;
    }
    let before_w = doc.width;
    let before_h = doc.height;
    let before_layers = doc.layers.clone();
    let before_active = doc.active_layer;

    let (nw, nh) = match op {
        "rotate_cw" | "rotate_ccw" => (before_h, before_w),
        "flip_h" | "flip_v" | "rotate_180" => (before_w, before_h),
        _ => return,
    };

    for l in &mut doc.layers {
        let w = l.width as usize;
        let h = l.height as usize;
        let mut next = vec![0u32; (nw as usize) * (nh as usize)];
        for y in 0..h {
            for x in 0..w {
                let px = l.pixels[y * w + x];
                let (nx, ny) = match op {
                    "flip_h" => (w - 1 - x, y),
                    "flip_v" => (x, h - 1 - y),
                    "rotate_180" => (w - 1 - x, h - 1 - y),
                    "rotate_cw" => (h - 1 - y, x),
                    "rotate_ccw" => (y, w - 1 - x),
                    _ => (x, y),
                };
                next[ny * (nw as usize) + nx] = px;
            }
        }
        l.width = nw;
        l.height = nh;
        l.pixels = next;
    }
    doc.width = nw;
    doc.height = nh;

    let after_layers = doc.layers.clone();
    let after_active = doc.active_layer;
    app.undo.push_doc_snapshot(
        before_w,
        before_h,
        before_layers,
        before_active,
        nw,
        nh,
        after_layers,
        after_active,
    );
    app.selection = None;
    app.core.doc.dirty = app.is_dirty();
}
