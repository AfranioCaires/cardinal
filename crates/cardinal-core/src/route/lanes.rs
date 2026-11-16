//! Post-processing of routed lines: separating shared corridors and spacing attachments.

use std::collections::HashMap;

use super::*;
use crate::geom::{Point, Rect};
use crate::layout::HEADER_H;

pub(super) fn spread_lanes(routes: &mut [Route]) {
    let mut groups: HashMap<(bool, i64), Vec<usize>> = HashMap::new();
    for (k, r) in routes.iter().enumerate() {
        let Some((i, _)) = r.lane else { continue };
        let vertical = (r.pts[i].x - r.pts[i + 1].x).abs() < 0.01;
        let at = if vertical { r.pts[i].x } else { r.pts[i].y };
        groups
            .entry((vertical, (at * 2.0).round() as i64))
            .or_default()
            .push(k);
    }
    for ((vertical, _), mut members) in groups {
        if members.len() < 2 {
            continue;
        }
        let start = |r: &Route| {
            let (i, _) = r.lane.unwrap_or_default();
            if vertical {
                r.pts[i].y.min(r.pts[i + 1].y)
            } else {
                r.pts[i].x.min(r.pts[i + 1].x)
            }
        };
        members.sort_by(|&a, &b| start(&routes[a]).total_cmp(&start(&routes[b])));
        let half = members
            .iter()
            .filter_map(|&k| routes[k].lane.map(|l| l.1))
            .fold(f32::MAX, f32::min);
        let n = members.len() as f32;
        let step = LANE.min(((half - 4.0) * 2.0 / n).max(2.0));
        for (j, &k) in members.iter().enumerate() {
            let off = (j as f32 - (n - 1.0) / 2.0) * step;
            let route = &mut routes[k];
            let (i, _) = route.lane.unwrap_or_default();
            for p in &mut route.pts[i..=i + 1] {
                if vertical {
                    p.x += off;
                } else {
                    p.y += off;
                }
            }
        }
    }
}

pub(super) fn slot_ends(routes: &mut [Route], rect: &HashMap<ElementId, Rect>) {
    let mut groups: HashMap<(ElementId, Side), Vec<(f32, ElementId, usize, bool)>> = HashMap::new();
    for (k, route) in routes.iter().enumerate() {
        let n = route.pts.len();
        let ahead = |at_b: bool| {
            let i = if at_b {
                n.saturating_sub(3)
            } else {
                2.min(n - 1)
            };
            route.pts[i]
        };
        for (el, side, at_b) in [
            (route.a, route.sa, false),
            (route.element_id, route.sb, true),
        ] {
            let point = ahead(at_b);
            let key = if side.horizontal() { point.y } else { point.x };
            groups
                .entry((el, side))
                .or_default()
                .push((key, route.line, k, at_b));
        }
    }
    for ((el, side), mut ends) in groups {
        let Some(r) = rect.get(&el) else { continue };
        ends.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let count = ends.len() as f32;
        for (i, &(_, _, k, at_b)) in ends.iter().enumerate() {
            let t = (i as f32 + 1.0) / (count + 1.0);
            let slot = if side.horizontal() {
                let top = r.y + HEADER_H.min(r.h / 2.0);
                top + (r.bottom() - top) * t
            } else {
                r.x + r.w * t
            };
            let pts = &mut routes[k].pts;
            let n = pts.len();
            let (end, next) = if at_b { (n - 1, n - 2) } else { (0, 1) };
            let edge = side.edge(r);
            if side.horizontal() {
                pts[end] = Point::new(edge, slot);
                if n > 2 {
                    pts[next].y = slot;
                }
            } else {
                pts[end] = Point::new(slot, edge);
                if n > 2 {
                    pts[next].x = slot;
                }
            }
        }
    }
}
