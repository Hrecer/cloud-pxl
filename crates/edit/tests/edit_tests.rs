use cloud_pxl_doc::Layer;
use cloud_pxl_edit::{color_to_buffer, flood_fill, stamp_brush, Rect, SnapshotEdit, UndoStack, UNDO_LIMIT};

fn grid(w: i32, h: i32) -> Vec<u32> {
    // layout 0xAARRGGBB: 0xFF000000 = opaque black, 0 = transparent
    vec![0xFF000000; (w * h) as usize]
}

const RED: u32 = 0xFF0000FF; // Color 0xAABBGGRR: R=ff -> buffer 0xFFFF0000
const GREEN: u32 = 0xFF00FF00; // -> buffer green

#[test]
fn flood_fill_fills_enclosed_region() {
    // 5x3, a wall of green at x=2
    let mut px = grid(5, 3);
    for y in 0..3i32 {
        px[(y * 5 + 2) as usize] = 0xFF00FF00;
    }
    flood_fill(&mut px, 5, 3, 0, 0, RED);
    // left of wall red, wall untouched, right side untouched (not connected)
    for y in 0..3i32 {
        assert_eq!(px[(y * 5) as usize], color_to_buffer(RED));
        assert_eq!(px[(y * 5 + 1) as usize], color_to_buffer(RED));
        assert_eq!(px[(y * 5 + 2) as usize], 0xFF00FF00);
        assert_eq!(px[(y * 5 + 3) as usize], 0xFF000000);
    }
}

#[test]
fn flood_fill_early_returns() {
    let mut px = grid(4, 4);
    let before = px.clone();
    // same color early return
    flood_fill(&mut px, 4, 4, 0, 0, buffer_color(0xFF000000));
    assert_eq!(px, before);
    // out of bounds
    flood_fill(&mut px, 4, 4, 4, 0, RED);
    flood_fill(&mut px, 4, 4, 0, 4, RED);
    flood_fill(&mut px, 4, 4, -1, 0, RED);
    flood_fill(&mut px, 4, 4, 0, -1, RED);
    assert_eq!(px, before);
}

fn buffer_color(packed: u32) -> u32 {
    // helper: buffer layout -> Color layout -> back; here we need the inverse of color_to_buffer
    color_to_buffer(packed)
}

#[test]
fn flood_fill_flag_behavior_on_repeated_rows() {
    // Two transparent rows separated by an opaque row: filling the top row
    // must not leak into the bottom row through the up/down flags.
    let mut px = grid(3, 5);
    for i in 0..3 {
        px[i] = 0; // row 0 transparent
    }
    for i in 6..9 {
        px[i] = 0; // row 2 transparent
    }
    flood_fill(&mut px, 3, 5, 0, 0, RED);
    for i in 0..3 {
        assert_eq!(px[i], color_to_buffer(RED));
    }
    // row 1 is the opaque wall, untouched
    for i in 3..6 {
        assert_eq!(px[i], 0xFF000000);
    }
    // row 2 was transparent but not connected to the seed
    for i in 6..9 {
        assert_eq!(px[i], 0);
    }
}

#[test]
fn flood_fill_seed_scan_extends_left() {
    // Seeding at x=2 must extend the span to x=0.
    let mut px = grid(4, 2);
    for i in 0..4 {
        px[i] = 0;
    }
    flood_fill(&mut px, 4, 2, 2, 0, RED);
    for i in 0..4 {
        assert_eq!(px[i], color_to_buffer(RED));
    }
}

#[test]
fn stamp_brush_opaque_writes_exact_color() {
    let mut px = grid(9, 9);
    stamp_brush(&mut px, 9, 9, 4, 4, 2, RED, false);
    assert_eq!(px[(4 * 9 + 4) as usize], 0xFFFF0000); // buffer red
    // corner of bounding box outside circle stays black
    assert_eq!(px[0], 0xFF000000);
    // (2,4): dx=2, dy=0 -> on circle edge (r2=4) included
    assert_eq!(px[(4 * 9 + 2) as usize], 0xFFFF0000);
    // (1,4): dx=3 > r excluded
    assert_eq!(px[(4 * 9 + 1) as usize], 0xFF000000);
}

#[test]
fn stamp_brush_blends_and_preserves_alpha() {
    let mut px = vec![0x00000000u32; 1]; // transparent destination
    // alpha-128 red (Color 0x800000FF) over transparent preserves transparency
    stamp_brush(&mut px, 1, 1, 0, 0, 0, 0x800000FF, false);
    assert_eq!(px[0], 0x80FF0000);
    // second stamp: straight-alpha over increases opacity while keeping red pure
    stamp_brush(&mut px, 1, 1, 0, 0, 0, 0x800000FF, false);
    let a = px[0] >> 24;
    assert!(a > 128 && a < 255, "expected combined semi-transparent alpha, got {a}");
    assert_eq!((px[0] >> 16) & 0xff, 255);
}

#[test]
fn shape_rasterizers_produce_expected_pixels() {
    use cloud_pxl_edit::{ellipse_points, line_points, rect_points};
    let line = line_points(0, 0, 3, 3);
    assert_eq!(line, vec![(0, 0), (1, 1), (2, 2), (3, 3)]);
    let rect_outline = rect_points(0, 0, 2, 2, false);
    assert_eq!(rect_outline.len(), 8);
    let rect_filled = rect_points(0, 0, 2, 2, true);
    assert_eq!(rect_filled.len(), 9);
    let ell = ellipse_points(0, 0, 4, 4, false);
    assert!(ell.contains(&(2, 0)) && ell.contains(&(2, 4)) && ell.contains(&(0, 2)) && ell.contains(&(4, 2)));
    assert!(!ell.contains(&(2, 2)));
    let ell_fill = ellipse_points(0, 0, 4, 4, true);
    assert!(ell_fill.contains(&(2, 2)));
}

#[test]
fn stamp_brush_erase_writes_zero() {
    let mut px = grid(9, 9);
    stamp_brush(&mut px, 9, 9, 4, 4, 1, RED, true);
    assert_eq!(px[(4 * 9 + 4) as usize], 0);
    assert_eq!(px[(4 * 9 + 3) as usize], 0);
    assert_eq!(px[0], 0xFF000000);
}

#[test]
fn stamp_brush_clips_at_edges() {
    let mut px = grid(4, 4);
    stamp_brush(&mut px, 4, 4, 0, 0, 2, GREEN, false);
    // center painted; nothing panics outside bounds
    assert_eq!(px[0], 0xFF00FF00);
}

#[test]
fn undo_stack_rect_edit_roundtrip() {
    let mut layers = vec![cloud_pxl_doc::Layer::new(4, 4, "L".into())];
    let mut stack = UndoStack::new();

    let before = layers[0].pixels.clone();
    let mut after = before.clone();
    for i in 0..4 {
        after[i] = 0xFFFF0000;
    }
    layers[0].pixels.copy_from_slice(&after);
    stack.push(SnapshotEdit {
        layer_index: 0,
        is_rect: true,
        rect: Rect { x: 0, y: 0, w: 4, h: 1 },
        before_pixels: before,
        after_pixels: after,
        ..Default::default()
    });

    assert!(stack.can_undo());
    assert!(stack.undo(&mut layers));
    assert_eq!(layers[0].pixels[0], 0);
    assert!(stack.can_redo());
    assert!(stack.redo(&mut layers));
    assert_eq!(layers[0].pixels[0], 0xFFFF0000);
}

#[test]
fn undo_stack_resize_edit() {
    let mut layers = vec![cloud_pxl_doc::Layer::new(2, 2, "L".into())];
    let mut stack = UndoStack::new();
    let before = layers[0].pixels.clone();
    let after = vec![1u32, 2, 3, 4, 5, 6, 7, 8, 9];
    layers[0].width = 3;
    layers[0].height = 3;
    layers[0].pixels = after.clone();
    stack.push(SnapshotEdit {
        layer_index: 0,
        is_rect: false,
        w_before: 2,
        h_before: 2,
        w_after: 3,
        h_after: 3,
        before_pixels: before,
        after_pixels: after,
        ..Default::default()
    });
    assert!(stack.undo(&mut layers));
    assert_eq!((layers[0].width, layers[0].height), (2, 2));
    assert_eq!(layers[0].pixels.len(), 4);
    assert!(stack.redo(&mut layers));
    assert_eq!((layers[0].width, layers[0].height), (3, 3));
    assert_eq!(layers[0].pixels.len(), 9);
}

#[test]
fn undo_stack_compound_recursion() {
    let mut layers = vec![cloud_pxl_doc::Layer::new(4, 4, "L".into()), cloud_pxl_doc::Layer::new(4, 4, "L".into())];
    let mut stack = UndoStack::new();
    let mk = |idx: i32, val: u32| SnapshotEdit {
        layer_index: idx,
        is_rect: true,
        rect: Rect { x: 0, y: 0, w: 1, h: 1 },
        before_pixels: vec![0],
        after_pixels: vec![val],
        ..Default::default()
    };
    stack.push(SnapshotEdit {
        compound: vec![mk(0, 0xAAAA), mk(1, 0xBBBB)],
        ..Default::default()
    });
    layers[0].pixels[0] = 0xAAAA;
    layers[1].pixels[0] = 0xBBBB;
    assert!(stack.undo(&mut layers));
    assert_eq!(layers[0].pixels[0], 0);
    assert_eq!(layers[1].pixels[0], 0);
    assert!(stack.redo(&mut layers));
    assert_eq!(layers[0].pixels[0], 0xAAAA);
    assert_eq!(layers[1].pixels[0], 0xBBBB);
}

#[test]
fn undo_stack_compound_overlapping_rects_restores_original() {
    // A stroke is recorded as a compound of overlapping rect edits, each
    // storing the layer state right before that stamp. Undo must restore the
    // ORIGINAL pixels (walking children in reverse); forward-order `before`
    // application leaves a smear from the overlapping later stamp.
    let mut layers = vec![Layer::new(5, 1, "L".into())];
    let paint = 0xFFFF0000u32;
    let s0 = layers[0].pixels.clone();

    // stamp 1 covers x=0..2
    let e1_before = layers[0].pixels[0..3].to_vec();
    for x in 0..3 { layers[0].pixels[x] = paint; }
    let e1_after = layers[0].pixels[0..3].to_vec();
    // stamp 2 covers x=1..3 (overlaps 1,2)
    let e2_before = layers[0].pixels[1..4].to_vec();
    for x in 1..4 { layers[0].pixels[x] = paint; }
    let e2_after = layers[0].pixels[1..4].to_vec();

    let e1 = SnapshotEdit {
        layer_index: 0, is_rect: true,
        rect: Rect { x: 0, y: 0, w: 3, h: 1 },
        before_pixels: e1_before, after_pixels: e1_after,
        ..Default::default()
    };
    let e2 = SnapshotEdit {
        layer_index: 0, is_rect: true,
        rect: Rect { x: 1, y: 0, w: 3, h: 1 },
        before_pixels: e2_before, after_pixels: e2_after,
        ..Default::default()
    };
    let mut stack = UndoStack::new();
    stack.push(SnapshotEdit { compound: vec![e1, e2], ..Default::default() });

    assert!(stack.undo(&mut layers));
    assert_eq!(layers[0].pixels, s0, "undo must restore the original layer");
    assert!(stack.redo(&mut layers));
    assert_eq!(layers[0].pixels, vec![paint, paint, paint, paint, 0]);
}

#[test]
fn undo_stack_limit_drops_oldest_and_push_clears_redo() {
    let mut stack = UndoStack::new();
    let mk = |i: i32| SnapshotEdit {
        layer_index: 0,
        is_rect: true,
        rect: Rect { x: 0, y: 0, w: 1, h: 1 },
        before_pixels: vec![(i - 1).max(0) as u32],
        after_pixels: vec![i as u32],
        ..Default::default()
    };
    for i in 0..(UNDO_LIMIT as i32 + 10) {
        stack.push(mk(i));
    }
    // The oldest 10 edits were dropped. Undoing the whole stack walks
    // before-values from 136 down to 9 (before(i) = i-1).
    let mut layers = vec![cloud_pxl_doc::Layer::new(1, 1, "L".into())];
    let mut restored = Vec::new();
    while stack.undo(&mut layers) {
        restored.push(layers[0].pixels[0] as i32);
    }
    assert_eq!(restored.len(), UNDO_LIMIT);
    assert_eq!(*restored.first().unwrap(), UNDO_LIMIT as i32 + 8);
    assert_eq!(*restored.last().unwrap(), 9);

    // push() clears the redo tail
    assert!(stack.can_redo());
    stack.push(mk(999));
    assert!(!stack.can_redo());
}

#[test]
fn swap_layer_indices_rewrites_history() {
    let mut stack = UndoStack::new();
    stack.push(SnapshotEdit {
        layer_index: 0,
        w_after: 0, h_after: 0, w_before: 0, h_before: 0,
        is_rect: false,
        rect: Rect::default(),
        after_pixels: vec![], before_pixels: vec![],
        compound: vec![SnapshotEdit {
            layer_index: 1,
            w_after: 0, h_after: 0, w_before: 0, h_before: 0,
            is_rect: false,
            rect: Rect::default(),
            after_pixels: vec![], before_pixels: vec![],
            compound: Vec::new(),
        }],
    });
    stack.swap_layer_indices(0, 1);
    let mut layers = vec![Layer::new(4, 4, "a".to_string()), Layer::new(4, 4, "b".to_string())];
    // history indices rewritten: undo applies without index errors
    assert!(stack.undo(&mut layers));
}
