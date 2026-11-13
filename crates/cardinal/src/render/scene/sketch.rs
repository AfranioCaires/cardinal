use cardinal_core::{extra, Element, Point};
use roughr::core::{FillStyle, OpSet, OpSetType, OpType, Options, OptionsBuilder};
use roughr::generator::Generator;
use roughr::{Point2D, Srgba};

use super::{Prim, Stroke};

/// Font of text in hand-drawn diagrams: Excalifont, the font Excalidraw draws in, embedded with the app.
pub const HAND_FONT: &str = cardinal_core::Font::HAND_FAMILY;

/// Scale of text set in [`HAND_FONT`], which runs wider than the UI font, so labels still fit their shapes.
const HAND_SCALE: f32 = 0.92;

/// Excalidraw's stroke widths are twice Cardinal's line widths, so a default line draws as its default "bold".
const WIDTH_SCALE: f32 = 2.0;

/// How the strokes of one element are sketched.
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    seed: u32,
    /// 0 is Excalidraw's "architect", 1 its "artist", 2 its "cartoonist".
    roughness: f32,
    fill: FillStyle,
}

impl Look {
    /// The look of `e`: its own seed, roughness and fill style, defaulting as Excalidraw does, with `rough` for an
    /// element that has no roughness of its own.
    pub(super) fn of(e: &Element, rough: f32) -> Self {
        let roughness = e
            .extra
            .get(extra::ROUGHNESS)
            .and_then(|r| r.parse::<f32>().ok())
            .unwrap_or(rough);
        let fill = match e.extra.get(extra::FILL_STYLE).map(String::as_str) {
            Some("hachure") => FillStyle::Hachure,
            Some("cross-hatch") => FillStyle::CrossHatch,
            _ => FillStyle::Solid,
        };
        Look {
            seed: extra::seed(e.id.0, &e.extra),
            roughness,
            fill,
        }
    }
}

/// Redraws the primitives from `from` on the way Excalidraw draws them with rough.js: outlines in two loose pen
/// passes, fills as hachure, cross-hatch or a slightly-off solid, and text without a chosen font in [`HAND_FONT`].
///
/// Every shape is generated at its own origin and moved into place, as Excalidraw does, so it keeps its look
/// while it is dragged.
pub(super) fn roughen(prims: &mut Vec<Prim>, from: usize, look: Look) {
    let tail: Vec<Prim> = prims.drain(from..).collect();
    let gen = Generator::default();
    for p in tail {
        match p {
            image @ (Prim::Image { .. } | Prim::Picture { .. } | Prim::Clip(_)) => {
                prims.push(image)
            }
            Prim::Text(mut t) => {
                if t.family.is_none() && !t.mono {
                    t.family = Some(HAND_FONT.into());
                    t.size *= HAND_SCALE;
                }
                prims.push(Prim::Text(t));
            }
            Prim::Rect {
                r,
                fill,
                stroke,
                radius,
            } => {
                let o = Some(options(look, stroke, fill, r.w, r.h, false));
                let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
                let sets = if radius < 0.5 {
                    gen.rectangle(0.0, 0.0, r.w as f64, r.h as f64, &o).sets
                } else {
                    gen.path::<f64>(rounded(r.w, r.h, radius), &o).sets
                };
                emit(prims, &sets, Point::new(r.x, r.y), stroke, fill);
            }
            Prim::Ellipse { r, fill, stroke } => {
                let mut o = options(look, stroke, fill, r.w, r.h, false);
                o.curve_fitting = Some(1.0);
                let (w, h) = (r.w as f64, r.h as f64);
                let sets = gen.ellipse(w / 2.0, h / 2.0, w, h, &Some(o)).sets;
                emit(prims, &sets, Point::new(r.x, r.y), stroke, fill);
            }
            Prim::Path {
                pts,
                closed,
                fill,
                stroke,
            } => {
                let Some(&origin) = pts.first() else { continue };
                let (w, h) = extent(&pts);
                let local: Vec<_> = pts
                    .iter()
                    .map(|p| Point2D::new((p.x - origin.x) as f64, (p.y - origin.y) as f64))
                    .collect();
                let fill = fill.filter(|_| closed);
                let o = Some(options(look, stroke, fill, w, h, !closed));
                let sets = if closed {
                    gen.polygon(&local, &o).sets
                } else {
                    gen.linear_path(&local, false, &o).sets
                };
                emit(prims, &sets, origin, stroke, fill);
            }
        }
    }
}

fn extent(pts: &[Point]) -> (f32, f32) {
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in pts {
        lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    (hi.x - lo.x, hi.y - lo.y)
}

/// The rough.js options Excalidraw passes for an element drawn with `look`, `stroke` and `fill`, `w` by `h` large.
fn options(
    look: Look,
    stroke: Option<Stroke>,
    fill: Option<gpui::Rgba>,
    w: f32,
    h: f32,
    linear: bool,
) -> Options {
    let width = stroke.map_or(1.0, |s| s.width) * WIDTH_SCALE;
    let dashed = stroke.is_some_and(|s| s.dash.is_some());
    let mut b = OptionsBuilder::default();
    b.seed(look.seed as u64)
        .bowing(1.0)
        .roughness(adjusted(look.roughness, w, h, linear))
        .stroke_width(width + [0.0, 0.5][dashed as usize])
        .fill_weight(width / 2.0)
        .hachure_gap(width * 4.0)
        .disable_multi_stroke(dashed)
        .preserve_vertices(look.roughness < 2.0)
        .fill_style(look.fill);
    if fill.is_some() {
        b.fill(Srgba::new(0.0, 0.0, 0.0, 1.0));
    }
    let mut o = b.build().expect("randomness is seeded above");
    if stroke.is_none() {
        o.stroke = None;
    }
    o
}

/// Excalidraw calms small shapes down so they stay legible.
fn adjusted(roughness: f32, w: f32, h: f32, linear: bool) -> f32 {
    let (max, min) = (w.max(h), w.min(h));
    if (min >= 20.0 && max >= 50.0) || min >= 15.0 || (linear && max >= 50.0) {
        return roughness;
    }
    (roughness / [2.0, 3.0][(max < 10.0) as usize]).min(2.5)
}

/// Excalidraw's outline of a `w` by `h` rectangle with corners of `r`.
fn rounded(w: f32, h: f32, r: f32) -> String {
    let (x, y) = (w - r, h - r);
    format!(
        "M {r} 0 L {x} 0 Q {w} 0, {w} {r} L {w} {y} Q {w} {h}, {x} {h} L {r} {h} Q 0 {h}, 0 {y} L 0 {r} Q 0 0, {r} 0"
    )
}

/// The primitives of the rough.js `sets`, drawn at `origin`: outlines as pen strokes, hachures as thinner strokes in
/// the fill color, and solid fills as polygons.
fn emit(
    prims: &mut Vec<Prim>,
    sets: &[OpSet<f64>],
    origin: Point,
    stroke: Option<Stroke>,
    fill: Option<gpui::Rgba>,
) {
    let width = stroke.map_or(1.0, |s| s.width) * WIDTH_SCALE;
    for set in sets {
        let polys = polylines(set, origin);
        match (&set.op_set_type, fill, stroke) {
            (OpSetType::FillPath, Some(fill), _) => {
                prims.extend(polys.into_iter().map(|pts| Prim::Path {
                    pts,
                    closed: true,
                    fill: Some(fill),
                    stroke: None,
                }));
            }
            (OpSetType::FillSketch, Some(color), _) => {
                let pen = Stroke {
                    color,
                    width: width / 2.0,
                    dash: None,
                };
                prims.extend(polys.into_iter().map(|pts| open(pts, pen)));
            }
            (OpSetType::Path, _, Some(s)) => {
                let pen = Stroke {
                    width,
                    dash: hand_dash(s.dash, width),
                    ..s
                };
                prims.extend(polys.into_iter().map(|pts| open(pts, pen)));
            }
            _ => {}
        }
    }
}

/// Excalidraw's dash for a pen `width` wide: dots for a dotted line, long dashes otherwise, with gaps growing with the pen.
fn hand_dash(dash: Option<[f32; 2]>, width: f32) -> Option<[f32; 2]> {
    dash.map(|d| {
        if d == super::DOT {
            [1.5, 6.0 + width]
        } else {
            [8.0, 8.0 + width]
        }
    })
}

fn open(pts: Vec<Point>, s: Stroke) -> Prim {
    Prim::Path {
        pts,
        closed: false,
        fill: None,
        stroke: Some(s),
    }
}

/// The polylines `set` traces moved by `origin`, one per move, with its cubic curves flattened.
fn polylines(set: &OpSet<f64>, origin: Point) -> Vec<Vec<Point>> {
    let at = |x: f64, y: f64| Point::new(x as f32 + origin.x, y as f32 + origin.y);
    let mut out: Vec<Vec<Point>> = Vec::new();
    for op in &set.ops {
        let d = &op.data;
        match op.op {
            OpType::Move => out.push(vec![at(d[0], d[1])]),
            OpType::LineTo => current(&mut out, origin).push(at(d[0], d[1])),
            OpType::BCurveTo => {
                let poly = current(&mut out, origin);
                let a = *poly.last().expect("a polyline always holds its start");
                let (b, c, e) = (at(d[0], d[1]), at(d[2], d[3]), at(d[4], d[5]));
                let len = dist(a, b) + dist(b, c) + dist(c, e);
                let steps = (len / 5.0).clamp(2.0, 24.0) as usize;
                poly.extend((1..=steps).map(|i| cubic(a, b, c, e, i as f32 / steps as f32)));
            }
        }
    }
    out.retain(|p| p.iter().any(|q| dist(*q, p[0]) > 0.01));
    out
}

fn current(out: &mut Vec<Vec<Point>>, origin: Point) -> &mut Vec<Point> {
    if out.is_empty() {
        out.push(vec![origin]);
    }
    let n = out.len() - 1;
    &mut out[n]
}

fn cubic(a: Point, b: Point, c: Point, d: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    Point::new(
        k0 * a.x + k1 * b.x + k2 * c.x + k3 * d.x,
        k0 * a.y + k1 * b.y + k2 * c.y + k3 * d.y,
    )
}

fn dist(a: Point, b: Point) -> f32 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::Rect;

    fn ink() -> gpui::Rgba {
        gpui::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        }
    }

    fn boxed(x: f32) -> Vec<Prim> {
        vec![Prim::Rect {
            r: Rect::new(x, 10.0, 120.0, 60.0),
            fill: Some(ink()),
            stroke: Some(Stroke {
                color: ink(),
                width: 1.0,
                dash: None,
            }),
            radius: 0.0,
        }]
    }

    fn look(fill: FillStyle) -> Look {
        Look {
            seed: 1234,
            roughness: 1.0,
            fill,
        }
    }

    fn strokes(p: &[Prim]) -> Vec<Vec<(f32, f32)>> {
        p.iter()
            .filter_map(|p| match p {
                Prim::Path {
                    pts,
                    stroke: Some(_),
                    ..
                } => Some(pts.iter().map(|q| (q.x, q.y)).collect()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_solid_box_is_a_fill_under_two_pen_passes_that_survive_a_move() {
        let (mut a, mut b) = (boxed(0.0), boxed(300.0));
        roughen(&mut a, 0, look(FillStyle::Solid));
        roughen(&mut b, 0, look(FillStyle::Solid));
        assert!(matches!(
            &a[0],
            Prim::Path {
                fill: Some(_),
                stroke: None,
                ..
            }
        ));
        // rough.js draws each of the four edges twice.
        assert_eq!(strokes(&a).len(), 8);
        for (p, q) in strokes(&a).iter().zip(&strokes(&b)) {
            for (u, v) in p.iter().zip(q) {
                assert!((u.0 - (v.0 - 300.0)).abs() < 1e-3 && (u.1 - v.1).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn hachure_fills_with_strokes_and_seeds_change_the_drawing() {
        let mut a = boxed(0.0);
        roughen(&mut a, 0, look(FillStyle::Hachure));
        assert!(strokes(&a).len() > 12, "hachure lines besides the outline");
        assert!(a
            .iter()
            .all(|p| !matches!(p, Prim::Path { fill: Some(_), .. })));
        let mut b = boxed(0.0);
        roughen(
            &mut b,
            0,
            Look {
                seed: 99,
                ..look(FillStyle::Hachure)
            },
        );
        assert_ne!(strokes(&a).last(), strokes(&b).last());
    }
}
