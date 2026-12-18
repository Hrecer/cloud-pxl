/// Undo stack.
///
/// - SnapshotEdit: layer index, before/after dimensions (for resize edits),
///   rect, and before/after pixel data. Compound children are replayed
///   FORWARD for redo (after data) and in REVERSE for undo (before data), so
///   overlapping children restore the true original without smearing.
/// - push() clears the redo tail; the undo stack is capped at 128 entries and
///   drops the oldest beyond that.
/// - undo() pops the last edit, applies it with the "before" data, and moves
///   it to the redo stack; redo() pops it back and applies the "after" data.
use cloud_pxl_doc::Layer;

pub const UNDO_LIMIT: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SnapshotEdit {
    pub layer_index: i32,
    /// dimensions for whole-layer edits (after/before); used when `is_rect` is false
    pub w_after: u32,
    pub h_after: u32,
    pub w_before: u32,
    pub h_before: u32,
    /// true = rect region pixel edit; false = layer resize/replace
    pub is_rect: bool,
    pub rect: Rect,
    pub after_pixels: Vec<u32>,
    pub before_pixels: Vec<u32>,
    pub compound: Vec<SnapshotEdit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerMetaItem {
    pub id: u64,
    pub name: String,
    pub opacity: u8,
    pub visible: bool,
    pub blend_mode: u32,
}

/// Computes a minimal bounding-box `SnapshotEdit` covering all differing pixels
/// between `before` and `after` (or `None` if identical).
pub fn diff_rect_edit(
    layer_index: i32,
    w: u32,
    h: u32,
    before: &[u32],
    after: &[u32],
) -> Option<SnapshotEdit> {
    if w == 0 || h == 0 || before.len() != after.len() || before.len() != (w as usize) * (h as usize) {
        return None;
    }
    let wi = w as i32;
    let mut min_x = wi;
    let mut min_y = h as i32;
    let mut max_x = -1i32;
    let mut max_y = -1i32;
    for (i, (b, a)) in before.iter().zip(after.iter()).enumerate() {
        if b != a {
            let px = i as i32 % wi;
            let py = i as i32 / wi;
            min_x = min_x.min(px);
            min_y = min_y.min(py);
            max_x = max_x.max(px);
            max_y = max_y.max(py);
        }
    }
    if max_x < min_x || max_y < min_y {
        return None;
    }
    let rect = Rect {
        x: min_x as u32,
        y: min_y as u32,
        w: (max_x - min_x + 1) as u32,
        h: (max_y - min_y + 1) as u32,
    };
    let cap = (rect.w * rect.h) as usize;
    let mut before_rect = Vec::with_capacity(cap);
    let mut after_rect = Vec::with_capacity(cap);
    for row in rect.y..rect.y + rect.h {
        let start = (row * w + rect.x) as usize;
        let end = start + rect.w as usize;
        before_rect.extend_from_slice(&before[start..end]);
        after_rect.extend_from_slice(&after[start..end]);
    }
    Some(SnapshotEdit {
        layer_index,
        w_after: w,
        h_after: h,
        w_before: w,
        h_before: h,
        is_rect: true,
        rect,
        after_pixels: after_rect,
        before_pixels: before_rect,
        compound: Vec::new(),
    })
}

#[derive(Clone, Debug)]
enum UndoEntry {
    Pixels {
        layer_id: Option<u64>,
        edit: SnapshotEdit,
        compound: Vec<UndoEntry>,
    },
    LayerInsert {
        index: usize,
        layer: Layer,
        prev_active: usize,
        next_active: usize,
    },
    LayerRemove {
        index: usize,
        layer: Layer,
        prev_active: usize,
        next_active: usize,
    },
    LayerMetaSnapshot {
        before_meta: Vec<LayerMetaItem>,
        before_active: usize,
        after_meta: Vec<LayerMetaItem>,
        after_active: usize,
    },
    DocSnapshot {
        before_w: u32,
        before_h: u32,
        before_layers: Vec<Layer>,
        before_active: usize,
        after_w: u32,
        after_h: u32,
        after_layers: Vec<Layer>,
        after_active: usize,
    },
}

#[derive(Default)]
pub struct UndoStack {
    undo: Vec<UndoEntry>,
    redo: Vec<UndoEntry>,
}

impl UndoStack {
    pub fn new() -> Self {
        Self::default()
    }

    fn push_entry(&mut self, entry: UndoEntry) {
        self.redo.clear();
        self.undo.push(entry);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    pub fn push(&mut self, edit: SnapshotEdit) {
        self.push_entry(UndoEntry::Pixels {
            layer_id: None,
            edit,
            compound: Vec::new(),
        });
    }

    /// Push a single-layer edit bound to a stable `layer_id` so subsequent
    /// layer additions, deletions, and reorders never mis-target history.
    pub fn push_for_layer(&mut self, layer_id: u64, edit: SnapshotEdit) {
        self.push_entry(UndoEntry::Pixels {
            layer_id: Some(layer_id),
            edit,
            compound: Vec::new(),
        });
    }

    /// Push a multi-layer compound edit where each sub-edit targets its own `layer_id`.
    pub fn push_compound_for_layers(&mut self, items: Vec<(u64, SnapshotEdit)>) {
        if items.is_empty() {
            return;
        }
        let compound = items
            .into_iter()
            .map(|(layer_id, edit)| UndoEntry::Pixels {
                layer_id: Some(layer_id),
                edit,
                compound: Vec::new(),
            })
            .collect();
        self.push_entry(UndoEntry::Pixels {
            layer_id: None,
            edit: SnapshotEdit::default(),
            compound,
        });
    }

    pub fn push_layer_insert(
        &mut self,
        index: usize,
        layer: Layer,
        prev_active: usize,
        next_active: usize,
    ) {
        self.push_entry(UndoEntry::LayerInsert {
            index,
            layer,
            prev_active,
            next_active,
        });
    }

    pub fn push_layer_remove(
        &mut self,
        index: usize,
        layer: Layer,
        prev_active: usize,
        next_active: usize,
    ) {
        self.push_entry(UndoEntry::LayerRemove {
            index,
            layer,
            prev_active,
            next_active,
        });
    }

    pub fn push_layer_meta(
        &mut self,
        before_meta: Vec<LayerMetaItem>,
        before_active: usize,
        after_meta: Vec<LayerMetaItem>,
        after_active: usize,
    ) {
        if before_meta == after_meta && before_active == after_active {
            return;
        }
        self.push_entry(UndoEntry::LayerMetaSnapshot {
            before_meta,
            before_active,
            after_meta,
            after_active,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_doc_snapshot(
        &mut self,
        before_w: u32,
        before_h: u32,
        before_layers: Vec<Layer>,
        before_active: usize,
        after_w: u32,
        after_h: u32,
        after_layers: Vec<Layer>,
        after_active: usize,
    ) {
        self.push_entry(UndoEntry::DocSnapshot {
            before_w,
            before_h,
            before_layers,
            before_active,
            after_w,
            after_h,
            after_layers,
            after_active,
        });
    }

    pub fn undo(&mut self, layers: &mut [Layer]) -> bool {
        let Some(entry) = self.undo.pop() else {
            return false;
        };
        apply_entry_slice(layers, &entry, false);
        self.redo.push(entry);
        true
    }

    pub fn redo(&mut self, layers: &mut [Layer]) -> bool {
        let Some(entry) = self.redo.pop() else {
            return false;
        };
        apply_entry_slice(layers, &entry, true);
        self.undo.push(entry);
        true
    }

    /// Full document undo supporting pixel edits, layer add/delete, metadata/order, and doc snapshots.
    pub fn undo_doc(&mut self, layers: &mut Vec<Layer>, active_layer: &mut usize) -> bool {
        let mut w = layers.first().map_or(0, |l| l.width);
        let mut h = layers.first().map_or(0, |l| l.height);
        self.undo_full(&mut w, &mut h, layers, active_layer)
    }

    /// Full document redo supporting pixel edits, layer add/delete, metadata/order, and doc snapshots.
    pub fn redo_doc(&mut self, layers: &mut Vec<Layer>, active_layer: &mut usize) -> bool {
        let mut w = layers.first().map_or(0, |l| l.width);
        let mut h = layers.first().map_or(0, |l| l.height);
        self.redo_full(&mut w, &mut h, layers, active_layer)
    }

    pub fn undo_full(
        &mut self,
        width: &mut u32,
        height: &mut u32,
        layers: &mut Vec<Layer>,
        active_layer: &mut usize,
    ) -> bool {
        let Some(entry) = self.undo.pop() else {
            return false;
        };
        apply_entry_doc(width, height, layers, active_layer, &entry, false);
        self.redo.push(entry);
        true
    }

    pub fn redo_full(
        &mut self,
        width: &mut u32,
        height: &mut u32,
        layers: &mut Vec<Layer>,
        active_layer: &mut usize,
    ) -> bool {
        let Some(entry) = self.redo.pop() else {
            return false;
        };
        apply_entry_doc(width, height, layers, active_layer, &entry, true);
        self.undo.push(entry);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Rewrites `layer_index` fields across the whole history when two layers
    /// are reordered.
    pub fn swap_layer_indices(&mut self, a: i32, b: i32) {
        if a == b {
            return;
        }
        for entry in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            swap_indices_in_entry(entry, a, b);
        }
    }

    /// Remaps every stored `layer_index` through `old -> new` (the permutation
    /// applied to the layer vector). Used when the frontend reorders layers via
    /// `sync_layer_view`; compound children are remapped too.
    pub fn remap_layer_indices(&mut self, old_to_new: &[usize]) {
        for entry in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            remap_indices_in_entry(entry, old_to_new);
        }
    }
}

fn remap_indices_in_entry(entry: &mut UndoEntry, old_to_new: &[usize]) {
    if let UndoEntry::Pixels { edit, compound, .. } = entry {
        remap_indices_in(edit, old_to_new);
        for sub in compound.iter_mut() {
            remap_indices_in_entry(sub, old_to_new);
        }
    }
}

fn swap_indices_in_entry(entry: &mut UndoEntry, a: i32, b: i32) {
    if let UndoEntry::Pixels { edit, compound, .. } = entry {
        swap_indices_in(edit, a, b);
        for sub in compound.iter_mut() {
            swap_indices_in_entry(sub, a, b);
        }
    }
}

fn remap_indices_in(edit: &mut SnapshotEdit, old_to_new: &[usize]) {
    let idx = edit.layer_index;
    if idx >= 0 && (idx as usize) < old_to_new.len() {
        edit.layer_index = old_to_new[idx as usize] as i32;
    }
    for sub in edit.compound.iter_mut() {
        remap_indices_in(sub, old_to_new);
    }
}

fn swap_indices_in(edit: &mut SnapshotEdit, a: i32, b: i32) {
    if edit.layer_index == a {
        edit.layer_index = b;
    } else if edit.layer_index == b {
        edit.layer_index = a;
    }
    for sub in edit.compound.iter_mut() {
        swap_indices_in(sub, a, b);
    }
}

fn resolve_target_layer<'a>(
    layers: &'a mut [Layer],
    layer_id: Option<u64>,
    fallback_index: i32,
) -> Option<&'a mut Layer> {
    if let Some(id) = layer_id {
        layers.iter_mut().find(|l| l.id == id)
    } else {
        layers.get_mut(fallback_index as usize)
    }
}

fn apply_entry_slice(layers: &mut [Layer], entry: &UndoEntry, redo: bool) {
    if let UndoEntry::Pixels {
        layer_id,
        edit,
        compound,
    } = entry
    {
        if !compound.is_empty() {
            if redo {
                for sub in compound {
                    apply_entry_slice(layers, sub, true);
                }
            } else {
                for sub in compound.iter().rev() {
                    apply_entry_slice(layers, sub, false);
                }
            }
            return;
        }
        apply_edit_with_id(layers, *layer_id, edit, redo);
    }
}

fn apply_entry_doc(
    width: &mut u32,
    height: &mut u32,
    layers: &mut Vec<Layer>,
    active_layer: &mut usize,
    entry: &UndoEntry,
    redo: bool,
) {
    match entry {
        UndoEntry::Pixels { .. } => apply_entry_slice(layers, entry, redo),
        UndoEntry::LayerInsert {
            index,
            layer,
            prev_active,
            next_active,
        } => {
            if redo {
                let at = (*index).min(layers.len());
                layers.insert(at, layer.clone());
                *active_layer = (*next_active).min(layers.len().saturating_sub(1));
            } else {
                if let Some(pos) = layers.iter().position(|l| l.id == layer.id) {
                    layers.remove(pos);
                } else if *index < layers.len() && layers.len() > 1 {
                    layers.remove(*index);
                }
                *active_layer = (*prev_active).min(layers.len().saturating_sub(1));
            }
        }
        UndoEntry::LayerRemove {
            index,
            layer,
            prev_active,
            next_active,
        } => {
            if redo {
                if let Some(pos) = layers.iter().position(|l| l.id == layer.id) {
                    layers.remove(pos);
                } else if *index < layers.len() && layers.len() > 1 {
                    layers.remove(*index);
                }
                *active_layer = (*next_active).min(layers.len().saturating_sub(1));
            } else {
                let at = (*index).min(layers.len());
                layers.insert(at, layer.clone());
                *active_layer = (*prev_active).min(layers.len().saturating_sub(1));
            }
        }
        UndoEntry::LayerMetaSnapshot {
            before_meta,
            before_active,
            after_meta,
            after_active,
        } => {
            let (meta_list, target_active) = if redo {
                (after_meta, *after_active)
            } else {
                (before_meta, *before_active)
            };
            let existing = std::mem::take(layers);
            let mut by_id: Vec<(u64, Layer)> = existing.into_iter().map(|l| (l.id, l)).collect();
            let mut reordered = Vec::with_capacity(meta_list.len());
            for m in meta_list {
                if let Some(pos) = by_id.iter().position(|(id, _)| *id == m.id) {
                    let (_, mut layer) = by_id.remove(pos);
                    layer.name = m.name.clone();
                    layer.opacity = m.opacity;
                    layer.visible = m.visible;
                    layer.blend_mode = m.blend_mode;
                    reordered.push(layer);
                }
            }
            for (_, rem) in by_id {
                reordered.push(rem);
            }
            *layers = reordered;
            *active_layer = target_active.min(layers.len().saturating_sub(1));
        }
        UndoEntry::DocSnapshot {
            before_w,
            before_h,
            before_layers,
            before_active,
            after_w,
            after_h,
            after_layers,
            after_active,
        } => {
            if redo {
                *width = *after_w;
                *height = *after_h;
                *layers = after_layers.clone();
                *active_layer = (*after_active).min(layers.len().saturating_sub(1));
            } else {
                *width = *before_w;
                *height = *before_h;
                *layers = before_layers.clone();
                *active_layer = (*before_active).min(layers.len().saturating_sub(1));
            }
        }
    }
}

fn apply_edit_with_id(layers: &mut [Layer], layer_id: Option<u64>, edit: &SnapshotEdit, redo: bool) {
    if !edit.compound.is_empty() {
        // Redo replays the children forward (each child's `after` already
        // contains the effect of the earlier children). Undo must walk the
        // children in REVERSE: each child's `before` only records the state
        // right before that child, so overlapping children have to be
        // restored earliest-last to recover the original pixels.
        if redo {
            for sub in &edit.compound {
                apply_edit_with_id(layers, layer_id, sub, true);
            }
        } else {
            for sub in edit.compound.iter().rev() {
                apply_edit_with_id(layers, layer_id, sub, false);
            }
        }
        return;
    }
    let Some(layer) = resolve_target_layer(layers, layer_id, edit.layer_index) else {
        return;
    };
    if edit.is_rect {
        let (w, h) = (edit.rect.w as usize, edit.rect.h as usize);
        let lw = layer.width as usize;
        let lh = layer.height as usize;
        let data = if redo { &edit.after_pixels } else { &edit.before_pixels };
        // Guard the full rect (not just its total area) so an edit that no
        // longer fits the layer can never index past a row into the buffer.
        if w == 0
            || h == 0
            || edit.rect.x as usize + w > lw
            || edit.rect.y as usize + h > lh
            || data.len() < w * h
        {
            return;
        }
        for row in 0..h {
            let dst = (edit.rect.y as usize + row) * lw + edit.rect.x as usize;
            let src = row * w;
            layer.pixels[dst..dst + w].copy_from_slice(&data[src..src + w]);
        }
    } else {
        let (nw, nh, data) = if redo {
            (edit.w_after, edit.h_after, &edit.after_pixels)
        } else {
            (edit.w_before, edit.h_before, &edit.before_pixels)
        };
        layer.width = nw;
        layer.height = nh;
        if layer.pixels.as_slice() != data.as_slice() {
            layer.pixels.clear();
            layer.pixels.extend_from_slice(data);
        }
    }
}
