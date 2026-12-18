use cloud_pxl_edit::{copy_masked, flood_mask, mask_bbox, move_masked, polygon_mask, shift_mask};

/// helper: image from text rows, '.' = 0 (transparent), chars map via `key`
fn img(rows: &[&str], key: &[(char, u32)]) -> (Vec<u32>, i32, i32) {
    let w = rows[0].len() as i32;
    let h = rows.len() as i32;
    let mut px = vec![0u32; (w * h) as usize];
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some((_, v)) = key.iter().find(|(c, _)| *c == ch) {
                px[y * w as usize + x] = *v;
            }
        }
    }
    (px, w, h)
}

const A: u32 = 0xFF0000FF; // red in 0xAARRGGBB
const B: u32 = 0xFF00FF00; // green

#[test]
fn flood_mask_selects_connected_region() {
    let (px, w, h) = img(
        &[
            "AAAA",
            "ABBA",
            "ABBA",
            "AAAA",
        ],
        &[('A', A), ('B', B)],
    );
    let m = flood_mask(&px, w, h, 0, 0, 0);
    // red flood from corner covers the whole border ring, not the B block
    assert_eq!(mask_bbox(&m, w, h), Some(cloud_pxl_edit::Rect { x: 0, y: 0, w: 4, h: 4 }));
    assert_eq!(m.iter().filter(|&&b| b != 0).count(), 12);
    let m2 = flood_mask(&px, w, h, 1, 1, 0);
    assert_eq!(m2.iter().filter(|&&b| b != 0).count(), 4);
}

#[test]
fn flood_mask_tolerance_matches_all_channels() {
    // two pixels differing only in green by 8
    let px = [0xFF102030, 0xFF102830, 0, 0];
    let m = flood_mask(&px, 2, 2, 0, 0, 0);
    assert_eq!(m, vec![1, 0, 0, 0]);
    let m8 = flood_mask(&px, 2, 2, 0, 0, 8);
    assert_eq!(m8, vec![1, 1, 0, 0]);
    let m7 = flood_mask(&px, 2, 2, 0, 0, 7);
    assert_eq!(m7, vec![1, 0, 0, 0]);
    // alpha difference blocks exact match (tolerance 0)
    let px2 = [0xFF102030, 0xFE102030];
    assert_eq!(flood_mask(&px2, 2, 1, 0, 0, 0), vec![1, 0]);
    // tolerance 255 admits the alpha difference of 1
    assert_eq!(flood_mask(&px2, 2, 1, 0, 0, 255), vec![1, 1]);
}

#[test]
fn flood_mask_out_of_bounds_seed() {
    let px = [A, A, A, A];
    assert_eq!(flood_mask(&px, 2, 2, -1, 0, 0), vec![0, 0, 0, 0]);
    assert_eq!(flood_mask(&px, 2, 2, 2, 0, 0), vec![0, 0, 0, 0]);
}

#[test]
fn polygon_mask_even_odd_center_sampling() {
    // triangle covering left half of 4x4: vertices (0,0), (4,0), (0,4)
    // pixel centers inside: x+0.5 + y+0.5 < 4
    let m = polygon_mask(&[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)], 4, 4);
    let on: Vec<(usize, usize)> = m
        .iter()
        .enumerate()
        .filter(|(_, &b)| b != 0)
        .map(|(i, _)| (i % 4, i / 4))
        .collect();
    // centers (0.5,0.5),(1.5,0.5),(2.5,0.5),(0.5,1.5),(1.5,1.5),(0.5,2.5)
    assert_eq!(
        on,
        vec![(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (0, 2)]
    );
}

#[test]
fn polygon_mask_requires_three_points() {
    assert_eq!(polygon_mask(&[(0.0, 0.0), (4.0, 4.0)], 4, 4), vec![0; 16]);
}

#[test]
fn polygon_mask_clamps_bbox() {
    // huge triangle extending far outside
    let m = polygon_mask(&[(-10.0, -10.0), (50.0, -10.0), (-10.0, 50.0)], 4, 4);
    // every pixel center with x+0.5+y+0.5 < 50 -> all 16
    assert_eq!(m.iter().filter(|&&b| b != 0).count(), 16);
}

#[test]
fn copy_masked_crops_bbox() {
    let (px, w, h) = img(
        &[
            ".A..",
            ".AA.",
            "....",
            "..B.",
        ],
        &[('A', A), ('B', B)],
    );
    let m = flood_mask(&px, w, h, 1, 0, 0);
    let (cw, ch, out) = copy_masked(&px, w, h, &m).unwrap();
    assert_eq!((cw, ch), (2, 2));
    assert_eq!(out, vec![A, 0, A, A]);
}

#[test]
fn copy_masked_empty_mask_is_none() {
    let px = [A, 0, 0, A];
    assert!(copy_masked(&px, 2, 2, &[0, 0, 0, 0]).is_none());
}

#[test]
fn move_masked_shifts_and_clears_source() {
    let (mut px, w, h) = img(
        &[
            "AA..",
            "....",
            "....",
            "....",
        ],
        &[('A', A)],
    );
    let m = flood_mask(&px, w, h, 0, 0, 0);
    move_masked(&mut px, w, h, &m, 2, 2);
    let expect = img(
        &[
            "....",
            "....",
            "..AA",
            "....",
        ],
        &[('A', A)],
    )
    .0;
    assert_eq!(px, expect);
}

#[test]
fn move_masked_drops_out_of_bounds() {
    let mut px = [A, A, 0u32, 0];
    let m = [1u8, 1, 0, 0];
    move_masked(&mut px, 2, 2, &m, -1, 0);
    // left pixel of the pair moves to x=-1 (dropped), right one lands at x=0
    assert_eq!(px, [A, 0, 0, 0]);
}

#[test]
fn move_masked_allows_overlap_without_duplication() {
    // moving right by 1: sources cleared first, so nothing doubles
    let mut px = [A, 0, 0u32, 0];
    let m = [1u8, 0, 0, 0];
    move_masked(&mut px, 2, 2, &m, 1, 0);
    assert_eq!(px, [0, A, 0, 0]);
}

#[test]
fn shift_mask_moves_selection() {
    // S-shaped mask: (0,0),(1,0),(1,1),(2,1) in a 3-wide, 4-tall layer
    let m = [1u8, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0];
    let s = shift_mask(&m, 3, 4, 1, 1);
    let on: Vec<usize> = s.iter().enumerate().filter(|(_, &b)| b != 0).map(|(i, _)| i).collect();
    // shifted to (1,1),(2,1),(2,2); (3,2) dropped (x out of bounds)
    assert_eq!(on, vec![4, 5, 8]);
}

#[test]
fn mask_bbox_empty() {
    assert!(mask_bbox(&[0, 0, 0, 0], 2, 2).is_none());
    assert!(mask_bbox(&[1, 0, 0, 1], 2, 2).is_some());
}
