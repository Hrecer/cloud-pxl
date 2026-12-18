use cloud_pxl_compose::composite_straight_rect;
use cloud_pxl_edit::{
    color_to_buffer, diff_rect_edit, ellipse_points, flood_fill_masked, line_points, rect_points,
    stamp_brush, straight_alpha_over, Rect, SnapshotEdit,
};
use std::collections::HashMap;

use crate::state::{EditorApp, RecolorState};

/// One in-progress stroke: rect edits accumulated per stamp, pushed as a
/// single compound edit on stroke_end (one undo per stroke).
/// `last` tracks the previous stamp point; `stroke_stamp` interpolates along
/// a Bresenham line from it so fast pointer moves never leave gaps.
pub struct Stroke {
    pub layer_id: u64,
    pub edits: Vec<SnapshotEdit>,
    pub last: Option<(i32, i32)>,
}

fn rect_edit(
    layer_index: i32,
    w: u32,
    h: u32,
    rect: Rect,
    before: Vec<u32>,
    after: Vec<u32>,
) -> SnapshotEdit {
    SnapshotEdit {
        layer_index,
        w_after: w,
        h_after: h,
        w_before: w,
        h_before: h,
        is_rect: true,
        rect,
        after_pixels: after,
        before_pixels: before,
        compound: Vec::new(),
    }
}

fn grab_rect(pix: &[u32], w: u32, rect: &Rect) -> Vec<u32> {
    let mut out = Vec::with_capacity((rect.w * rect.h) as usize);
    for row in rect.y..rect.y + rect.h {
        let start = (row * w + rect.x) as usize;
        out.extend_from_slice(&pix[start..start + rect.w as usize]);
    }
    out
}

pub fn stroke_begin(app: &mut EditorApp) {
    crate::selection::float_commit(app);
    let idx = app.core.doc.active_layer;
    let Some(layer) = app.core.doc.layers.get(idx) else {
        return;
    };
    app.stroke = Some(Stroke {
        layer_id: layer.id,
        edits: Vec::new(),
        last: None,
    });
}

/// One stamp: snapshot the clamped box, apply stamp_brush, mask if selection active, return the edit.
fn stamp_edit(
    doc: &mut cloud_pxl_doc::Document,
    x: i32,
    y: i32,
    radius: i32,
    color: u32,
    erase: bool,
    selection_mask: Option<&[u8]>,
) -> Option<SnapshotEdit> {
    let idx = doc.active_layer;
    let layer = doc.layers.get_mut(idx)?;
    let (w, h) = (layer.width as i32, layer.height as i32);
    // stamped box (clamped), matching stamp_brush bounds.
    // Keep these signed: `x + radius` may be negative when the pointer moves
    // past the left/top edge during a captured stroke. Casting a negative to
    // u32 before the bounds check yields a huge rect and panics in grab_rect.
    let x0 = (x - radius).max(0);
    let y0 = (y - radius).max(0);
    let x1 = (x + radius).min(w - 1);
    let y1 = (y + radius).min(h - 1);
    if x0 > x1 || y0 > y1 {
        return None;
    }
    let rect = Rect {
        x: x0 as u32,
        y: y0 as u32,
        w: (x1 - x0 + 1) as u32,
        h: (y1 - y0 + 1) as u32,
    };
    let before = grab_rect(&layer.pixels, layer.width, &rect);
    stamp_brush(&mut layer.pixels, w, h, x, y, radius, color, erase);
    if let Some(mask) = selection_mask.filter(|m| m.len() == layer.pixels.len()) {
        for row in 0..rect.h {
            let py = rect.y + row;
            for col in 0..rect.w {
                let px = rect.x + col;
                let p_idx = (py * layer.width + px) as usize;
                if mask[p_idx] == 0 {
                    layer.pixels[p_idx] = before[(row * rect.w + col) as usize];
                }
            }
        }
    }
    let after = grab_rect(&layer.pixels, layer.width, &rect);
    // Skip no-op stamps (e.g. re-stamping an already-painted boundary point)
    // so the compound history stays small and the layer isn't marked dirty
    // for a stamp that changed nothing.
    if before == after {
        return None;
    }
    doc.dirty = true;
    Some(rect_edit(idx as i32, layer.width, layer.height, rect, before, after))
}

fn mirror_points(x: i32, y: i32, w: i32, h: i32, mirror_x: bool, mirror_y: bool) -> Vec<(i32, i32)> {
    let mut pts = vec![(x, y)];
    let mx = w - 1 - x;
    let my = h - 1 - y;
    if mirror_x && mx != x {
        pts.push((mx, y));
    }
    if mirror_y && my != y {
        pts.push((x, my));
        if mirror_x && mx != x {
            pts.push((mx, my));
        }
    }
    pts
}

pub fn stroke_stamp(app: &mut EditorApp, x: i32, y: i32, radius: i32, color: u32, erase: bool) {
    stroke_stamp_sym(app, x, y, radius, color, erase, false, false);
}

#[allow(clippy::too_many_arguments)]
pub fn stroke_stamp_sym(
    app: &mut EditorApp,
    x: i32,
    y: i32,
    radius: i32,
    color: u32,
    erase: bool,
    mirror_x: bool,
    mirror_y: bool,
) {
    if app.stroke.is_none() {
        return;
    }
    let (doc_w, doc_h) = (app.core.doc.width as i32, app.core.doc.height as i32);
    let prev = app
        .stroke
        .as_mut()
        .and_then(|s| s.last.replace((x, y)));
    // Bresenham walk from the previous point; both step conditions test the
    // pre-step error
    let points: Vec<(i32, i32)> = match prev {
        None => vec![(x, y)],
        Some((lx, ly)) => {
            let dx = x - lx;
            let dy = y - ly;
            let (abs_dx, abs_dy) = (dx.abs(), dy.abs());
            let sx = if dx != 0 && lx <= x { 1 } else { -1 };
            let sy = if dy != 0 && ly <= y { 1 } else { -1 };
            let (mut cx, mut cy) = (lx, ly);
            let mut e = abs_dx - abs_dy;
            let mut pts = vec![(lx, ly)];
            while cx != x || cy != y {
                let step_x = 2 * e >= -abs_dy;
                let step_y = 2 * e <= abs_dx;
                if step_x {
                    e -= abs_dy;
                    cx += sx;
                }
                if step_y {
                    e += abs_dx;
                    cy += sy;
                }
                pts.push((cx, cy));
            }
            pts
        }
    };
    let mask = app.selection.as_ref().map(|s| s.mask.clone());
    let Some(stroke) = app.stroke.as_mut() else {
        return;
    };
    for (px, py) in points {
        for (sx, sy) in mirror_points(px, py, doc_w, doc_h, mirror_x, mirror_y) {
            if let Some(edit) =
                stamp_edit(&mut app.core.doc, sx, sy, radius, color, erase, mask.as_deref())
            {
                stroke.edits.push(edit);
            }
        }
    }
}

pub fn stroke_end(app: &mut EditorApp) {
    if let Some(stroke) = app.stroke.take() {
        if !stroke.edits.is_empty() {
            let layer_id = stroke.layer_id;
            let items: Vec<(u64, SnapshotEdit)> =
                stroke.edits.into_iter().map(|e| (layer_id, e)).collect();
            app.undo.push_compound_for_layers(items);
        }
    }
    app.core.doc.dirty = app.is_dirty();
}

fn color_for_buffer(r: u8, g: u8, b: u8) -> u32 {
    // Layer pixels are 0xAARRGGBB (render_composite / stamp_brush output).
    (255u32 << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// begin_recolor: snapshot every matching pixel
/// across all layers before the color wheel takes over live preview.
pub fn begin_recolor(app: &mut EditorApp, r: u8, g: u8, b: u8) {
    crate::selection::float_commit(app);
    if let Some(rs) = app.recolor.take() {
        if rs.changed {
            push_recolor_edit(app, &rs);
        }
    }
    let source = color_for_buffer(r, g, b);
    let snapshots: Vec<Vec<u32>> = app.core.doc.layers.iter().map(|l| l.pixels.clone()).collect();
    let positions: Vec<Vec<usize>> = snapshots
        .iter()
        .map(|pixels| {
            pixels
                .iter()
                .enumerate()
                .filter_map(|(i, &px)| if px == source { Some(i) } else { None })
                .collect()
        })
        .collect();
    app.recolor = Some(RecolorState {
        source,
        current: source,
        snapshots,
        positions,
        changed: false,
    });
}

/// update_recolor: restore the snapshot then write
/// the wheel color to the recorded pixels, until the source color is selected.
pub fn update_recolor(app: &mut EditorApp, r: u8, g: u8, b: u8) {
    let Some(rs) = app.recolor.as_ref() else { return };
    // Structural layer changes during a recolor would misalign the per-layer
    // snapshots/positions; skip live updates in that case rather than writing
    // to the wrong layer indices.
    if app.core.doc.layers.len() != rs.snapshots.len() {
        return;
    }
    let next = color_for_buffer(r, g, b);
    if next == rs.current {
        return;
    }
    for (layer, (snapshot, positions)) in app
        .core
        .doc
        .layers
        .iter_mut()
        .zip(rs.snapshots.iter().zip(rs.positions.iter()))
    {
        for &i in positions {
            layer.pixels[i] = if next == rs.source { snapshot[i] } else { next };
        }
    }
    if let Some(rs) = app.recolor.as_mut() {
        rs.current = next;
        rs.changed = next != rs.source;
    }
    app.core.doc.dirty = app.is_dirty();
}

fn push_recolor_edit(app: &mut EditorApp, rs: &RecolorState) {
    let edits: Vec<(u64, SnapshotEdit)> = app
        .core
        .doc
        .layers
        .iter()
        .enumerate()
        .filter_map(|(i, layer)| {
            let positions = rs.positions.get(i)?;
            if positions.is_empty() {
                return None;
            }
            let before = rs.snapshots.get(i)?;
            let edit = diff_rect_edit(i as i32, layer.width, layer.height, before, &layer.pixels)
                .unwrap_or_else(|| SnapshotEdit {
                    layer_index: i as i32,
                    w_after: layer.width,
                    h_after: layer.height,
                    w_before: layer.width,
                    h_before: layer.height,
                    is_rect: false,
                    rect: Rect::default(),
                    after_pixels: layer.pixels.clone(),
                    before_pixels: before.clone(),
                    compound: Vec::new(),
                });
            Some((layer.id, edit))
        })
        .collect();
    if edits.is_empty() {
        return;
    }
    app.undo.push_compound_for_layers(edits);
}

/// commit_recolor: one undoable compound edit
/// covering all layers touched by the live recolor.
pub fn commit_recolor(app: &mut EditorApp) {
    if let Some(rs) = app.recolor.take() {
        if rs.changed && rs.current != rs.source {
            push_recolor_edit(app, &rs);
        }
    }
    app.core.doc.dirty = app.is_dirty();
}

/// Cancel an in-progress recolor. Only pixels recorded in the snapshots are
/// restored (never whole layers), so drawing done elsewhere during the live
/// preview survives. No-op when no recolor is active.
pub fn cancel_recolor(app: &mut EditorApp) {
    let Some(rs) = app.recolor.take() else { return };
    if app.core.doc.layers.len() == rs.snapshots.len() {
        for (layer, (snapshot, positions)) in app
            .core
            .doc
            .layers
            .iter_mut()
            .zip(rs.snapshots.iter().zip(rs.positions.iter()))
        {
            for &i in positions {
                if i < snapshot.len() && i < layer.pixels.len() {
                    layer.pixels[i] = snapshot[i];
                }
            }
        }
    }
    app.core.doc.dirty = app.is_dirty();
}

pub fn fill_at(app: &mut EditorApp, x: i32, y: i32, color: u32) {
    fill_at_sym(app, x, y, color, false, false);
}

pub fn fill_at_sym(
    app: &mut EditorApp,
    x: i32,
    y: i32,
    color: u32,
    mirror_x: bool,
    mirror_y: bool,
) {
    crate::selection::float_commit(app);
    let idx = app.core.doc.active_layer;
    let mask = app.selection.as_ref().map(|s| s.mask.clone());
    let Some(layer) = app.core.doc.layers.get_mut(idx) else {
        return;
    };
    let layer_id = layer.id;
    let (w, h) = (layer.width as i32, layer.height as i32);
    if x < 0 || y < 0 || x >= w || y >= h {
        return;
    }
    let before = layer.pixels.clone();
    for (sx, sy) in mirror_points(x, y, w, h, mirror_x, mirror_y) {
        flood_fill_masked(&mut layer.pixels, w, h, sx, sy, color, mask.as_deref());
    }
    let Some(edit) = diff_rect_edit(idx as i32, layer.width, layer.height, &before, &layer.pixels) else {
        return;
    };
    app.undo.push_for_layer(layer_id, edit);
    app.core.doc.dirty = app.is_dirty();
}

/// Commits an integer rasterized shape (`"line"`, `"rect"`, `"ellipse"`) onto the
/// active layer with single-application alpha blending, optional mirror symmetry,
/// and selection-mask respect.
#[allow(clippy::too_many_arguments)]
pub fn shape_commit(
    app: &mut EditorApp,
    kind: &str,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    color: u32,
    filled: bool,
    mirror_x: bool,
    mirror_y: bool,
) {
    crate::selection::float_commit(app);
    let idx = app.core.doc.active_layer;
    let mask = app.selection.as_ref().map(|s| s.mask.clone());
    let Some(layer) = app.core.doc.layers.get_mut(idx) else {
        return;
    };
    let layer_id = layer.id;
    let (w, h) = (layer.width as i32, layer.height as i32);
    if w <= 0 || h <= 0 {
        return;
    }
    let base_pts = match kind {
        "line" => line_points(x0, y0, x1, y1),
        "rect" => rect_points(x0, y0, x1, y1, filled),
        "ellipse" => ellipse_points(x0, y0, x1, y1, filled),
        _ => return,
    };
    let mut covered = vec![0u8; (w * h) as usize];
    let r = radius.max(0);
    let r2 = (r * r) as u32;
    let valid_mask = mask.as_deref().filter(|m| m.len() == covered.len());

    for (bx, by) in base_pts {
        for (cx, cy) in mirror_points(bx, by, w, h, mirror_x, mirror_y) {
            let ymin = (cy - r).max(0);
            let ymax = (cy + r).min(h - 1);
            let xmin = (cx - r).max(0);
            let xmax = (cx + r).min(w - 1);
            for py in ymin..=ymax {
                let dy = py - cy;
                let row = py as usize * w as usize;
                for px in xmin..=xmax {
                    let dx = px - cx;
                    if (dx * dx + dy * dy) as u32 <= r2 {
                        let i = row + px as usize;
                        if valid_mask.map_or(true, |m| m[i] != 0) {
                            covered[i] = 1;
                        }
                    }
                }
            }
        }
    }

    let before = layer.pixels.clone();
    let buf_color = color_to_buffer(color);
    let a = (color >> 24) & 0xff;
    if a == 0 {
        return;
    }
    for (i, &on) in covered.iter().enumerate() {
        if on == 0 {
            continue;
        }
        layer.pixels[i] = if a == 255 {
            buf_color
        } else {
            straight_alpha_over(buf_color, layer.pixels[i])
        };
    }
    let Some(edit) = diff_rect_edit(idx as i32, layer.width, layer.height, &before, &layer.pixels) else {
        return;
    };
    app.undo.push_for_layer(layer_id, edit);
    app.core.doc.dirty = app.is_dirty();
}

/// Extracts up to `max_colors` unique opaque RGB colors (packed 0x00BBGGRR for frontend palette)
/// sorted by pixel frequency descending from the visible composite.
pub fn extract_palette_colors(app: &EditorApp, max_colors: usize) -> Vec<u32> {
    let doc = &app.core.doc;
    if doc.width == 0 || doc.height == 0 || max_colors == 0 {
        return Vec::new();
    }
    let layers = crate::selection::effective_layers(app);
    let (w, h) = (doc.width as usize, doc.height as usize);
    let mut fb = vec![0u32; w * h];
    composite_straight_rect(&layers, &mut fb, doc.width as i32, (0, 0, doc.width as i32, doc.height as i32));
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for px in fb {
        if (px >> 24) == 0 {
            continue;
        }
        let r = (px >> 16) & 0xff;
        let g = (px >> 8) & 0xff;
        let b = px & 0xff;
        let packed_bgr = (b << 16) | (g << 8) | r;
        *counts.entry(packed_bgr).or_insert(0) += 1;
    }
    let mut items: Vec<(u32, usize)> = counts.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.into_iter().take(max_colors).map(|(c, _)| c).collect()
}
