use std::f32::consts::TAU;

use cardinal_core::{Point, Rect};

use super::{Prim, Stroke};

/// Handwriting font of text in hand-drawn diagrams; a font every install of the system already has.
#[cfg(target_os = "macos")]
const HAND_FONT: &str = "Chalkboard SE";
/// Handwriting font of text in hand-drawn diagrams; a font every install of the system already has.
#[cfg(not(target_os = "macos"))]
const HAND_FONT: &str = "Segoe Print";

/// Scale of text set in [`HAND_FONT`], which runs wider than the UI font, so labels still fit their shapes.
const HAND_SCALE: f32 = 0.88;

/// Outlines drawn this many times, each pass a little off, like a pen going over a line twice.
const PASSES: u64 = 2;

/// Redraws the primitives from `from` on as if sketched by hand: outlines become two wobbly pen passes and text
/// without a chosen font is set in [`HAND_FONT`]. Fills keep their exact shape under the strokes.
///
/// The wobble is seeded by each primitive's own shape, not its position, so a shape keeps its look while it is dragged.
pub(super) fn roughen(prims: &mut Vec<Prim>, from: usize) {
    let tail: Vec<Prim> = prims.drain(from..).collect();
    for p in tail {
        match p {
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
                let pts = outline(r, radius);
                let seed = hash(&[r.w, r.h, radius]);
                closed(prims, pts, fill, stroke, seed);
            }
            Prim::Ellipse { r, fill, stroke } => {
                if let Some(fill) = fill {
                    prims.push(Prim::Ellipse {
                        r,
                        fill: Some(fill),
                        stroke: None,
                    });
                }
                let Some(s) = stroke else { continue };
                let seed = hash(&[r.w, r.h, 7.0]);
                for pass in 0..passes(s) {
                    prims.push(pen(ellipse(r, &mut Rng::new(seed, pass)), s));
                }
            }
            Prim::Path {
                pts,
                closed: true,
                fill,
                stroke,
            } => {
                let seed = shape_hash(&pts);
                closed(prims, pts, fill, stroke, seed);
            }
            Prim::Path {
                pts,
                closed: false,
                stroke,
                ..
            } => {
                let Some(s) = stroke else { continue };
                let seed = shape_hash(&pts);
                for pass in 0..passes(s) {
                    prims.push(pen(wobble(&pts, false, &mut Rng::new(seed, pass)), s));
                }
            }
        }
    }
}

/// A closed outline `pts`: its fill exactly, then the pen passes over its edges.
fn closed(
    prims: &mut Vec<Prim>,
    pts: Vec<Point>,
    fill: Option<gpui::Rgba>,
    stroke: Option<Stroke>,
    seed: u64,
) {
    if let Some(s) = stroke {
        if let Some(fill) = fill {
            prims.push(Prim::Path {
                pts: pts.clone(),
                closed: true,
                fill: Some(fill),
                stroke: None,
            });
        }
        for pass in 0..passes(s) {
            prims.push(pen(wobble(&pts, true, &mut Rng::new(seed, pass)), s));
        }
        return;
    }
    prims.push(Prim::Path {
        pts,
        closed: true,
        fill,
        stroke: None,
    });
}

/// How many pen passes draw `s`: dashes go over once, since two offset dash patterns read as noise.
fn passes(s: Stroke) -> u64 {
    [PASSES, 1][s.dashed as usize]
}

/// One open pen stroke through `pts`, a little thinner than the outline it stands for since two of them overlap.
fn pen(pts: Vec<Point>, s: Stroke) -> Prim {
    Prim::Path {
        pts,
        closed: false,
        fill: None,
        stroke: Some(Stroke {
            width: s.width * 0.8,
            ..s
        }),
    }
}

/// The corners of `r`, with each rounded corner as a short arc.
fn outline(r: Rect, radius: f32) -> Vec<Point> {
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
    if radius < 0.5 {
        return vec![
            Point::new(r.x, r.y),
            Point::new(r.x + r.w, r.y),
            Point::new(r.x + r.w, r.y + r.h),
            Point::new(r.x, r.y + r.h),
        ];
    }
    let corners = [
        (r.x + r.w - radius, r.y + radius, -0.25),
        (r.x + r.w - radius, r.y + r.h - radius, 0.0),
        (r.x + radius, r.y + r.h - radius, 0.25),
        (r.x + radius, r.y + radius, 0.5),
    ];
    corners
        .iter()
        .flat_map(|&(cx, cy, turn)| {
            (0..=4).map(move |i| {
                let a = (turn + i as f32 / 16.0) * TAU;
                Point::new(cx + radius * a.cos(), cy + radius * a.sin())
            })
        })
        .collect()
}

/// A pen pass around the ellipse in `r`, starting at a random angle and running a little past the start.
fn ellipse(r: Rect, rng: &mut Rng) -> Vec<Point> {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let n = ((r.w + r.h) / 12.0).clamp(16.0, 48.0) as usize;
    let start = rng.next() * TAU;
    let overrun = 1.0 + 0.08 * (1.0 + rng.next());
    let squash = 1.0 + 0.03 * rng.next();
    let (wave, phase) = (0.02 * rng.next(), rng.next() * TAU);
    (0..=n)
        .map(|i| {
            let a = start + overrun * TAU * i as f32 / n as f32;
            let k = 1.0 + wave * (2.0 * a + phase).sin();
            Point::new(
                cx + r.w / 2.0 * k * squash * a.cos(),
                cy + r.h / 2.0 * k / squash * a.sin(),
            )
        })
        .collect()
}

/// A pen pass along `pts`, closing back to the start when `closed`.
///
/// Long edges become bowed curves; runs of short edges, such as rounded corners and curves, are only shifted by
/// the pass so their shape survives. Edge ends are left loose only on sharp outlines, where no curve meets them.
fn wobble(pts: &[Point], closed: bool, rng: &mut Rng) -> Vec<Point> {
    let mut path: Vec<Point> = pts.to_vec();
    if closed {
        path.extend(pts.first().copied());
    }
    let (dx, dy) = (rng.next() * 0.9, rng.next() * 0.9);
    let shifted = |p: Point| Point::new(p.x + dx, p.y + dy);
    let sharp = path.windows(2).all(|w| dist(w[0], w[1]) > SHORT);
    let mut out = Vec::with_capacity(path.len() * 7);
    out.extend(path.first().copied().map(shifted));
    for w in path.windows(2) {
        if dist(w[0], w[1]) > SHORT {
            edge(shifted(w[0]), shifted(w[1]), sharp, rng, &mut out);
        } else {
            out.push(shifted(w[1]));
        }
    }
    out
}

/// Edges at most this long are drawn as they are.
const SHORT: f32 = 14.0;

fn dist(a: Point, b: Point) -> f32 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

/// A bowed stroke from `a` to `b`, as points on a quadratic curve; `loose` lets its ends stray a little.
fn edge(a: Point, b: Point, loose: bool, rng: &mut Rng, out: &mut Vec<Point>) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dist(a, b);
    if len < 0.5 {
        out.push(b);
        return;
    }
    let slack = (len / 50.0).clamp(0.5, 2.2) * loose as u8 as f32;
    let bow = (len * 0.025).min(4.0) * rng.next();
    let a = Point::new(a.x + rng.next() * slack, a.y + rng.next() * slack);
    let b = Point::new(b.x + rng.next() * slack, b.y + rng.next() * slack);
    let (nx, ny) = (-dy / len, dx / len);
    let c = Point::new((a.x + b.x) / 2.0 + nx * bow, (a.y + b.y) / 2.0 + ny * bow);
    let steps = [2, 6][(len > 24.0) as usize];
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        out.push(Point::new(
            u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
            u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
        ));
    }
}

/// A seed from the shape of `pts`, measured from their first point so moving them keeps it.
fn shape_hash(pts: &[Point]) -> u64 {
    let Some(o) = pts.first() else { return 1 };
    let rel: Vec<f32> = pts.iter().flat_map(|p| [p.x - o.x, p.y - o.y]).collect();
    hash(&rel)
}

/// FNV-1a over `vals` rounded to whole units.
fn hash(vals: &[f32]) -> u64 {
    vals.iter().fold(0xcbf2_9ce4_8422_2325, |h, v| {
        (h ^ (v.round() as i64 as u64)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A small deterministic generator (SplitMix64).
struct Rng(u64);

impl Rng {
    fn new(seed: u64, pass: u64) -> Self {
        Rng(seed ^ pass.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// The next number in `[-1, 1)`.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(x: f32) -> Vec<Prim> {
        let ink = gpui::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        vec![Prim::Rect {
            r: Rect::new(x, 10.0, 120.0, 60.0),
            fill: Some(ink),
            stroke: Some(Stroke {
                color: ink,
                width: 1.5,
                dashed: false,
            }),
            radius: 6.0,
        }]
    }

    fn first_points(p: &[Prim]) -> Vec<(f32, f32)> {
        match &p[1] {
            Prim::Path { pts, .. } => pts.iter().map(|q| (q.x, q.y)).collect(),
            _ => panic!("expected a pen stroke"),
        }
    }

    #[test]
    fn outlines_become_a_fill_and_two_steady_pen_passes() {
        let (mut a, mut b) = (boxed(0.0), boxed(300.0));
        roughen(&mut a, 0);
        roughen(&mut b, 0);
        assert_eq!(a.len(), 3, "fill plus two passes");
        assert!(matches!(
            &a[0],
            Prim::Path {
                fill: Some(_),
                stroke: None,
                ..
            }
        ));
        let moved: Vec<(f32, f32)> = first_points(&b)
            .iter()
            .map(|(x, y)| (x - 300.0, *y))
            .collect();
        for (p, q) in first_points(&a).iter().zip(&moved) {
            assert!(
                (p.0 - q.0).abs() < 1e-3 && (p.1 - q.1).abs() < 1e-3,
                "moving keeps the wobble"
            );
        }
    }
}
