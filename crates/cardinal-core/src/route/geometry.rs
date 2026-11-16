//! Geometry helpers for the router: sides, corridors and crossing counts.

use super::*;
use crate::geom::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub(super) fn horizontal(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }

    pub(super) fn edge(self, rect: &Rect) -> f32 {
        match self {
            Side::Left => rect.x,
            Side::Right => rect.right(),
            Side::Top => rect.y,
            Side::Bottom => rect.bottom(),
        }
    }
}

pub(super) fn facing(rect: &Rect, target: Point) -> Side {
    let center = rect.center();
    let (dx, dy) = (target.x - center.x, target.y - center.y);
    let horizontal = dx.abs() * rect.h >= dy.abs() * rect.w;
    let (toward, sides) = if horizontal {
        (dx, (Side::Left, Side::Right))
    } else {
        (dy, (Side::Top, Side::Bottom))
    };
    if toward < 0.0 {
        sides.0
    } else {
        sides.1
    }
}

pub(super) fn exit(rect: &Rect, to: f32, horizontal: bool) -> Option<Side> {
    let (lo, hi) = if horizontal {
        (rect.x, rect.right())
    } else {
        (rect.y, rect.bottom())
    };
    let sides = if horizontal {
        (Side::Left, Side::Right)
    } else {
        (Side::Top, Side::Bottom)
    };
    (to >= hi + STUB)
        .then_some(sides.1)
        .or_else(|| (to <= lo - STUB).then_some(sides.0))
}

pub(super) struct Route {
    pub(super) line: ElementId,
    pub(super) a: ElementId,
    pub(super) element_id: ElementId,
    pub(super) pts: Vec<Point>,
    pub(super) sa: Side,
    pub(super) sb: Side,
    pub(super) lane: Option<(usize, f32)>,
}

// Liang-Barsky line clipping (ACM TOG 3(1), 1984, doi:10.1145/357332.357337).
pub(super) fn hits(start: Point, end: Point, rect: &Rect) -> bool {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    for (dir, room) in [
        (-dx, start.x - rect.x),
        (dx, rect.right() - start.x),
        (-dy, start.y - rect.y),
        (dy, rect.bottom() - start.y),
    ] {
        if dir.abs() < 1e-6 {
            if room < 0.0 {
                return false;
            }
            continue;
        }
        let fraction = room / dir;
        if dir < 0.0 {
            t0 = t0.max(fraction);
        } else {
            t1 = t1.min(fraction);
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

pub(super) fn crossings(pts: &[Point], obstacles: &[Rect]) -> usize {
    pts.windows(2)
        .map(|s| obstacles.iter().filter(|o| hits(s[0], s[1], o)).count())
        .sum()
}

pub(super) fn length(pts: &[Point]) -> f32 {
    pts.windows(2).map(|s| s[0].distance(s[1])).sum::<f32>()
        + pts.len().saturating_sub(2) as f32 * BEND
}

pub(super) struct Corridors {
    pub(super) xs: Vec<(f32, f32)>,
    pub(super) ys: Vec<(f32, f32)>,
}

impl Corridors {
    pub(super) fn new(shapes: &[Rect]) -> Self {
        let overlap = |a: f32, b: f32, c: f32, d: f32| a < d && c < b;
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for shape in shapes {
            let beside = |horizontal: bool| {
                shapes.iter().filter(move |p| {
                    if horizontal {
                        overlap(shape.y, shape.bottom(), p.y, p.bottom())
                    } else {
                        overlap(shape.x, shape.right(), p.x, p.right())
                    }
                })
            };
            let right = beside(true)
                .filter(|p| p.x >= shape.right() + 1.0)
                .map(|p| p.x)
                .fold(shape.right() + 80.0, f32::min);
            let left = beside(true)
                .filter(|p| p.right() <= shape.x - 1.0)
                .map(|p| p.right())
                .fold(shape.x - 80.0, f32::max);
            let below = beside(false)
                .filter(|p| p.y >= shape.bottom() + 1.0)
                .map(|p| p.y)
                .fold(shape.bottom() + 80.0, f32::min);
            let above = beside(false)
                .filter(|p| p.bottom() <= shape.y - 1.0)
                .map(|p| p.bottom())
                .fold(shape.y - 80.0, f32::max);
            xs.push(((shape.right() + right) / 2.0, (right - shape.right()) / 2.0));
            xs.push(((left + shape.x) / 2.0, (shape.x - left) / 2.0));
            ys.push((
                (shape.bottom() + below) / 2.0,
                (below - shape.bottom()) / 2.0,
            ));
            ys.push(((above + shape.y) / 2.0, (shape.y - above) / 2.0));
        }
        for corridors in [&mut xs, &mut ys] {
            corridors.sort_by(|a, b| a.0.total_cmp(&b.0));
            corridors.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5);
        }
        Self { xs, ys }
    }

    pub(super) fn near(corridors: &[(f32, f32)], around: f32, lo: f32, hi: f32) -> Vec<(f32, f32)> {
        let mut nearest: Vec<(f32, f32)> = corridors
            .iter()
            .copied()
            .filter(|(x, _)| *x > lo && *x < hi)
            .collect();
        nearest.sort_by(|a, b| (a.0 - around).abs().total_cmp(&(b.0 - around).abs()));
        nearest.truncate(NEAR);
        nearest
    }
}
