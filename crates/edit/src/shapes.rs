use std::collections::{BTreeMap, HashSet};

/// Bresenham integer pixel line from (x0, y0) to (x1, y1), inclusive.
pub fn line_points(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<(i32, i32)> {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 <= x1 { 1 } else { -1 };
    let sy = if y0 <= y1 { 1 } else { -1 };
    let mut cx = x0;
    let mut cy = y0;
    let mut err = dx - dy;
    let mut pts = Vec::with_capacity((dx.max(dy) + 1) as usize);
    loop {
        pts.push((cx, cy));
        if cx == x1 && cy == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= -dy {
            err -= dy;
            cx += sx;
        }
        if e2 <= dx {
            err += dx;
            cy += sy;
        }
    }
    pts
}

/// Axis-aligned rectangle pixel coordinates from (x0, y0) to (x1, y1), inclusive.
pub fn rect_points(x0: i32, y0: i32, x1: i32, y1: i32, filled: bool) -> Vec<(i32, i32)> {
    let ax = x0.min(x1);
    let bx = x0.max(x1);
    let ay = y0.min(y1);
    let by = y0.max(y1);
    let mut pts = Vec::new();
    if filled || bx - ax <= 1 || by - ay <= 1 {
        for y in ay..=by {
            for x in ax..=bx {
                pts.push((x, y));
            }
        }
    } else {
        for x in ax..=bx {
            pts.push((x, ay));
            pts.push((x, by));
        }
        for y in (ay + 1)..by {
            pts.push((ax, y));
            pts.push((bx, y));
        }
    }
    pts
}

/// Bounding-box integer pixel ellipse (Zingl's midpoint algorithm), inclusive.
pub fn ellipse_points(x0: i32, y0: i32, x1: i32, y1: i32, filled: bool) -> Vec<(i32, i32)> {
    let ax = x0.min(x1);
    let bx = x0.max(x1);
    let ay = y0.min(y1);
    let by = y0.max(y1);
    if ax == bx || ay == by {
        return line_points(ax, ay, bx, by);
    }

    let mut ex0 = ax;
    let mut ex1 = bx;
    let mut ey0 = ay;
    let mut ey1 = by;
    let mut a = (ex1 - ex0) as i64;
    let b = (ey1 - ey0) as i64;
    let mut b1 = b & 1;
    let mut dx = 4 * (1 - a) * b * b;
    let mut dy = 4 * (b1 + 1) * a * a;
    let mut err = dx + dy + b1 * a * a;

    ey0 += ((b + 1) / 2) as i32;
    ey1 = ey0 - b1 as i32;
    a *= 8 * a;
    b1 = 8 * b * b;

    if filled {
        let mut spans: BTreeMap<i32, (i32, i32)> = BTreeMap::new();
        let mut record = |px: i32, py: i32| {
            spans
                .entry(py)
                .and_modify(|(mn, mx)| {
                    if px < *mn {
                        *mn = px;
                    }
                    if px > *mx {
                        *mx = px;
                    }
                })
                .or_insert((px, px));
        };
        loop {
            record(ex1, ey0);
            record(ex0, ey0);
            record(ex0, ey1);
            record(ex1, ey1);
            let e2 = 2 * err;
            if e2 <= dy {
                ey0 += 1;
                ey1 -= 1;
                dy += a;
                err += dy;
            }
            if e2 >= dx || 2 * err > dy {
                ex0 += 1;
                ex1 -= 1;
                dx += b1;
                err += dx;
            }
            if ex0 > ex1 {
                break;
            }
        }
        while (ey0 - ey1) < b as i32 {
            record(ex0 - 1, ey0);
            record(ex1 + 1, ey0);
            ey0 += 1;
            record(ex0 - 1, ey1);
            record(ex1 + 1, ey1);
            ey1 -= 1;
        }
        let mut pts = Vec::new();
        for (y, (mn, mx)) in spans {
            for x in mn..=mx {
                pts.push((x, y));
            }
        }
        pts
    } else {
        let mut seen = HashSet::new();
        let mut pts = Vec::new();
        let mut add = |px: i32, py: i32| {
            if seen.insert((px, py)) {
                pts.push((px, py));
            }
        };
        loop {
            add(ex1, ey0);
            add(ex0, ey0);
            add(ex0, ey1);
            add(ex1, ey1);
            let e2 = 2 * err;
            if e2 <= dy {
                ey0 += 1;
                ey1 -= 1;
                dy += a;
                err += dy;
            }
            if e2 >= dx || 2 * err > dy {
                ex0 += 1;
                ex1 -= 1;
                dx += b1;
                err += dx;
            }
            if ex0 > ex1 {
                break;
            }
        }
        while (ey0 - ey1) < b as i32 {
            add(ex0 - 1, ey0);
            add(ex1 + 1, ey0);
            ey0 += 1;
            add(ex0 - 1, ey1);
            add(ex1 + 1, ey1);
            ey1 -= 1;
        }
        pts
    }
}
