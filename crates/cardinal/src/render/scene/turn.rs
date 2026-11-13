use cardinal_core::layout::spin;
use cardinal_core::{Point, Rect};

use super::Prim;

/// Corner arcs of a rounded rectangle are drawn with this many segments.
const ARC_STEPS: usize = 6;
/// Ellipses are drawn as polygons with this many sides.
const ELLIPSE_STEPS: usize = 48;

/// Turns the outlines among `out` by `angle` radians clockwise about `c`. Rectangles and ellipses become polygons;
/// text, icons and pictures keep standing upright where they are, since they can't be painted turned.
pub(super) fn turn(out: &mut [Prim], c: Point, angle: f32) {
    for p in out {
        let turned = match p {
            Prim::Rect {
                r,
                fill,
                stroke,
                radius,
            } => Some(Prim::Path {
                pts: rounded(*r, *radius),
                closed: true,
                fill: *fill,
                stroke: *stroke,
            }),
            Prim::Ellipse { r, fill, stroke } => Some(Prim::Path {
                pts: oval(*r),
                closed: true,
                fill: *fill,
                stroke: *stroke,
            }),
            _ => None,
        };
        if let Some(t) = turned {
            *p = t;
        }
        if let Prim::Path { pts, .. } = p {
            for q in pts.iter_mut() {
                *q = spin(*q, c, angle);
            }
        }
    }
}

fn rounded(r: Rect, radius: f32) -> Vec<Point> {
    let k = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    if k < 0.5 {
        return vec![
            Point::new(r.x, r.y),
            Point::new(r.right(), r.y),
            Point::new(r.right(), r.bottom()),
            Point::new(r.x, r.bottom()),
        ];
    }
    let corners = [
        (r.right() - k, r.y + k, -90.0f32),
        (r.right() - k, r.bottom() - k, 0.0),
        (r.x + k, r.bottom() - k, 90.0),
        (r.x + k, r.y + k, 180.0),
    ];
    corners
        .iter()
        .flat_map(|&(cx, cy, from)| {
            (0..=ARC_STEPS).map(move |i| {
                let a = (from + 90.0 * i as f32 / ARC_STEPS as f32).to_radians();
                Point::new(cx + k * a.cos(), cy + k * a.sin())
            })
        })
        .collect()
}

fn oval(r: Rect) -> Vec<Point> {
    let c = r.center();
    (0..ELLIPSE_STEPS)
        .map(|i| {
            let a = i as f32 / ELLIPSE_STEPS as f32 * std::f32::consts::TAU;
            Point::new(c.x + r.w / 2.0 * a.cos(), c.y + r.h / 2.0 * a.sin())
        })
        .collect()
}
