use base64::Engine as _;
use cloud_pxl_edit::{
    copy_masked, diff_rect_edit, flood_mask, mask_bbox, move_masked, polygon_mask, shift_mask,
    straight_alpha_over, Rect, SnapshotEdit,
};
use std::borrow::Cow;

use crate::state::{Clipboard, EditorApp, FloatingSelection, Selection};

fn composite_floating_onto(
    dst_pixels: &mut [u32],
    bw: i32,
    bh: i32,
    src_w: u32,
    src_h: u32,
    src_pixels: &[u32],
    ox: i32,
    oy: i32,
) {
    let x0 = ox.max(0);
    let y0 = oy.max(0);
    let x1 = (ox + src_w as i32).min(bw);
    let y1 = (oy + src_h as i32).min(bh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for py in y0..y1 {
        for px in x0..x1 {
            let sx = (px - ox) as usize;
            let sy = (py - oy) as usize;
            let src = src_pixels[sy * src_w as usize + sx];
            if (src >> 24) == 0 {
                continue;
            }
            let dst_idx = (py * bw + px) as usize;
            dst_pixels[dst_idx] = straight_alpha_over(src, dst_pixels[dst_idx]);
        }
    }
}

/// Returns layers with any active floating selection composited onto its target layer
/// for display rendering and color picking.
pub fn effective_layers(app: &EditorApp) -> Cow<'_, [cloud_pxl_doc::Layer]> {
    let Some(f) = &app.floating else {
        return Cow::Borrowed(&app.core.doc.layers);
    };
    let mut layers = app.core.doc.layers.clone();
    if let Some(layer) = layers.iter_mut().find(|l| l.id == f.layer_id) {
        let (bw, bh) = (layer.width as i32, layer.height as i32);
        composite_floating_onto(
            &mut layer.pixels,
            bw,
            bh,
            f.w,
            f.h,
            &f.pixels,
            f.origin_rect.x as i32 + f.dx,
            f.origin_rect.y as i32 + f.dy,
        );
    }
    Cow::Owned(layers)
}

/// Sets or clears the selection from a full-layer mask
/// (empty mask clears the selection).
fn set_selection_from_mask(app: &mut EditorApp, mask: Vec<u8>) {
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get(idx) else {
        app.selection = None;
        return;
    };
    match mask_bbox(&mask, layer.width as i32, layer.height as i32) {
        Some(rect) => app.selection = Some(Selection { mask, rect }),
        None => app.selection = None,
    }
}

pub fn select_wand(app: &mut EditorApp, x: i32, y: i32, tolerance: u32) {
    float_commit(app);
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get(idx) else {
        return;
    };
    if x < 0 || y < 0 || x >= layer.width as i32 || y >= layer.height as i32 {
        app.selection = None;
        return;
    }
    let mask = flood_mask(
        &layer.pixels,
        layer.width as i32,
        layer.height as i32,
        x,
        y,
        tolerance.min(255),
    );
    set_selection_from_mask(app, mask);
}

pub fn select_rect(app: &mut EditorApp, x0: i32, y0: i32, x1: i32, y1: i32) {
    float_commit(app);
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get(idx) else {
        return;
    };
    let (w, h) = (layer.width as i32, layer.height as i32);
    let (ax, bx) = (x0.min(x1).max(0), x0.max(x1).min(w - 1));
    let (ay, by) = (y0.min(y1).max(0), y0.max(y1).min(h - 1));
    if ax > bx || ay > by {
        app.selection = None;
        return;
    }
    let mut mask = vec![0u8; (w * h) as usize];
    for y in ay..=by {
        let row = (y * w) as usize;
        for x in ax..=bx {
            mask[row + x as usize] = 1;
        }
    }
    set_selection_from_mask(app, mask);
}

pub fn select_lasso(app: &mut EditorApp, pts: &[(f64, f64)]) {
    float_commit(app);
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get(idx) else {
        return;
    };
    let mask = polygon_mask(pts, layer.width as i32, layer.height as i32);
    set_selection_from_mask(app, mask);
}

pub fn selection_clear(app: &mut EditorApp) {
    float_commit(app);
    app.selection = None;
}

fn push_layer_edit(app: &mut EditorApp, layer_idx: usize, layer_id: u64, before: Vec<u32>) {
    let Some(layer) = app.core.doc.layers.get(layer_idx) else {
        return;
    };
    let edit = diff_rect_edit(
        layer_idx as i32,
        layer.width,
        layer.height,
        &before,
        &layer.pixels,
    )
    .unwrap_or_else(|| SnapshotEdit {
        layer_index: layer_idx as i32,
        w_after: layer.width,
        h_after: layer.height,
        w_before: layer.width,
        h_before: layer.height,
        is_rect: false,
        rect: Rect::default(),
        after_pixels: layer.pixels.clone(),
        before_pixels: before,
        compound: Vec::new(),
    });
    app.undo.push_for_layer(layer_id, edit);
    app.core.doc.dirty = app.is_dirty();
}

pub fn copy_selection(app: &mut EditorApp) -> bool {
    if let Some(f) = &app.floating {
        app.clipboard = Some(Clipboard {
            w: f.w,
            h: f.h,
            pixels: f.pixels.clone(),
        });
        return true;
    }
    let Some(sel) = app.selection.clone() else {
        return false;
    };
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get(idx) else {
        return false;
    };
    match copy_masked(&layer.pixels, layer.width as i32, layer.height as i32, &sel.mask) {
        Some((w, h, pixels)) => {
            app.clipboard = Some(Clipboard { w, h, pixels });
            true
        }
        None => false,
    }
}

pub fn cut_selection(app: &mut EditorApp) -> bool {
    float_commit(app);
    if !copy_selection(app) {
        return false;
    }
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get_mut(idx) else {
        return false;
    };
    let layer_id = layer.id;
    let before = layer.pixels.clone();
    let Some(sel) = &app.selection else {
        return false;
    };
    for (i, &m) in sel.mask.iter().enumerate() {
        if m != 0 && i < layer.pixels.len() {
            layer.pixels[i] = 0;
        }
    }
    push_layer_edit(app, idx, layer_id, before);
    true
}

pub fn paste(app: &mut EditorApp, x: i32, y: i32) -> bool {
    float_commit(app);
    crate::edit::cancel_recolor(app);
    let Some(clip) = app.clipboard.clone() else {
        return false;
    };
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get(idx) else {
        return false;
    };
    let (w, h) = (layer.width as i32, layer.height as i32);
    if w <= 0 || h <= 0 || clip.w == 0 || clip.h == 0 {
        return false;
    }
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + clip.w as i32).min(w);
    let y1 = (y + clip.h as i32).min(h);
    if x0 >= x1 || y0 >= y1 {
        return false;
    }
    // 在画布坐标系内构建选区蒙版：取剪贴板矩形与画布 (0..w, 0..h) 的交集，
    // 粘贴原点锚定在钳制后的 (x0, y0)，越界偏移由 FloatingSelection 的 dx/dy 表示。
    let mut origin_mask = vec![0u8; (w * h) as usize];
    for py in y0..y1 {
        for px in x0..x1 {
            let sx = (px - x) as usize;
            let sy = (py - y) as usize;
            if (clip.pixels[sy * clip.w as usize + sx] >> 24) != 0 {
                origin_mask[(py * w + px) as usize] = 1;
            }
        }
    }
    if origin_mask.iter().all(|&m| m == 0) {
        for py in y0..y1 {
            for px in x0..x1 {
                origin_mask[(py * w + px) as usize] = 1;
            }
        }
    }
    let origin_rect = Rect {
        x: x.max(0) as u32,
        y: y.max(0) as u32,
        w: clip.w,
        h: clip.h,
    };
    let dx = if x < 0 { x } else { 0 };
    let dy = if y < 0 { y } else { 0 };
    app.floating = Some(FloatingSelection {
        layer_id: layer.id,
        origin_rect,
        origin_mask: origin_mask.clone(),
        w: clip.w,
        h: clip.h,
        pixels: clip.pixels,
        dx,
        dy,
        from_paste: true,
        original_pixels: layer.pixels.clone(),
    });
    app.selection = mask_bbox(&origin_mask, w, h).map(|rect| Selection {
        mask: origin_mask,
        rect,
    });
    app.core.doc.dirty = app.is_dirty();
    true
}

pub fn float_begin(app: &mut EditorApp) -> bool {
    if app.floating.is_some() {
        return true;
    }
    crate::edit::cancel_recolor(app);
    let Some(sel) = app.selection.clone() else {
        return false;
    };
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get_mut(idx) else {
        return false;
    };
    let (w, h) = (layer.width as i32, layer.height as i32);
    let Some((cw, ch, pixels)) = copy_masked(&layer.pixels, w, h, &sel.mask) else {
        return false;
    };
    let original_pixels = layer.pixels.clone();
    for (i, &m) in sel.mask.iter().enumerate() {
        if m != 0 && i < layer.pixels.len() {
            layer.pixels[i] = 0;
        }
    }
    app.floating = Some(FloatingSelection {
        layer_id: layer.id,
        origin_rect: sel.rect,
        origin_mask: sel.mask,
        w: cw,
        h: ch,
        pixels,
        dx: 0,
        dy: 0,
        from_paste: false,
        original_pixels,
    });
    true
}

pub fn float_move(app: &mut EditorApp, dx: i32, dy: i32) {
    if let Some(f) = app.floating.as_mut() {
        f.dx = dx;
        f.dy = dy;
        app.core.doc.dirty = app.is_dirty();
    }
}

pub fn float_commit(app: &mut EditorApp) {
    let Some(f) = app.floating.take() else {
        return;
    };
    let target_idx = app
        .core
        .doc
        .layers
        .iter()
        .position(|l| l.id == f.layer_id)
        .unwrap_or(app.core.doc.active_layer);
    let Some(layer) = app.core.doc.layers.get_mut(target_idx) else {
        return;
    };
    if !f.from_paste && f.dx == 0 && f.dy == 0 {
        layer.pixels = f.original_pixels;
        app.selection = Some(Selection {
            mask: f.origin_mask,
            rect: f.origin_rect,
        });
        app.core.doc.dirty = app.is_dirty();
        return;
    }
    let (w, h) = (layer.width as i32, layer.height as i32);
    composite_floating_onto(
        &mut layer.pixels,
        w,
        h,
        f.w,
        f.h,
        &f.pixels,
        f.origin_rect.x as i32 + f.dx,
        f.origin_rect.y as i32 + f.dy,
    );
    let new_mask = shift_mask(&f.origin_mask, w, h, f.dx, f.dy);
    app.selection = mask_bbox(&new_mask, w, h).map(|rect| Selection {
        mask: new_mask,
        rect,
    });
    if layer.pixels != f.original_pixels {
        push_layer_edit(app, target_idx, f.layer_id, f.original_pixels);
    } else {
        app.core.doc.dirty = app.is_dirty();
    }
}

pub fn float_cancel(app: &mut EditorApp) {
    let Some(f) = app.floating.take() else {
        return;
    };
    if f.from_paste {
        app.selection = None;
    } else {
        if let Some(layer) = app.core.doc.layers.iter_mut().find(|l| l.id == f.layer_id) {
            layer.pixels = f.original_pixels;
        }
        app.selection = Some(Selection {
            mask: f.origin_mask,
            rect: f.origin_rect,
        });
    }
    app.core.doc.dirty = app.is_dirty();
}

pub fn clear_sel_pixels(app: &mut EditorApp) {
    if let Some(f) = app.floating.take() {
        if !f.from_paste {
            if let Some(idx) = app.core.doc.layers.iter().position(|l| l.id == f.layer_id) {
                push_layer_edit(app, idx, f.layer_id, f.original_pixels);
            }
        } else {
            app.core.doc.dirty = app.is_dirty();
        }
        return;
    }
    let Some(sel) = app.selection.clone() else {
        return;
    };
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get_mut(idx) else {
        return;
    };
    let layer_id = layer.id;
    let before = layer.pixels.clone();
    for (i, &m) in sel.mask.iter().enumerate() {
        if m != 0 && i < layer.pixels.len() {
            layer.pixels[i] = 0;
        }
    }
    if layer.pixels != before {
        push_layer_edit(app, idx, layer_id, before);
    }
}

pub fn move_selection(app: &mut EditorApp, dx: i32, dy: i32) {
    if let Some(f) = app.floating.as_mut() {
        f.dx += dx;
        f.dy += dy;
        app.core.doc.dirty = app.is_dirty();
        return;
    }
    let Some(sel) = app.selection.clone() else {
        return;
    };
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get_mut(idx) else {
        return;
    };
    let layer_id = layer.id;
    let (w, h) = (layer.width as i32, layer.height as i32);
    let before = layer.pixels.clone();
    move_masked(&mut layer.pixels, w, h, &sel.mask, dx, dy);
    let new_mask = shift_mask(&sel.mask, w, h, dx, dy);
    push_layer_edit(app, idx, layer_id, before);
    set_selection_from_mask(app, new_mask);
}

#[derive(serde::Serialize)]
#[allow(non_snake_case)]
pub struct SelectionInfo {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// full-layer mask, base64
    pub mask: String,
    /// floating selection offset (relative to origin_rect) when floating
    pub dx: i32,
    pub dy: i32,
}

pub fn selection_info(app: &EditorApp) -> Option<SelectionInfo> {
    if let Some(f) = &app.floating {
        let layer = app.core.doc.layers.iter().find(|l| l.id == f.layer_id)?;
        let (w, h) = (layer.width as i32, layer.height as i32);
        let shifted = shift_mask(&f.origin_mask, w, h, f.dx, f.dy);
        let rect = mask_bbox(&shifted, w, h)?;
        return Some(SelectionInfo {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            mask: base64::engine::general_purpose::STANDARD.encode(&shifted),
            dx: f.dx,
            dy: f.dy,
        });
    }
    let sel = app.selection.as_ref()?;
    Some(SelectionInfo {
        x: sel.rect.x,
        y: sel.rect.y,
        w: sel.rect.w,
        h: sel.rect.h,
        mask: base64::engine::general_purpose::STANDARD.encode(&sel.mask),
        dx: 0,
        dy: 0,
    })
}
