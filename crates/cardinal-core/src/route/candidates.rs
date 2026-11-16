//! Candidate paths between two tables and the choice among them.

use super::*;
use crate::geom::{Point, Rect};

pub(super) fn candidates(ra: &Rect, rb: &Rect, corr: &Corridors, area: &Rect) -> Vec<Route> {
    let (ca, cb) = (ra.center(), rb.center());
    let blank = |pts: Vec<Point>, sa: Side, sb: Side, lane: Option<(usize, f32)>| Route {
        line: ElementId(0),
        a: ElementId(0),
        element_id: ElementId(0),
        pts,
        sa,
        sb,
        lane,
    };
    let mut out = Vec::new();
    for (x, half) in Corridors::near(&corr.xs, (ca.x + cb.x) / 2.0, area.x, area.right()) {
        if let (Some(sa), Some(sb)) = (exit(ra, x, true), exit(rb, x, true)) {
            let pts = vec![
                Point::new(sa.edge(ra), ca.y),
                Point::new(x, ca.y),
                Point::new(x, cb.y),
                Point::new(sb.edge(rb), cb.y),
            ];
            out.push(blank(pts, sa, sb, Some((1, half))));
        }
    }
    for (y, half) in Corridors::near(&corr.ys, (ca.y + cb.y) / 2.0, area.y, area.bottom()) {
        if let (Some(sa), Some(sb)) = (exit(ra, y, false), exit(rb, y, false)) {
            let pts = vec![
                Point::new(ca.x, sa.edge(ra)),
                Point::new(ca.x, y),
                Point::new(cb.x, y),
                Point::new(cb.x, sb.edge(rb)),
            ];
            out.push(blank(pts, sa, sb, Some((1, half))));
        }
    }
    if let (Some(sa), Some(sb)) = (exit(ra, cb.x, true), exit(rb, ca.y, false)) {
        let pts = vec![
            Point::new(sa.edge(ra), ca.y),
            Point::new(cb.x, ca.y),
            Point::new(cb.x, sb.edge(rb)),
        ];
        out.push(blank(pts, sa, sb, None));
    }
    if let (Some(sa), Some(sb)) = (exit(ra, cb.y, false), exit(rb, ca.x, true)) {
        let pts = vec![
            Point::new(ca.x, sa.edge(ra)),
            Point::new(ca.x, cb.y),
            Point::new(sb.edge(rb), cb.y),
        ];
        out.push(blank(pts, sa, sb, None));
    }
    out
}

/// For an elbow line: the corridor route that crosses fewer shapes than the straight path, or `None` when the straight
/// path crosses nothing, so a line with a clear way keeps its own elbow.
pub(super) fn plan_elbow(
    ra: &Rect,
    rb: &Rect,
    others: &[Rect],
    corr: &Corridors,
    area: &Rect,
) -> Option<Route> {
    let route = plan(ra, rb, others, corr, area);
    (route.pts.len() > 2).then_some(route)
}

pub(super) fn plan(ra: &Rect, rb: &Rect, others: &[Rect], corr: &Corridors, area: &Rect) -> Route {
    let (ca, cb) = (ra.center(), rb.center());
    let straight = Route {
        line: ElementId(0),
        a: ElementId(0),
        element_id: ElementId(0),
        pts: vec![ca, cb],
        sa: facing(ra, cb),
        sb: facing(rb, ca),
        lane: None,
    };
    let crossed = crossings(&straight.pts, others);
    if crossed == 0 {
        return straight;
    }
    candidates(ra, rb, corr, area)
        .into_iter()
        .map(|r| ((crossings(&r.pts, others), length(&r.pts)), r))
        .filter(|((n, _), _)| *n < crossed)
        .min_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map_or(straight, |(_, r)| r)
}
