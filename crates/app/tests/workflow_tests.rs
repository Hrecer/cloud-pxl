use cloud_pxl_app::{
    edit::{fill_at, stroke_begin, stroke_end, stroke_stamp},
    layers::{self, LayerView},
    selection::{
        copy_selection, effective_layers, float_begin, float_cancel, float_commit, float_move,
        paste, select_rect,
    },
    state::{pack_color, EditorApp},
};

#[test]
fn add_and_delete_layer_are_undoable_and_preserve_paint_history() {
    let mut app = EditorApp::new();
    app.core.new_document(4, 4);
    app.mark_saved();

    let red = pack_color(255, 0, 0, 255);
    let blue = pack_color(0, 0, 255, 255);

    // Paint on layer 0
    stroke_begin(&mut app);
    stroke_stamp(&mut app, 0, 0, 0, red, false);
    stroke_end(&mut app);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0xFFFF0000);

    // Add layer 1 and paint on it
    layers::add_layer(&mut app);
    assert_eq!(app.core.doc.layers.len(), 2);
    assert_eq!(app.core.doc.active_layer, 1);

    stroke_begin(&mut app);
    stroke_stamp(&mut app, 1, 0, 0, blue, false);
    stroke_end(&mut app);
    assert_eq!(app.core.doc.layers[1].pixels[1], 0xFF0000FF);

    // Reorder layers so layer 1 moves to index 0
    let views: Vec<LayerView> = app
        .core
        .doc
        .layers
        .iter()
        .rev()
        .map(|l| LayerView {
            name: l.name.clone(),
            opacity: l.opacity,
            visible: l.visible,
            blendMode: l.blend_mode,
        })
        .collect();
    layers::sync_layer_view(&mut app, &views, 0, &[1, 0]);
    assert_eq!(app.core.doc.layers[0].pixels[1], 0xFF0000FF);

    // Delete layer 0 (the blue layer), then undo delete -> restored!
    layers::delete_layer(&mut app, 0);
    assert_eq!(app.core.doc.layers.len(), 1);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0xFFFF0000);

    let mut active = app.core.doc.active_layer;
    assert!(app.undo.undo_doc(&mut app.core.doc.layers, &mut active));
    app.core.doc.active_layer = active;
    assert_eq!(app.core.doc.layers.len(), 2);
    assert_eq!(app.core.doc.layers[0].pixels[1], 0xFF0000FF);

    // Undo blue stroke
    assert!(app.undo.undo_doc(&mut app.core.doc.layers, &mut active));
    assert_eq!(app.core.doc.layers[0].pixels[1], 0);

    // Undo add_layer -> back to 1 layer (the red one)
    assert!(app.undo.undo_doc(&mut app.core.doc.layers, &mut active));
    assert_eq!(app.core.doc.layers.len(), 1);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0xFFFF0000);

    // Undo red stroke -> completely clean!
    assert!(app.undo.undo_doc(&mut app.core.doc.layers, &mut active));
    assert_eq!(app.core.doc.layers[0].pixels[0], 0);
    assert!(!app.is_dirty());
}

#[test]
fn cpxl_project_roundtrip_preserves_layers_and_metadata() {
    let mut app = EditorApp::new();
    app.core.new_document(4, 3);
    let red = pack_color(255, 0, 0, 255);
    let green = pack_color(0, 255, 0, 128);
    stroke_begin(&mut app);
    stroke_stamp(&mut app, 1, 1, 0, red, false);
    stroke_end(&mut app);

    layers::add_layer(&mut app);
    let views = vec![
        LayerView {
            name: "底图".into(),
            opacity: 200,
            visible: true,
            blendMode: 0,
        },
        LayerView {
            name: "高光".into(),
            opacity: 120,
            visible: false,
            blendMode: 2,
        },
    ];
    layers::sync_layer_view(&mut app, &views, 1, &[0, 1]);
    fill_at(&mut app, 0, 0, green);

    let tmp = std::env::temp_dir().join(format!("cloud_pxl_test_{}.cpxl", std::process::id()));
    let path_str = tmp.to_str().unwrap().to_string();
    app.core.save_result(&path_str).expect("save .cpxl should succeed");
    assert!(!app.core.doc.dirty);

    let mut app2 = EditorApp::new();
    assert!(app2.core.load(&path_str));
    let _ = std::fs::remove_file(&tmp);

    assert_eq!(app2.core.doc.width, 4);
    assert_eq!(app2.core.doc.height, 3);
    assert_eq!(app2.core.doc.active_layer, 1);
    assert_eq!(app2.core.doc.layers.len(), 2);
    assert_eq!(app2.core.doc.layers[0].name, "底图");
    assert_eq!(app2.core.doc.layers[0].opacity, 200);
    assert!(app2.core.doc.layers[0].visible);
    assert_eq!(app2.core.doc.layers[0].blend_mode, 0);
    assert_eq!(app2.core.doc.layers[0].pixels[4 + 1], 0xFFFF0000);

    assert_eq!(app2.core.doc.layers[1].name, "高光");
    assert_eq!(app2.core.doc.layers[1].opacity, 120);
    assert!(!app2.core.doc.layers[1].visible);
    assert_eq!(app2.core.doc.layers[1].blend_mode, 2);
    assert_eq!(app2.core.doc.layers[1].pixels[0], 0x8000FF00);
}

#[test]
fn brush_and_fill_respect_active_selection_mask() {
    let mut app = EditorApp::new();
    app.core.new_document(4, 4);
    select_rect(&mut app, 1, 1, 2, 2);

    let red = pack_color(255, 0, 0, 255);
    stroke_begin(&mut app);
    stroke_stamp(&mut app, 1, 1, 2, red, false);
    stroke_end(&mut app);

    // Inside selection (1,1) painted; outside selection (0,0) untouched!
    assert_eq!(app.core.doc.layers[0].pixels[1 * 4 + 1], 0xFFFF0000);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0);

    // Fill outside selection should do nothing; inside selection fills only masked pixels
    let blue = pack_color(0, 0, 255, 255);
    fill_at(&mut app, 0, 0, blue);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0);

    fill_at(&mut app, 2, 2, blue);
    assert_eq!(app.core.doc.layers[0].pixels[2 * 4 + 2], 0xFF0000FF);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0);
}

#[test]
fn floating_selection_move_cancel_and_commit() {
    let mut app = EditorApp::new();
    app.core.new_document(4, 4);
    let red = pack_color(255, 0, 0, 255);
    stroke_begin(&mut app);
    stroke_stamp(&mut app, 0, 0, 0, red, false);
    stroke_end(&mut app);
    app.undo.clear();
    app.mark_saved();

    select_rect(&mut app, 0, 0, 0, 0);
    assert!(float_begin(&mut app));
    // Drag off-canvas and back: pixels must not be lost!
    float_move(&mut app, -1, 0);
    assert_eq!(effective_layers(&app)[0].pixels[0], 0);
    float_move(&mut app, 2, 1);
    assert_eq!(effective_layers(&app)[0].pixels[1 * 4 + 2], 0xFFFF0000);

    // Cancel restores origin without dirty or undo
    float_cancel(&mut app);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0xFFFF0000);
    assert!(!app.undo.can_undo());

    // Begin again, move, and commit as single undoable step
    assert!(float_begin(&mut app));
    float_move(&mut app, 2, 1);
    float_commit(&mut app);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0);
    assert_eq!(app.core.doc.layers[0].pixels[1 * 4 + 2], 0xFFFF0000);
    assert!(app.undo.can_undo());

    // Paste preserves semi-transparent alpha
    select_rect(&mut app, 2, 1, 2, 1);
    app.core.doc.layers[0].pixels[1 * 4 + 2] = 0x80FF0000;
    assert!(copy_selection(&mut app));
    assert!(paste(&mut app, 0, 0));
    float_commit(&mut app);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0x80FF0000);
}

#[test]
fn shape_commit_and_mirror_symmetry_respect_mask_and_undo() {
    use cloud_pxl_app::edit::{extract_palette_colors, shape_commit, stroke_stamp_sym};
    let mut app = EditorApp::new();
    app.core.new_document(5, 5);
    let red = pack_color(255, 0, 0, 255);
    let blue = pack_color(0, 0, 255, 128);

    // Mirrored brush stroke on (0, 0) paints all 4 corners on 5x5
    stroke_begin(&mut app);
    stroke_stamp_sym(&mut app, 0, 0, 0, red, false, true, true);
    stroke_end(&mut app);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0xFFFF0000);
    assert_eq!(app.core.doc.layers[0].pixels[4], 0xFFFF0000);
    assert_eq!(app.core.doc.layers[0].pixels[4 * 5], 0xFFFF0000);
    assert_eq!(app.core.doc.layers[0].pixels[4 * 5 + 4], 0xFFFF0000);

    // Semi-transparent shape commit on transparent pixels keeps alpha=128 without double-darkening
    shape_commit(&mut app, "line", 1, 2, 3, 2, 0, blue, false, false, false);
    assert_eq!(app.core.doc.layers[0].pixels[2 * 5 + 1], 0x800000FF);
    assert_eq!(app.core.doc.layers[0].pixels[2 * 5 + 2], 0x800000FF);
    assert_eq!(app.core.doc.layers[0].pixels[2 * 5 + 3], 0x800000FF);

    let extracted = extract_palette_colors(&app, 90);
    assert_eq!(extracted.len(), 2);
}

#[test]
fn duplicate_merge_down_meta_undo_and_canvas_transforms() {
    use cloud_pxl_app::layers::{
        crop_to_selection, duplicate_layer, merge_down_layer, meta_begin, meta_commit,
        resize_canvas, sync_layer_view_opt, transform_canvas,
    };
    let mut app = EditorApp::new();
    app.core.new_document(4, 4);
    let red = pack_color(255, 0, 0, 255);
    let green = pack_color(0, 255, 0, 255);

    stroke_begin(&mut app);
    stroke_stamp(&mut app, 0, 0, 0, red, false);
    stroke_end(&mut app);

    duplicate_layer(&mut app, 0, Some("Copy"));
    assert_eq!(app.core.doc.layers.len(), 2);
    assert_eq!(app.core.doc.layers[1].pixels[0], 0xFFFF0000);

    stroke_begin(&mut app);
    stroke_stamp(&mut app, 1, 0, 0, green, false);
    stroke_end(&mut app);

    // Meta checkpoint undo
    meta_begin(&mut app);
    let views = vec![
        LayerView {
            name: "Bottom".into(),
            opacity: 255,
            visible: true,
            blendMode: 0,
        },
        LayerView {
            name: "Top".into(),
            opacity: 200,
            visible: true,
            blendMode: 0,
        },
    ];
    sync_layer_view_opt(&mut app, &views, 1, &[0, 1], false);
    meta_commit(&mut app);
    assert_eq!(app.core.doc.layers[1].opacity, 200);

    let mut w = app.core.doc.width;
    let mut h = app.core.doc.height;
    let mut active = app.core.doc.active_layer;
    assert!(app.undo.undo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active));
    assert_eq!(app.core.doc.layers[1].opacity, 255);
    assert!(app.undo.redo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active));
    assert_eq!(app.core.doc.layers[1].opacity, 200);

    // Merge down combines top onto bottom and is undoable
    merge_down_layer(&mut app, 1);
    assert_eq!(app.core.doc.layers.len(), 1);
    assert_eq!(app.core.doc.layers[0].pixels[0], 0xFFFF0000);
    assert_eq!(app.core.doc.layers[0].pixels[1], 0xC800FF00);

    // Resize canvas + crop + rotate + undo
    resize_canvas(&mut app, 6, 4, -1, -1);
    assert_eq!((app.core.doc.width, app.core.doc.height), (6, 4));
    assert_eq!(app.core.doc.layers[0].pixels[0], 0xFFFF0000);

    transform_canvas(&mut app, "rotate_cw");
    assert_eq!((app.core.doc.width, app.core.doc.height), (4, 6));
    assert_eq!(app.core.doc.layers[0].pixels[3], 0xFFFF0000);

    select_rect(&mut app, 2, 0, 3, 1);
    assert!(crop_to_selection(&mut app));
    assert_eq!((app.core.doc.width, app.core.doc.height), (2, 2));
    assert_eq!(app.core.doc.layers[0].pixels[1], 0xFFFF0000);

    // Undo crop -> 4x6, undo rotate -> 6x4, undo resize -> 4x4, undo merge -> 2 layers
    w = app.core.doc.width;
    h = app.core.doc.height;
    active = app.core.doc.active_layer;
    assert!(app.undo.undo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active));
    assert_eq!((w, h), (4, 6));
    assert!(app.undo.undo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active));
    assert_eq!((w, h), (6, 4));
    assert!(app.undo.undo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active));
    assert_eq!((w, h), (4, 4));
    assert!(app.undo.undo_full(&mut w, &mut h, &mut app.core.doc.layers, &mut active));
    assert_eq!(app.core.doc.layers.len(), 2);
}
