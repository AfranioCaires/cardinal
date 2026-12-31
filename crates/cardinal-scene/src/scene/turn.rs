use cardinal_core::layout::spin;
use cardinal_core::{Point, Rect};

use super::Prim;

/// Corner arcs of a rounded rectangle are drawn with this many segments.
const ARC_STEPS: usize = 6;
/// Ellipses are drawn as polygons with this many sides.
const ELLIPSE_STEPS: usize = 48;

/// Turns the outlines among `out` by `angle` radians clockwise about `point`. Rectangles and ellipses become polygons;
/// text, icons and pictures keep standing upright where they are, since they can't be painted turned.
pub(super) fn turn(out: &mut [Prim], point: Point, angle: f32) {
    for item in out {
        let turned = match item {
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
        if let Some(prim) = turned {
            *item = prim;
        }
        if let Prim::Path { pts, .. } = item {
            for vertex in pts.iter_mut() {
                *vertex = spin(*vertex, point, angle);
            }
        }
    }
}

fn rounded(rect: Rect, radius: f32) -> Vec<Point> {
    let k = radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0);
    if k < 0.5 {
        return vec![
            Point::new(rect.x, rect.y),
            Point::new(rect.right(), rect.y),
            Point::new(rect.right(), rect.bottom()),
            Point::new(rect.x, rect.bottom()),
        ];
    }
    let corners = [
        (rect.right() - k, rect.y + k, -90.0f32),
        (rect.right() - k, rect.bottom() - k, 0.0),
        (rect.x + k, rect.bottom() - k, 90.0),
        (rect.x + k, rect.y + k, 180.0),
    ];
    corners
        .iter()
        .flat_map(|&(cx, cy, from)| {
            (0..=ARC_STEPS).map(move |i| {
                let angle = (from + 90.0 * i as f32 / ARC_STEPS as f32).to_radians();
                Point::new(cx + k * angle.cos(), cy + k * angle.sin())
            })
        })
        .collect()
}

fn oval(rect: Rect) -> Vec<Point> {
    let point = rect.center();
    (0..ELLIPSE_STEPS)
        .map(|i| {
            let angle = i as f32 / ELLIPSE_STEPS as f32 * std::f32::consts::TAU;
            Point::new(
                point.x + rect.w / 2.0 * angle.cos(),
                point.y + rect.h / 2.0 * angle.sin(),
            )
        })
        .collect()
}
