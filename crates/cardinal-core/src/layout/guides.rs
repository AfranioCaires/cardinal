//! Snapping, alignment guides and the align/distribute commands.
//!
//! [`snap_straight`] is called while a selection is dragged: it returns the offset that aligns the
//! moving rectangle's edges or centers with the other shapes, plus the guide lines to draw.
//! Centers of shapes linked to the selection pull from further away so a link can be dragged
//! straight. [`arrange`] implements the align and distribute commands. Everything here works on
//! [`Rect`] in diagram units and has no UI dependency, so it is covered by unit tests.

use std::collections::HashSet;

use cardinal_i18n::tr;

use crate::layout;
use crate::{Diagram, ElementId, ElementKind, Point, Rect};

/// Result of a snap computation.
#[derive(Debug, Default, PartialEq)]
pub struct Snap {
    /// Offset to add to the moving rectangle, in diagram units; zero when nothing is within reach.
    pub dx: f32,
    pub dy: f32,
    /// Guide segments to draw, as end points in diagram coordinates.
    pub guides: Vec<(Point, Point)>,
}

fn stops(rect: &Rect, vertical: bool) -> [f32; 3] {
    if vertical {
        [rect.y, rect.y + rect.h / 2.0, rect.bottom()]
    } else {
        [rect.x, rect.x + rect.w / 2.0, rect.right()]
    }
}

fn nearest(moving: &Rect, others: &[Rect], vertical: bool, tol: f32) -> Option<f32> {
    let mine = stops(moving, vertical);
    others
        .iter()
        .flat_map(|o| stops(o, vertical))
        .flat_map(|o| mine.iter().map(move |m| o - m))
        .filter(|d| d.abs() <= tol)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

fn lines(moving: &Rect, others: &[Rect], vertical: bool) -> Vec<(Point, Point)> {
    stops(moving, vertical)
        .into_iter()
        .filter_map(|v| {
            let hits: Vec<&Rect> = others
                .iter()
                .filter(|o| stops(o, vertical).iter().any(|s| (s - v).abs() < 0.5))
                .collect();
            if hits.is_empty() {
                return None;
            }
            let span = hits.iter().fold(
                (moving.x, moving.right(), moving.y, moving.bottom()),
                |s, o| {
                    (
                        s.0.min(o.x),
                        s.1.max(o.right()),
                        s.2.min(o.y),
                        s.3.max(o.bottom()),
                    )
                },
            );
            Some(if vertical {
                (Point::new(span.0, v), Point::new(span.1, v))
            } else {
                (Point::new(v, span.2), Point::new(v, span.3))
            })
        })
        .collect()
}

/// Snaps `moving` to the edges and centers of `others` within `tol`, without the straight-link behavior. Test helper.
#[cfg(test)]
pub fn snap(moving: Rect, others: &[Rect], tol: f32) -> Snap {
    snap_straight(moving, others, &[], tol)
}

/// Computes the snap of `moving` against `others` (edges and centers, within `tol`) and `straight` (centers of linked shapes, within `2.5 * tol`).
///
/// The nearest candidate wins independently on each axis, with linked centers taking priority.
/// Guides are produced for every edge or center that ends up aligned, spanning both shapes, and
/// for linked shapes whose center now shares an axis with the moving one.
pub fn snap_straight(moving: Rect, others: &[Rect], straight: &[Rect], tol: f32) -> Snap {
    let reach = tol * 2.5;
    let centre = |r: &Rect, vertical: bool| stops(r, vertical)[1];
    let pull = |vertical: bool| -> f32 {
        let mine = centre(&moving, vertical);
        straight
            .iter()
            .map(|o| centre(o, vertical) - mine)
            .filter(|d| d.abs() <= reach)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .or_else(|| nearest(&moving, others, vertical, tol))
            .unwrap_or(0.0)
    };
    let (dx, dy) = (pull(false), pull(true));
    let at = moving.translate(dx, dy);
    let mut guides = lines(&at, others, false);
    guides.extend(lines(&at, others, true));
    let point = at.center();
    for other in straight {
        let oc = other.center();
        if (oc.x - point.x).abs() < 0.5 && (oc.y - point.y).abs() >= 0.5 {
            guides.push((oc, point));
        }
        if (oc.y - point.y).abs() < 0.5 && (oc.x - point.x).abs() >= 0.5 {
            guides.push((oc, point));
        }
    }
    Snap { dx, dy, guides }
}

/// Bounds of the shapes directly linked to `ids` but not themselves in `ids`, used as the `straight` input of [`snap_straight`].
///
/// Links to attributes are ignored, since attributes hang off their owner and should not attract it.
pub fn linked_bounds(diagram: &Diagram, ids: &[ElementId]) -> Vec<Rect> {
    let ids: HashSet<ElementId> = ids.iter().copied().collect();
    let attr = |id: ElementId| {
        diagram
            .get(id)
            .is_none_or(|e| matches!(e.kind, ElementKind::Attribute(_)))
    };
    let mut out: Vec<ElementId> = Vec::new();
    for element in &diagram.elements {
        let Some(line) = element.line() else { continue };
        let (Some(from), Some(to)) = (line.a.element, line.line_end.element) else {
            continue;
        };
        if ids.contains(&from) == ids.contains(&to) {
            continue;
        }
        let other = if ids.contains(&from) { to } else { from };
        if attr(from) || attr(to) || out.contains(&other) {
            continue;
        }
        out.push(other);
    }
    out.iter()
        .filter_map(|id| diagram.get(*id))
        .filter(|e| e.is_top_box())
        .map(layout::drawn_bounds)
        .collect()
}

/// Union of the drawn bounds of the selected shapes, or `None` when none of `ids` is a shape.
pub fn selection_bounds(diagram: &Diagram, ids: &[ElementId]) -> Option<Rect> {
    let ids: HashSet<ElementId> = ids.iter().copied().collect();
    diagram
        .elements
        .iter()
        .filter(|e| e.is_top_box() && ids.contains(&e.id))
        .map(layout::drawn_bounds)
        .reduce(|a, b| a.union(&b))
}

/// Rectangle around everything the selection draws: its shapes and the routes of its lines.
pub fn drawn_extent(diagram: &Diagram, ids: &[ElementId]) -> Option<Rect> {
    let lines = diagram
        .elements
        .iter()
        .filter(|e| e.kind.is_line() && ids.contains(&e.id))
        .filter_map(|line| {
            let points = layout::route(diagram, line);
            let first = points.first()?;
            Some(
                points
                    .iter()
                    .fold(Rect::new(first.x, first.y, 0.0, 0.0), |rect, point| {
                        rect.union(&Rect::new(point.x, point.y, 0.0, 0.0))
                    }),
            )
        });
    selection_bounds(diagram, ids)
        .into_iter()
        .chain(lines)
        .reduce(|a, b| a.union(&b))
}

/// Drawn bounds of every shape that is not selected.
pub fn other_bounds(diagram: &Diagram, ids: &[ElementId]) -> Vec<Rect> {
    let ids: HashSet<ElementId> = ids.iter().copied().collect();
    diagram
        .elements
        .iter()
        .filter(|e| e.is_top_box() && !ids.contains(&e.id))
        .map(layout::drawn_bounds)
        .collect()
}

/// Align and distribute commands for a multi-selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrange {
    /// Align left edges. `CenterX`, `Right`, `Top`, `Middle` and `Bottom` do the same for the other edges and centers.
    Left,
    CenterX,
    Right,
    Top,
    Middle,
    Bottom,
    /// Distribute horizontally so the gaps between shapes are equal, keeping the outermost two in place. `SpreadY` is the vertical equivalent.
    SpreadX,
    SpreadY,
}

impl Arrange {
    /// Every command in menu order.
    pub const ALL: [Arrange; 8] = [
        Arrange::Left,
        Arrange::CenterX,
        Arrange::Right,
        Arrange::Top,
        Arrange::Middle,
        Arrange::Bottom,
        Arrange::SpreadX,
        Arrange::SpreadY,
    ];

    /// Localized menu text.
    pub fn label(self) -> &'static str {
        match self {
            Arrange::Left => tr!("canvas.arrange_left"),
            Arrange::CenterX => tr!("canvas.arrange_center_x"),
            Arrange::Right => tr!("canvas.arrange_right"),
            Arrange::Top => tr!("canvas.arrange_top"),
            Arrange::Middle => tr!("canvas.arrange_middle"),
            Arrange::Bottom => tr!("canvas.arrange_bottom"),
            Arrange::SpreadX => tr!("canvas.spread_x"),
            Arrange::SpreadY => tr!("canvas.spread_y"),
        }
    }

    /// Minimum number of selected shapes for the command to make sense: 3 to distribute, 2 to align.
    pub fn needs(self) -> usize {
        if matches!(self, Arrange::SpreadX | Arrange::SpreadY) {
            3
        } else {
            2
        }
    }
}

/// Computes the (dx, dy) move each rectangle needs for `how`, in the same order as `rects`.
///
/// Alignment targets the bounding box of all rectangles. Distribution sorts by position and
/// spaces the shapes with equal gaps; with fewer than three rectangles there is nothing to spread and every offset is zero. Returns an empty list for empty input.
pub fn arrange(rects: &[Rect], how: Arrange) -> Vec<(f32, f32)> {
    let Some(all) = rects.iter().copied().reduce(|a, b| a.union(&b)) else {
        return Vec::new();
    };
    let spread = |vertical: bool| -> Vec<(f32, f32)> {
        let pos = |r: &Rect| if vertical { r.y } else { r.x };
        let len = |r: &Rect| if vertical { r.h } else { r.w };
        let mut order: Vec<usize> = (0..rects.len()).collect();
        order.sort_by(|&a, &b| pos(&rects[a]).total_cmp(&pos(&rects[b])));
        let total: f32 = rects.iter().map(len).sum();
        let room = if vertical { all.h } else { all.w };
        let gap = (room - total) / (rects.len().max(2) - 1) as f32;
        let mut out = vec![(0.0, 0.0); rects.len()];
        let mut at = if vertical { all.y } else { all.x };
        for i in order {
            let offset = at - pos(&rects[i]);
            out[i] = if vertical {
                (0.0, offset)
            } else {
                (offset, 0.0)
            };
            at += len(&rects[i]) + gap;
        }
        out
    };
    let point = all.center();
    match how {
        Arrange::SpreadX => spread(false),
        Arrange::SpreadY => spread(true),
        _ => rects
            .iter()
            .map(|r| match how {
                Arrange::Left => (all.x - r.x, 0.0),
                Arrange::CenterX => (point.x - (r.x + r.w / 2.0), 0.0),
                Arrange::Right => (all.right() - r.right(), 0.0),
                Arrange::Top => (0.0, all.y - r.y),
                Arrange::Middle => (0.0, point.y - (r.y + r.h / 2.0)),
                _ => (0.0, all.bottom() - r.bottom()),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_line_alone_has_an_extent_around_its_route() {
        use crate::{DiagramKind, Line, LineEnd};
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let entity = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 60.0), "A");
        let other = diagram.add(ElementKind::Entity, Rect::new(300.0, 0.0, 120.0, 60.0), "B");
        let line = diagram.add(
            ElementKind::Line(Line {
                a: LineEnd {
                    element: Some(entity),
                    ..Default::default()
                },
                line_end: LineEnd {
                    element: Some(other),
                    ..Default::default()
                },
                ..Line::default()
            }),
            Rect::default(),
            "",
        );
        assert_eq!(selection_bounds(&diagram, &[line]), None);
        let extent = drawn_extent(&diagram, &[line]).unwrap();
        assert!(
            (extent.x - 120.0).abs() < 0.5 && (extent.right() - 300.0).abs() < 0.5,
            "{extent:?}"
        );
    }

    #[test]
    fn edges_snap_within_tolerance_and_show_a_guide() {
        let other = [Rect::new(0.0, 0.0, 100.0, 50.0)];
        let snapped = snap(Rect::new(3.0, 200.0, 80.0, 40.0), &other, 6.0);
        assert_eq!((snapped.dx, snapped.dy), (-3.0, 0.0));
        assert_eq!(
            snapped.guides,
            vec![(Point::new(0.0, 0.0), Point::new(0.0, 240.0))]
        );
        let far = snap(Rect::new(200.0, 200.0, 70.0, 40.0), &other, 6.0);
        assert_eq!((far.dx, far.dy), (0.0, 0.0));
        assert!(far.guides.is_empty());
    }

    #[test]
    fn centres_line_up_too() {
        let other = [Rect::new(0.0, 0.0, 100.0, 100.0)];
        let snapped = snap(Rect::new(300.0, 28.0, 50.0, 40.0), &other, 4.0);
        assert_eq!(snapped.dy, 2.0);
    }

    #[test]
    fn linked_centres_pull_from_further() {
        let linked = [Rect::new(0.0, 0.0, 100.0, 50.0)];
        let snap = snap_straight(Rect::new(32.0, 200.0, 60.0, 40.0), &linked, &linked, 6.0);
        assert_eq!(snap.dx, -12.0);
        assert!(snap
            .guides
            .contains(&(Point::new(50.0, 25.0), Point::new(50.0, 220.0))));
    }

    #[test]
    fn align_and_spread() {
        let rs = [
            Rect::new(0.0, 0.0, 10.0, 10.0),
            Rect::new(50.0, 30.0, 20.0, 10.0),
            Rect::new(100.0, 5.0, 10.0, 10.0),
        ];
        assert_eq!(
            arrange(&rs, Arrange::Top),
            vec![(0.0, 0.0), (0.0, -30.0), (0.0, -5.0)]
        );
        assert_eq!(
            arrange(&rs, Arrange::Right),
            vec![(100.0, 0.0), (40.0, 0.0), (0.0, 0.0)]
        );
        assert_eq!(
            arrange(&rs, Arrange::SpreadX),
            vec![(0.0, 0.0), (-5.0, 0.0), (0.0, 0.0)]
        );
    }
}
