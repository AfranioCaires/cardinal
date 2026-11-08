//! Geometry of the free-form shape glyphs, as polylines.
//!
//! Each [`Glyph`](cardinal_core::shapes::Glyph) is expanded by [`parts`] into one or more [`Part`]s inside a rectangle.
//! Ellipses and rounded corners are flattened to polylines, so the same geometry serves the canvas painter,
//! the SVG and PDF exports and the rail icons without any backend-specific curve support.

use cardinal_core::shapes::Glyph;
use cardinal_core::{Point, Rect};

/// One polyline of a glyph.
pub struct Part {
    pub pts: Vec<Point>,
    /// True for a polygon; false for an open stroke such as a lane divider.
    pub closed: bool,
    /// Fill with the ink color instead of the element's fill.
    pub solid: bool,
}

fn part(pts: Vec<Point>, closed: bool, solid: bool) -> Part {
    Part { pts, closed, solid }
}

fn ellipse(r: Rect) -> Vec<Point> {
    let c = r.center();
    (0..32)
        .map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            Point::new(c.x + r.w / 2.0 * a.cos(), c.y + r.h / 2.0 * a.sin())
        })
        .collect()
}

fn rounded(r: Rect, rad: f32) -> Vec<Point> {
    let rad = rad.min(r.w / 2.0).min(r.h / 2.0);
    let corners = [
        (r.right() - rad, r.y + rad, -90.0f32),
        (r.right() - rad, r.bottom() - rad, 0.0),
        (r.x + rad, r.bottom() - rad, 90.0),
        (r.x + rad, r.y + rad, 180.0),
    ];
    corners
        .iter()
        .flat_map(|&(cx, cy, start)| {
            (0..=6).map(move |i| {
                let a = (start + i as f32 * 15.0).to_radians();
                Point::new(cx + rad * a.cos(), cy + rad * a.sin())
            })
        })
        .collect()
}

fn document(r: Rect) -> Vec<Point> {
    let amp = (r.h * 0.1).min(8.0);
    let base = r.bottom() - amp;
    let mut pts = vec![Point::new(r.x, r.y), Point::new(r.right(), r.y)];
    pts.extend((0..=16).map(|i| {
        let t = i as f32 / 16.0;
        let x = r.right() - t * r.w;
        Point::new(x, base - amp * (t * std::f32::consts::TAU).sin())
    }));
    pts
}

/// Expands glyph `g` into polylines that fit `r`.
pub fn parts(g: Glyph, r: Rect) -> Vec<Part> {
    let p = Point::new;
    match g {
        Glyph::Rect | Glyph::Bare => vec![part(
            vec![
                p(r.x, r.y),
                p(r.right(), r.y),
                p(r.right(), r.bottom()),
                p(r.x, r.bottom()),
            ],
            true,
            false,
        )],
        Glyph::Rounded => vec![part(rounded(r, (r.h * 0.25).min(12.0)), true, false)],
        Glyph::Stadium => vec![part(rounded(r, r.h / 2.0), true, false)],
        Glyph::Ellipse => vec![part(ellipse(r), true, false)],
        Glyph::Dot => vec![part(ellipse(r), true, true)],
        Glyph::Bullseye => {
            let inner = r.inflate(-r.w.min(r.h) * 0.22);
            vec![
                part(ellipse(r), true, false),
                part(ellipse(inner), true, true),
            ]
        }
        Glyph::Diamond => {
            let c = r.center();
            vec![part(
                vec![
                    p(c.x, r.y),
                    p(r.right(), c.y),
                    p(c.x, r.bottom()),
                    p(r.x, c.y),
                ],
                true,
                false,
            )]
        }
        Glyph::Triangle => vec![part(
            vec![
                p(r.center().x, r.y),
                p(r.right(), r.bottom()),
                p(r.x, r.bottom()),
            ],
            true,
            false,
        )],
        Glyph::Document => vec![part(document(r), true, false)],
        Glyph::Documents => {
            let o = (r.w.min(r.h) * 0.08).max(2.0);
            let shrink = |k: f32| {
                Rect::new(
                    r.x + o * k,
                    r.y + o * (2.0 - k),
                    r.w - o * 2.0,
                    r.h - o * 2.0,
                )
            };
            vec![
                part(document(shrink(2.0)), true, false),
                part(document(shrink(1.0)), true, false),
                part(document(shrink(0.0)), true, false),
            ]
        }
        Glyph::Note => {
            let f = (r.w.min(r.h) * 0.22).min(14.0);
            vec![
                part(
                    vec![
                        p(r.x, r.y),
                        p(r.right() - f, r.y),
                        p(r.right(), r.y + f),
                        p(r.right(), r.bottom()),
                        p(r.x, r.bottom()),
                    ],
                    true,
                    false,
                ),
                part(
                    vec![
                        p(r.right() - f, r.y),
                        p(r.right() - f, r.y + f),
                        p(r.right(), r.y + f),
                    ],
                    false,
                    false,
                ),
            ]
        }
        Glyph::Bar => vec![part(
            vec![
                p(r.x, r.y),
                p(r.right(), r.y),
                p(r.right(), r.bottom()),
                p(r.x, r.bottom()),
            ],
            true,
            true,
        )],
        Glyph::Lane => {
            let strip = LANE_STRIP.min(r.h / 3.0);
            vec![
                part(
                    vec![
                        p(r.x, r.y),
                        p(r.right(), r.y),
                        p(r.right(), r.bottom()),
                        p(r.x, r.bottom()),
                    ],
                    true,
                    false,
                ),
                part(
                    vec![p(r.x, r.y + strip), p(r.right(), r.y + strip)],
                    false,
                    false,
                ),
            ]
        }
    }
}

/// Height of a swimlane's header strip, in diagram units; limited to a third of the lane height for short lanes.
pub const LANE_STRIP: f32 = 26.0;

/// The area where the shape's label goes, or `None` for glyphs that carry no text (dots, bullseyes and bars).
pub fn label_rect(g: Glyph, r: Rect) -> Option<Rect> {
    match g {
        Glyph::Dot | Glyph::Bullseye | Glyph::Bar => None,
        Glyph::Lane => Some(Rect::new(
            r.x + 8.0,
            r.y,
            r.w - 16.0,
            LANE_STRIP.min(r.h / 3.0),
        )),
        Glyph::Diamond => Some(r.inflate(-r.w * 0.15)),
        Glyph::Document | Glyph::Documents => {
            Some(Rect::new(r.x + 4.0, r.y + 2.0, r.w - 8.0, r.h * 0.8 - 4.0))
        }
        _ => Some(r.inflate(-4.0)),
    }
}

/// Where to draw the glyph inside the 18x18 rail icon grid so that every glyph has similar visual weight.
pub fn icon_rect(g: Glyph) -> Rect {
    match g {
        Glyph::Bar => Rect::new(2.0, 7.0, 14.0, 4.0),
        Glyph::Dot | Glyph::Bullseye | Glyph::Ellipse | Glyph::Triangle => {
            Rect::new(3.0, 3.0, 12.0, 12.0)
        }
        Glyph::Diamond => Rect::new(1.5, 4.0, 15.0, 10.0),
        _ => Rect::new(2.0, 3.5, 14.0, 11.0),
    }
}
