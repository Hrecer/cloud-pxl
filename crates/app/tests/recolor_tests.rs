use cloud_pxl_app::{
    edit::{begin_recolor, cancel_recolor, commit_recolor, update_recolor},
    layers::{self, LayerView},
    state::EditorApp,
};

const W: i32 = 2;
const H: i32 = 1;
const RED: u32 = 0xFFFF0000; // 0xAARRGGBB
const GREEN: u32 = 0xFF00FF00;
const BLUE: u32 = 0xFF0000FF;
const YELLOW: u32 = 0xFFFFFF00;

fn fill_layer(app: &mut EditorApp, index: usize, pixels: &[u32]) {
    let layer = &mut app.core.doc.layers[index];
    assert_eq!(layer.pixels.len(), pixels.len());
    layer.pixels.copy_from_slice(pixels);
}

fn current_views(app: &EditorApp) -> Vec<LayerView> {
    app.core
        .doc
        .layers
        .iter()
        .map(|l| LayerView {
            name: l.name.clone(),
            opacity: l.opacity,
            visible: l.visible,
            blendMode: l.blend_mode,
        })
        .collect()
}

fn new_two_layers() -> EditorApp {
    let mut app = EditorApp::new();
    app.core.new_document(W, H);
    layers::add_layer(&mut app);
    app.undo.clear();
    app
}

#[test]
fn recolor_across_layers_and_undo_redo() {
    let mut app = new_two_layers();
    fill_layer(&mut app, 0, &[RED, RED]);
    fill_layer(&mut app, 1, &[RED, RED]);

    begin_recolor(&mut app, 255, 0, 0);
    update_recolor(&mut app, 0, 255, 0);
    assert_eq!(app.core.doc.layers[0].pixels, vec![GREEN, GREEN]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![GREEN, GREEN]);

    commit_recolor(&mut app);
    assert!(app.undo.can_undo());
    assert!(app.undo.undo(&mut app.core.doc.layers));
    assert_eq!(app.core.doc.layers[0].pixels, vec![RED, RED]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![RED, RED]);
    assert!(app.undo.can_redo());
    assert!(app.undo.redo(&mut app.core.doc.layers));
    assert_eq!(app.core.doc.layers[0].pixels, vec![GREEN, GREEN]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![GREEN, GREEN]);
}

#[test]
fn recolor_reorder_maps_snapshots() {
    let mut app = new_two_layers();
    // Source color sits at a different position in each layer, so a missing
    // remap would write the new color onto the wrong (reordered) layer.
    fill_layer(&mut app, 0, &[RED, BLUE]);
    fill_layer(&mut app, 1, &[BLUE, RED]);

    begin_recolor(&mut app, 255, 0, 0);
    update_recolor(&mut app, 0, 255, 0);
    assert_eq!(app.core.doc.layers[0].pixels, vec![GREEN, BLUE]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![BLUE, GREEN]);

    let views = current_views(&app);
    layers::sync_layer_view(&mut app, &views, 0, &[1, 0]);
    // order[new] = old index: new layer0 = old layer1, new layer1 = old layer0.
    assert_eq!(app.core.doc.layers[0].pixels, vec![BLUE, GREEN]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![GREEN, BLUE]);

    update_recolor(&mut app, 255, 255, 0);
    assert_eq!(app.core.doc.layers[0].pixels, vec![BLUE, YELLOW]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![YELLOW, BLUE]);

    commit_recolor(&mut app);
    assert!(app.undo.undo(&mut app.core.doc.layers));
    assert_eq!(app.core.doc.layers[0].pixels, vec![BLUE, RED]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![RED, BLUE]);
}

#[test]
fn cancel_recolor_restores_only_touched_pixels() {
    let mut app = new_two_layers();
    fill_layer(&mut app, 0, &[RED, BLUE]);
    fill_layer(&mut app, 1, &[BLUE, BLUE]);

    begin_recolor(&mut app, 255, 0, 0);
    update_recolor(&mut app, 0, 255, 0);
    assert_eq!(app.core.doc.layers[0].pixels, vec![GREEN, BLUE]);

    // A paint made during the preview on a pixel the recolor never touched.
    app.core.doc.layers[0].pixels[1] = 0xFF123456;
    cancel_recolor(&mut app);
    assert!(app.recolor.is_none());
    assert_eq!(app.core.doc.layers[0].pixels, vec![RED, 0xFF123456]);
    assert_eq!(app.core.doc.layers[1].pixels, vec![BLUE, BLUE]);
    assert!(!app.undo.can_undo());
}

#[test]
fn structural_layer_change_cancels_recolor() {
    let mut app = EditorApp::new();
    app.core.new_document(W, H);
    fill_layer(&mut app, 0, &[RED, RED]);

    begin_recolor(&mut app, 255, 0, 0);
    update_recolor(&mut app, 0, 255, 0);
    assert_eq!(app.core.doc.layers[0].pixels, vec![GREEN, GREEN]);

    layers::add_layer(&mut app);
    assert!(app.recolor.is_none());
    // Cancelling restores the previewed pixels to the source color; later
    // update/commit calls are no-ops and no recolor undo entry is recorded.
    assert_eq!(app.core.doc.layers[0].pixels, vec![RED, RED]);
    update_recolor(&mut app, 0, 0, 255);
    commit_recolor(&mut app);
    assert_eq!(app.core.doc.layers[0].pixels, vec![RED, RED]);
    // add_layer itself is undoable; undoing it restores the single layer with no further undo.
    let mut active = app.core.doc.active_layer;
    assert!(app.undo.undo_doc(&mut app.core.doc.layers, &mut active));
    assert_eq!(app.core.doc.layers.len(), 1);
    assert_eq!(app.core.doc.layers[0].pixels, vec![RED, RED]);
    assert!(!app.undo.can_undo());
}

#[test]
fn recolor_back_to_source_creates_no_undo() {
    let mut app = EditorApp::new();
    app.core.new_document(W, H);
    fill_layer(&mut app, 0, &[RED, RED]);

    begin_recolor(&mut app, 255, 0, 0);
    update_recolor(&mut app, 0, 255, 0);
    update_recolor(&mut app, 255, 0, 0);
    assert_eq!(app.core.doc.layers[0].pixels, vec![RED, RED]);

    commit_recolor(&mut app);
    assert!(app.recolor.is_none());
    assert!(!app.undo.can_undo());
}
