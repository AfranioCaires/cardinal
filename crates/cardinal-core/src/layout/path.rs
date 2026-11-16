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
    let count = line.points.len();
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
    let via = if count > 2 {
        &line.points[1..count - 1]
    } else {
        &[][..]
    };
    let mut pts = match via.first() {
        None => zig(pa, pb, ra, rb, axis),
        Some(first) => {
            let across = ra.is_some_and(|r| first.x >= r.x && first.x <= r.right());
            let mut pts = vec![pa];
            let mut point = pa;
            for bend in via.iter().chain([&pb]) {
                let corner =
                    [Point::new(bend.x, point.y), Point::new(point.x, bend.y)][across as usize];
                pts.extend([corner, *bend]);
                point = *bend;
            }
            pts
        }
    };
    tidy(&mut pts);
    if pts.len() < 2 {
        return vec![pa, pb];
    }
    let last = pts.len() - 1;
    if let Some(element) = ea {
        pts[0] = clip_on(element, pts[0], pts[1]);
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
        let (previous, current, next) = (pts[i - 1], pts[i], pts[i + 1]);
        let straight = ((previous.x - current.x).abs() < 0.5 && (current.x - next.x).abs() < 0.5)
            || ((previous.y - current.y).abs() < 0.5 && (current.y - next.y).abs() < 0.5);
        if straight {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
}

/// The points to draw for the line `element`: its route with the bends rounded or curved as the line asks. A curved
/// line on an Excalidraw board runs through its bends, as Excalidraw draws round arrows; elsewhere the bends pull the
/// curve the way draw.io's curved edges do.
pub fn drawn_route(diagram: &Diagram, element: &Element) -> Vec<Point> {
    let pts = route(diagram, element);
    match element.line() {
        Some(line) if line.bends == Bends::Curved && diagram.kind.spec().whiteboard => {
            through(&pts)
        }
        Some(line) => smooth(&pts, line.bends),
        None => pts,
    }
}

/// The point at `fraction` (0 to 1) along piece `i` of the curve running through every point of `pts`, the piece between
/// `pts[i]` and `pts[i + 1]`.
pub fn through_at(pts: &[Point], i: usize, fraction: f32) -> Point {
    let count = pts.len();
    let at = |k: usize| pts[k.min(count - 1)];
    let (p0, p1, p2, p3) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
    // Uniform Catmull-Rom spline, the curve rough.js fits through the points of an Excalidraw arrow.
    let (t2, t3) = (fraction * fraction, fraction * fraction * fraction);
    let spline = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2.0 * b
            + (c - a) * fraction
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
            + (3.0 * b - a - 3.0 * c + d) * t3)
    };
    Point::new(
        spline(p0.x, p1.x, p2.x, p3.x),
        spline(p0.y, p1.y, p2.y, p3.y),
    )
}

/// Flattens the curve running through every point of `pts` into a polyline. Two points stay a straight line.
pub fn through(pts: &[Point]) -> Vec<Point> {
    let count = pts.len();
    if count < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 0..count - 1 {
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
    let count = pts.len();
    if count < 3 || bends == Bends::Sharp {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 1..count - 1 {
        let (previous, corner, next) = (pts[i - 1], pts[i], pts[i + 1]);
        let (from, to) = match bends {
            Bends::Curved => {
                let from = out.last().copied().unwrap_or(previous);
                let to = [mid(corner, next), next][(i == count - 2) as usize];
                (from, to)
            }
            _ => {
                let (la, lb) = (dist(previous, corner), dist(corner, next));
                let radius = CORNER.min(la / 2.0).min(lb / 2.0);
                if radius < 0.5 {
                    out.push(corner);
                    continue;
                }
                let from = lerp(corner, previous, radius / la);
                out.push(from);
                (from, lerp(corner, next, radius / lb))
            }
        };
        out.extend((1..=STEPS).map(|k| quad(from, corner, to, k as f32 / STEPS as f32)));
    }
    if bends != Bends::Curved {
        out.push(pts[count - 1]);
    }
    out
}

/// `pts` with a half-circle hop of radius [`HOP`] wherever it crosses one of the `under` polylines away from its own ends.
pub fn hops(pts: &[Point], under: &[Vec<Point>]) -> Vec<Point> {
    let mut out = Vec::with_capacity(pts.len());
    for w in pts.windows(2) {
        let (start, end) = (w[0], w[1]);
        out.push(start);
        let len = dist(start, end);
        if len < HOP * 4.0 {
            continue;
        }
        let mut at: Vec<f32> = under
            .iter()
            .flat_map(|o| o.windows(2))
            .filter_map(|s| seg_intersect(start, end, s[0], s[1]))
            .map(|t| t * len)
            .filter(|x| *x > HOP * 1.5 && *x < len - HOP * 1.5)
            .collect();
        at.sort_by(f32::total_cmp);
        at.dedup_by(|b, a| *b - *a < HOP * 2.5);
        let direction = ((end.x - start.x) / len, (end.y - start.y) / len);
        let normal = (direction.1, -direction.0);
        for x in at {
            let point = Point::new(start.x + direction.0 * x, start.y + direction.1 * x);
            out.extend((0..=6).map(|k| {
                let angle = std::f32::consts::PI * (1.0 - k as f32 / 6.0);
                let (cos, sin) = (angle.cos() * HOP, angle.sin() * HOP);
                Point::new(
                    point.x + direction.0 * cos + normal.0 * sin,
                    point.y + direction.1 * cos + normal.1 * sin,
                )
            }));
        }
    }
    out.extend(pts.last());
    out
}

fn dist(from: Point, to: Point) -> f32 {
    ((to.x - from.x).powi(2) + (to.y - from.y).powi(2)).sqrt()
}

fn mid(from: Point, to: Point) -> Point {
    lerp(from, to, 0.5)
}

fn lerp(from: Point, to: Point, fraction: f32) -> Point {
    Point::new(
        from.x + (to.x - from.x) * fraction,
        from.y + (to.y - from.y) * fraction,
    )
}

fn quad(from: Point, control: Point, to: Point, fraction: f32) -> Point {
    let rest = 1.0 - fraction;
    Point::new(
        rest * rest * from.x + 2.0 * rest * fraction * control.x + fraction * fraction * to.x,
        rest * rest * from.y + 2.0 * rest * fraction * control.y + fraction * fraction * to.y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes() -> (Diagram, ElementId, ElementId) {
        let mut diagram = Diagram::new(DiagramKind::Free, "t");
        let source = diagram.add(ElementKind::Text, Rect::new(0.0, 0.0, 40.0, 20.0), "a");
        let target = diagram.add(ElementKind::Text, Rect::new(200.0, 100.0, 40.0, 20.0), "b");
        (diagram, source, target)
    }

    fn line(source: ElementId, target: ElementId, points: Vec<Point>) -> Line {
        let mut line = Line {
            points,
            path: LinePath::Orthogonal,
            ..Default::default()
        };
        line.a.element = Some(source);
        line.line_end.element = Some(target);
        line
    }

    #[test]
    fn orthogonal_lines_turn_halfway_across_the_gap_and_through_bends() {
        let (diagram, source, target) = boxes();
        let (ea, eb) = (diagram.get(source), diagram.get(target));
        let pts = orthogonal_route(&line(source, target, Vec::new()), ea, eb);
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
            source,
            target,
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
            let smoothed = smooth(&pts, bends);
            assert_eq!((smoothed[0], *smoothed.last().unwrap()), (pts[0], pts[2]));
            assert!(smoothed.len() > pts.len());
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
