use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;

/// Largest radius of a rounded corner, in diagram units.
const CORNER: f32 = 8.0;
/// Radius of the hop a line makes over another.
pub const HOP: f32 = 5.0;
/// Points per curve piece when a bend is flattened for drawing.
const STEPS: usize = 8;

/// The route of an orthogonal line: horizontal and vertical segments from end `a` to end `b` through the stored bends.
///
/// Without bends the line leaves along the axis where the two ends are farthest apart and turns halfway across the gap,
/// so it ends up shaped like a Z. With bends each one is reached by one elbow, turning the same way every time, and the
/// first turn is chosen so the line leaves end `a` through the side facing the first bend.
pub fn orthogonal_route(line: &Line, ea: Option<&Element>, eb: Option<&Element>) -> Vec<Point> {
    orthogonal_route_along(line, ea, eb, None)
}

/// Like [`orthogonal_route`], but a line without bends leaves horizontally when `axis` is `Some(true)` and
/// vertically when `Some(false)`, as long as the boxes have a gap along that axis, so the branches of a tree all
/// leave their parent the same way.
pub fn orthogonal_route_along(
    line: &Line,
    ea: Option<&Element>,
    eb: Option<&Element>,
    axis: Option<bool>,
) -> Vec<Point> {
    let n = line.points.len();
    let pa = ea
        .map(anchor)
        .or(line.points.first().copied())
        .unwrap_or_default();
    let pb = eb
        .map(anchor)
        .or(line.points.last().copied())
        .unwrap_or_default();
    let ra = ea.map(drawn_bounds);
    let rb = eb.map(drawn_bounds);
    let via = if n > 2 {
        &line.points[1..n - 1]
    } else {
        &[][..]
    };
    let mut pts = match via.first() {
        None => zig(pa, pb, ra, rb, axis),
        Some(first) => {
            let across = ra.is_some_and(|r| first.x >= r.x && first.x <= r.right());
            let mut pts = vec![pa];
            let mut point = pa;
            for q in via.iter().chain([&pb]) {
                let corner = [Point::new(q.x, point.y), Point::new(point.x, q.y)][across as usize];
                pts.extend([corner, *q]);
                point = *q;
            }
            pts
        }
    };
    tidy(&mut pts);
    if pts.len() < 2 {
        return vec![pa, pb];
    }
    let last = pts.len() - 1;
    if let Some(e) = ea {
        pts[0] = clip_on(e, pts[0], pts[1]);
    }
    if let Some(element) = eb {
        pts[last] = clip_on(element, pts[last], pts[last - 1]);
    }
    pts
}

/// A Z from `pa` to `pb` that turns in the middle of the gap between the boxes `ra` and `rb`, or between the points when a box is missing.
/// It runs along `axis` (horizontal when true) when the boxes have a gap that way, else along the wider gap.
fn zig(pa: Point, pb: Point, ra: Option<Rect>, rb: Option<Rect>, axis: Option<bool>) -> Vec<Point> {
    let ra = ra.unwrap_or(Rect::new(pa.x, pa.y, 0.0, 0.0));
    let rb = rb.unwrap_or(Rect::new(pb.x, pb.y, 0.0, 0.0));
    let h = (rb.x - ra.right()).max(ra.x - rb.right());
    let v = (rb.y - ra.bottom()).max(ra.y - rb.bottom());
    if h <= 0.0 && v <= 0.0 {
        return vec![pa, Point::new(pb.x, pa.y), pb];
    }
    let horizontal = axis
        .filter(|&across| [v > 0.0, h > 0.0][across as usize])
        .unwrap_or(h >= v);
    if horizontal {
        let mx =
            [(ra.right() + rb.x) / 2.0, (rb.right() + ra.x) / 2.0][(rb.x < ra.right()) as usize];
        return vec![pa, Point::new(mx, pa.y), Point::new(mx, pb.y), pb];
    }
    let my =
        [(ra.bottom() + rb.y) / 2.0, (rb.bottom() + ra.y) / 2.0][(rb.y < ra.bottom()) as usize];
    vec![pa, Point::new(pa.x, my), Point::new(pb.x, my), pb]
}

/// Drops repeated points and points in the middle of a straight run.
fn tidy(pts: &mut Vec<Point>) {
    pts.dedup_by(|b, a| (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5);
    let mut i = 1;
    while i + 1 < pts.len() {
        let (a, p, point) = (pts[i - 1], pts[i], pts[i + 1]);
        let straight = ((a.x - p.x).abs() < 0.5 && (p.x - point.x).abs() < 0.5)
            || ((a.y - p.y).abs() < 0.5 && (p.y - point.y).abs() < 0.5);
        if straight {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
}

/// The points to draw for the line `e`: its route with the bends rounded or curved as the line asks. A curved line
/// on an Excalidraw board runs through its bends, as Excalidraw draws round arrows; elsewhere the bends pull the
/// curve the way draw.io's curved edges do.
pub fn drawn_route(diagram: &Diagram, element: &Element) -> Vec<Point> {
    let pts = route(diagram, element);
    match element.line() {
        Some(l) if l.bends == Bends::Curved && diagram.kind.spec().whiteboard => through(&pts),
        Some(l) => smooth(&pts, l.bends),
        None => pts,
    }
}

/// The point at `t` (0 to 1) along piece `i` of the curve running through every point of `pts`, the piece between
/// `pts[i]` and `pts[i + 1]`.
pub fn through_at(pts: &[Point], i: usize, t: f32) -> Point {
    let n = pts.len();
    let at = |k: usize| pts[k.min(n - 1)];
    let (p0, p1, p2, p3) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
    // Uniform Catmull-Rom spline, the curve rough.js fits through the points of an Excalidraw arrow.
    let (t2, t3) = (t * t, t * t * t);
    let f = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2.0 * b
            + (c - a) * t
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
            + (3.0 * b - a - 3.0 * c + d) * t3)
    };
    Point::new(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y))
}

/// Flattens the curve running through every point of `pts` into a polyline. Two points stay a straight line.
pub fn through(pts: &[Point]) -> Vec<Point> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 0..n - 1 {
        out.extend((1..=STEPS * 2).map(|k| through_at(pts, i, k as f32 / (STEPS * 2) as f32)));
    }
    out
}

/// Flattens `pts` into a polyline that follows `bends`. Sharp bends come back unchanged.
///
/// Rounded corners are cut back by up to [`CORNER`] units on each side and joined with a quadratic arc. A curve uses
/// every bend as the control point of a quadratic piece running from the middle of one segment to the middle of the
/// next, the way draw.io draws curved edges, so it starts and ends exactly at the line's ends.
pub fn smooth(pts: &[Point], bends: Bends) -> Vec<Point> {
    let n = pts.len();
    if n < 3 || bends == Bends::Sharp {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 1..n - 1 {
        let (a, p, point) = (pts[i - 1], pts[i], pts[i + 1]);
        let (from, to) = match bends {
            Bends::Curved => {
                let from = out.last().copied().unwrap_or(a);
                let to = [mid(p, point), point][(i == n - 2) as usize];
                (from, to)
            }
            _ => {
                let (la, lb) = (dist(a, p), dist(p, point));
                let r = CORNER.min(la / 2.0).min(lb / 2.0);
                if r < 0.5 {
                    out.push(p);
                    continue;
                }
                let from = lerp(p, a, r / la);
                out.push(from);
                (from, lerp(p, point, r / lb))
            }
        };
        out.extend((1..=STEPS).map(|k| quad(from, p, to, k as f32 / STEPS as f32)));
    }
    if bends != Bends::Curved {
        out.push(pts[n - 1]);
    }
    out
}

/// `pts` with a half-circle hop of radius [`HOP`] wherever it crosses one of the `under` polylines away from its own ends.
pub fn hops(pts: &[Point], under: &[Vec<Point>]) -> Vec<Point> {
    let mut out = Vec::with_capacity(pts.len());
    for w in pts.windows(2) {
        let (p, q) = (w[0], w[1]);
        out.push(p);
        let len = dist(p, q);
        if len < HOP * 4.0 {
            continue;
        }
        let mut at: Vec<f32> = under
            .iter()
            .flat_map(|o| o.windows(2))
            .filter_map(|s| seg_intersect(p, q, s[0], s[1]))
            .map(|t| t * len)
            .filter(|x| *x > HOP * 1.5 && *x < len - HOP * 1.5)
            .collect();
        at.sort_by(f32::total_cmp);
        at.dedup_by(|b, a| *b - *a < HOP * 2.5);
        let u = ((q.x - p.x) / len, (q.y - p.y) / len);
        let normal = (u.1, -u.0);
        for x in at {
            let point = Point::new(p.x + u.0 * x, p.y + u.1 * x);
            out.extend((0..=6).map(|k| {
                let a = std::f32::consts::PI * (1.0 - k as f32 / 6.0);
                let (cos, sin) = (a.cos() * HOP, a.sin() * HOP);
                Point::new(
                    point.x + u.0 * cos + normal.0 * sin,
                    point.y + u.1 * cos + normal.1 * sin,
                )
            }));
        }
    }
    out.extend(pts.last());
    out
}

fn dist(a: Point, point: Point) -> f32 {
    ((point.x - a.x).powi(2) + (point.y - a.y).powi(2)).sqrt()
}

fn mid(a: Point, point: Point) -> Point {
    lerp(a, point, 0.5)
}

fn lerp(a: Point, point: Point, t: f32) -> Point {
    Point::new(a.x + (point.x - a.x) * t, a.y + (point.y - a.y) * t)
}

fn quad(a: Point, c: Point, point: Point, t: f32) -> Point {
    let s = 1.0 - t;
    Point::new(
        s * s * a.x + 2.0 * s * t * c.x + t * t * point.x,
        s * s * a.y + 2.0 * s * t * c.y + t * t * point.y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes() -> (Diagram, ElementId, ElementId) {
        let mut diagram = Diagram::new(DiagramKind::Free, "t");
        let a = diagram.add(ElementKind::Text, Rect::new(0.0, 0.0, 40.0, 20.0), "a");
        let element_id = diagram.add(ElementKind::Text, Rect::new(200.0, 100.0, 40.0, 20.0), "b");
        (diagram, a, element_id)
    }

    fn line(a: ElementId, element_id: ElementId, points: Vec<Point>) -> Line {
        let mut line = Line {
            points,
            path: LinePath::Orthogonal,
            ..Default::default()
        };
        line.a.element = Some(a);
        line.line_end.element = Some(element_id);
        line
    }

    #[test]
    fn orthogonal_lines_turn_halfway_across_the_gap_and_through_bends() {
        let (diagram, a, element_id) = boxes();
        let (ea, eb) = (diagram.get(a), diagram.get(element_id));
        let pts = orthogonal_route(&line(a, element_id, Vec::new()), ea, eb);
        assert_eq!(
            pts,
            vec![
                Point::new(40.0, 10.0),
                Point::new(120.0, 10.0),
                Point::new(120.0, 110.0),
                Point::new(200.0, 110.0)
            ]
        );
        let bent = line(
            a,
            element_id,
            vec![
                Point::new(20.0, 10.0),
                Point::new(20.0, 200.0),
                Point::new(220.0, 110.0),
            ],
        );
        let pts = orthogonal_route(&bent, ea, eb);
        assert!(pts.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y));
        assert_eq!(pts[0], Point::new(20.0, 20.0));
    }

    #[test]
    fn curves_keep_their_ends_and_hops_only_appear_where_lines_cross() {
        let pts = vec![
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
        ];
        for bends in [Bends::Rounded, Bends::Curved] {
            let s = smooth(&pts, bends);
            assert_eq!((s[0], *s.last().unwrap()), (pts[0], pts[2]));
            assert!(s.len() > pts.len());
        }
        let curve = through(&pts);
        assert_eq!((curve[0], *curve.last().unwrap()), (pts[0], pts[2]));
        let near = |p: &Point| (p.x - pts[1].x).abs() + (p.y - pts[1].y).abs() < 0.01;
        assert!(curve.iter().any(near), "the curve runs through every bend");
        let flat = vec![Point::new(0.0, 50.0), Point::new(200.0, 50.0)];
        let across = vec![Point::new(100.0, 0.0), Point::new(100.0, 100.0)];
        assert_eq!(hops(&flat, &[]).len(), 2);
        let hopped = hops(&flat, &[across]);
        assert!(hopped.len() > 2);
        assert!(hopped.iter().any(|p| (p.y - (50.0 - HOP)).abs() < 0.01));
    }
}
