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
    /// Stroke with a dash pattern, such as the body of a lifeline.
    pub dashed: bool,
}

pub(super) fn part(pts: Vec<Point>, closed: bool, solid: bool) -> Part {
    Part {
        pts,
        closed,
        solid,
        dashed: false,
    }
}

pub(super) fn stroke_only(pts: Vec<Point>) -> Part {
    part(pts, false, false)
}

pub(super) fn rect(rect: Rect) -> Vec<Point> {
    vec![
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.right(), rect.bottom()),
        Point::new(rect.x, rect.bottom()),
    ]
}

/// Height of the band under an actor's figure that holds its name.
fn actor_band(rect: Rect) -> f32 {
    (rect.h * 0.2).min(18.0)
}

/// Height of a package's tab.
fn package_tab(rect: Rect) -> f32 {
    (rect.h * 0.25).min(16.0)
}

fn lifeline_head(rect: Rect) -> f32 {
    cardinal_core::uml::lifeline_head(rect.h)
}

/// Width and height of a combined fragment's operator tag, wide enough for `chars` characters of the
/// operator and guard (`loop [retry]`) but at most 60% of the frame.
fn fragment_tag(rect: Rect, chars: usize) -> (f32, f32) {
    let w = (chars as f32 * 7.0 + 24.0).max(40.0).min(rect.w * 0.6);
    (w, (rect.h * 0.3).min(20.0))
}

/// The parts of a combined fragment whose tag holds `chars` characters, and the rectangle of the tag text.
pub fn fragment(r: Rect, chars: usize) -> (Vec<Part>, Rect) {
    let (tw, th) = fragment_tag(r, chars);
    let cut = th * 0.4;
    let p = Point::new;
    let parts = vec![
        part(rect(r), true, false),
        stroke_only(vec![
            p(r.x, r.y + th),
            p(r.x + tw - cut, r.y + th),
            p(r.x + tw, r.y + th - cut),
            p(r.x + tw, r.y),
        ]),
    ];
    (parts, Rect::new(r.x + 6.0, r.y, tw - 10.0, th))
}

pub(super) fn ellipse(rect: Rect) -> Vec<Point> {
    rect.ellipse_points(32)
}

/// Corner radius of a [`Glyph::Rounded`] shape filling `r`.
pub fn rounded_radius(rect: Rect) -> f32 {
    (rect.h * 0.25).min(12.0)
}

pub(super) fn diamond(rect: Rect) -> Vec<Point> {
    rect.diamond().to_vec()
}

/// Width of the band on the left of a BPMN pool or lane that holds its name.
pub const BPMN_BAND: f32 = 30.0;

pub(super) fn rounded(rect: Rect, rad: f32) -> Vec<Point> {
    let rad = rad.min(rect.w / 2.0).min(rect.h / 2.0);
    let corners = [
        (rect.right() - rad, rect.y + rad, -90.0f32),
        (rect.right() - rad, rect.bottom() - rad, 0.0),
        (rect.x + rad, rect.bottom() - rad, 90.0),
        (rect.x + rad, rect.y + rad, 180.0),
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

/// Height of the elliptic top of a cylinder.
fn cylinder_cap(rect: Rect) -> f32 {
    (rect.h * 0.15).min(14.0)
}

/// A cylinder: the body (sides and bottom arc) and the full top ellipse, drawn over it.
fn cylinder(rect: Rect) -> Vec<Part> {
    let ry = cylinder_cap(rect) / 2.0;
    let (rx, cx) = (rect.w / 2.0, rect.x + rect.w / 2.0);
    let arc = |cy: f32, from: f32, to: f32| {
        (0..=16).map(move |i| {
            let a = from + (to - from) * i as f32 / 16.0;
            Point::new(cx + rx * a.cos(), cy + ry * a.sin())
        })
    };
    let pi = std::f32::consts::PI;
    let mut body: Vec<Point> = arc(rect.bottom() - ry, pi, 0.0).collect();
    body.extend(arc(rect.y + ry, 0.0, -pi));
    let top = Rect::new(rect.x, rect.y, rect.w, ry * 2.0);
    vec![part(body, true, false), part(ellipse(top), true, false)]
}

fn hexagon(rect: Rect) -> Vec<Point> {
    let s = (rect.w * 0.2).min(rect.h * 0.5);
    let cy = rect.y + rect.h / 2.0;
    vec![
        Point::new(rect.x + s, rect.y),
        Point::new(rect.right() - s, rect.y),
        Point::new(rect.right(), cy),
        Point::new(rect.right() - s, rect.bottom()),
        Point::new(rect.x + s, rect.bottom()),
        Point::new(rect.x, cy),
    ]
}

/// Width and height of the two tabs of a UML component.
fn component_jetty(rect: Rect) -> (f32, f32) {
    ((rect.w * 0.2).min(20.0), (rect.h * 0.2).min(10.0))
}

/// A UML component: the body, then two tabs centered on its left edge at a third and two thirds of its height.
fn component(r: Rect) -> Vec<Part> {
    let (jw, jh) = component_jetty(r);
    let body = Rect::new(r.x + jw / 2.0, r.y, r.w - jw / 2.0, r.h);
    let tab = |k: f32| {
        part(
            rect(Rect::new(r.x, r.y + r.h * k - jh / 2.0, jw, jh)),
            true,
            false,
        )
    };
    vec![
        part(rect(body), true, false),
        tab(1.0 / 3.0),
        tab(2.0 / 3.0),
    ]
}

/// Depth of a cube: how far its back face is offset up and to the right.
fn cube_depth(rect: Rect) -> f32 {
    (rect.w.min(rect.h) * 0.25).min(20.0)
}

/// A cube: the outline of front, top and right faces, then the three edges that meet at the near top-right corner.
fn cube(rect: Rect) -> Vec<Part> {
    let d = cube_depth(rect);
    let p = Point::new;
    let outline = vec![
        p(rect.x, rect.y + d),
        p(rect.x + d, rect.y),
        p(rect.right(), rect.y),
        p(rect.right(), rect.bottom() - d),
        p(rect.right() - d, rect.bottom()),
        p(rect.x, rect.bottom()),
    ];
    let corner = p(rect.right() - d, rect.y + d);
    vec![
        part(outline, true, false),
        stroke_only(vec![p(rect.x, rect.y + d), corner, p(rect.right(), rect.y)]),
        stroke_only(vec![corner, p(rect.right() - d, rect.bottom())]),
    ]
}

/// An ellipse whose radius swells into eight bumps.
fn cloud(rect: Rect) -> Vec<Point> {
    let point = rect.center();
    (0..96)
        .map(|i| {
            let a = i as f32 / 96.0 * std::f32::consts::TAU;
            let k = 0.86 + 0.14 * (a * 4.0).sin().abs();
            Point::new(
                point.x + rect.w / 2.0 * k * a.cos(),
                point.y + rect.h / 2.0 * k * a.sin(),
            )
        })
        .collect()
}

fn document(rect: Rect) -> Vec<Point> {
    let amp = (rect.h * 0.1).min(8.0);
    let base = rect.bottom() - amp;
    let mut pts = vec![Point::new(rect.x, rect.y), Point::new(rect.right(), rect.y)];
    pts.extend((0..=16).map(|i| {
        let t = i as f32 / 16.0;
        let x = rect.right() - t * rect.w;
        Point::new(x, base - amp * (t * std::f32::consts::TAU).sin())
    }));
    pts
}

/// Where a tile's icon sits: a square centered near the top of the tile, with the label below it.
pub(crate) fn tile_icon(rect: Rect) -> Rect {
    let s = (rect.h * 0.42).min(rect.w * 0.5).min(32.0);
    Rect::new(
        rect.center().x - s / 2.0,
        rect.y + (rect.h * 0.1).min(10.0),
        s,
        s,
    )
}

/// Tiles no bigger than this are drawn as their bare icon, as on the tool rail.
pub(crate) const BARE_TILE: f32 = 24.0;

/// The avatar circle of an org chart card filling `r`, at its left end.
pub fn avatar(rect: Rect) -> Rect {
    let s = 32.0f32.min(rect.h - 12.0).max(rect.h * 0.5);
    Rect::new(
        rect.x + 10.0f32.min(rect.w * 0.08),
        rect.center().y - s / 2.0,
        s,
        s,
    )
}

/// The head of a C4 person filling `r`, centered at its top.
pub fn c4_head(rect: Rect) -> Rect {
    let d = (rect.w.min(rect.h) * 0.36).min(56.0);
    Rect::new(rect.center().x - d / 2.0, rect.y, d, d)
}

/// The box of a C4 person filling `r`, below its head and overlapped by it.
fn c4_body(r: Rect) -> Rect {
    let rect = c4_head(r);
    let top = rect.y + rect.h * 0.78;
    Rect::new(r.x, top, r.w, r.bottom() - top)
}

/// The status dot of a feature tree node filling `r`, near its left end.
pub fn status_dot(rect: Rect) -> Rect {
    let s = 10.0f32.min(rect.h * 0.4);
    Rect::new(
        rect.x + 10.0f32.min(rect.w * 0.1),
        rect.center().y - s / 2.0,
        s,
        s,
    )
}

/// Corner radius of an org chart card filling `r`.
pub fn card_radius(rect: Rect) -> f32 {
    6.0f32.min(rect.h * 0.15)
}

/// Expands glyph `g` into polylines that fit `r`.
pub fn parts(glyph: Glyph, r: Rect) -> Vec<Part> {
    let p = Point::new;
    match glyph {
        Glyph::Sticky(_) => vec![part(rect(r), true, false)],
        Glyph::Frame => vec![part(rect(r), false, false)],
        Glyph::Bpmn(b) => {
            use cardinal_core::shapes::Bpmn;
            let pts = match b {
                Bpmn::Start | Bpmn::Intermediate | Bpmn::End => ellipse(r),
                Bpmn::Gateway => diamond(r),
                Bpmn::Task | Bpmn::Subprocess => rounded(r, 10.0f32.min(r.h * 0.2)),
                Bpmn::DataObject | Bpmn::Pool | Bpmn::Lane => rect(r),
            };
            vec![part(pts, true, false)]
        }
        Glyph::Dfd(cardinal_core::shapes::Dfd::Process) => {
            vec![part(rounded(r, 10.0f32.min(r.h * 0.15)), true, false)]
        }
        Glyph::Dfd(cardinal_core::shapes::Dfd::Bubble) => vec![part(ellipse(r), true, false)],
        Glyph::Dfd(_) => vec![part(rect(r), true, false)],
        Glyph::C4(cardinal_core::shapes::C4::Person) => vec![
            part(rounded(c4_body(r), 16.0f32.min(r.h * 0.15)), true, false),
            part(ellipse(c4_head(r)), true, false),
        ],
        Glyph::C4(cardinal_core::shapes::C4::Database) => cylinder(r),
        Glyph::C4(cardinal_core::shapes::C4::Boundary) => {
            let mut frame = part(rect(r), true, false);
            frame.dashed = true;
            vec![frame]
        }
        Glyph::C4(_) => vec![part(rounded(r, 8.0f32.min(r.h * 0.1)), true, false)],
        Glyph::Device(d) => super::devices::parts(d, r),
        Glyph::Zone => super::devices::zone(r),
        Glyph::Feature => vec![
            part(rounded(r, rounded_radius(r)), true, false),
            part(ellipse(status_dot(r)), true, true),
        ],
        Glyph::Person => vec![
            part(rounded(r, card_radius(r)), true, false),
            part(ellipse(avatar(r)), true, false),
        ],
        Glyph::Ui(w) => super::widgets::parts(
            w,
            r,
            [super::widgets::SAMPLE_TABS, super::widgets::SAMPLE_TABLE]
                [(w == cardinal_core::shapes::Widget::Table) as usize],
            cardinal_core::shapes::UI_ICONS[0],
        ),
        Glyph::Tile(i) if r.w <= BARE_TILE => super::icons::icon(i, r),
        Glyph::Tile(i) => {
            let mut out = vec![part(rounded(r, (r.h * 0.12).min(10.0)), true, false)];
            out.extend(super::icons::icon(i, tile_icon(r)));
            out
        }
        Glyph::Service => vec![part(rounded(r, (r.h * 0.12).min(8.0)), true, false)],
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
        Glyph::Rounded => vec![part(rounded(r, rounded_radius(r)), true, false)],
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
            let point = r.center();
            vec![part(
                vec![
                    p(point.x, r.y),
                    p(r.right(), point.y),
                    p(point.x, r.bottom()),
                    p(r.x, point.y),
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
        Glyph::Cylinder => cylinder(r),
        Glyph::Hexagon => vec![part(hexagon(r), true, false)],
        Glyph::Cloud => vec![part(cloud(r), true, false)],
        Glyph::Component => component(r),
        Glyph::Cube => cube(r),
        Glyph::Line => vec![stroke_only(vec![
            p(r.x, r.center().y),
            p(r.right(), r.center().y),
        ])],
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
        Glyph::Class => vec![
            part(rect(r), true, false),
            stroke_only(vec![p(r.x, r.y + r.h * 0.3), p(r.right(), r.y + r.h * 0.3)]),
            stroke_only(vec![
                p(r.x, r.y + r.h * 0.62),
                p(r.right(), r.y + r.h * 0.62),
            ]),
        ],
        Glyph::Actor => {
            let f = Rect::new(r.x, r.y, r.w, r.h - actor_band(r));
            let head = f.w.min(f.h * 0.28);
            let c = f.center().x;
            let neck = f.y + head;
            let hip = f.y + f.h * 0.62;
            let arms = f.y + f.h * 0.4;
            vec![
                part(
                    ellipse(Rect::new(c - head / 2.0, f.y, head, head)),
                    true,
                    false,
                ),
                stroke_only(vec![p(c, neck), p(c, hip)]),
                stroke_only(vec![p(f.x, arms), p(f.right(), arms)]),
                stroke_only(vec![
                    p(f.x, f.bottom()),
                    p(c, hip),
                    p(f.right(), f.bottom()),
                ]),
            ]
        }
        Glyph::Package => {
            let tab = package_tab(r);
            vec![
                part(rect(Rect::new(r.x, r.y, r.w * 0.4, tab)), true, false),
                part(rect(Rect::new(r.x, r.y + tab, r.w, r.h - tab)), true, false),
            ]
        }
        Glyph::Boundary => vec![part(rect(r), true, false)],
        Glyph::Lifeline => {
            let head = lifeline_head(r);
            let c = r.center().x;
            vec![
                part(rect(Rect::new(r.x, r.y, r.w, head)), true, false),
                Part {
                    dashed: true,
                    ..stroke_only(vec![p(c, r.y + head), p(c, r.bottom())])
                },
            ]
        }
        Glyph::Fragment => fragment(r, 3).0,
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
///
/// An actor's name sits in a band at the bottom of its bounds, wider than the figure so that long names fit.
pub fn label_rect(glyph: Glyph, r: Rect) -> Option<Rect> {
    match glyph {
        Glyph::Dot | Glyph::Bullseye | Glyph::Bar => None,
        Glyph::Lane => Some(Rect::new(
            r.x + 8.0,
            r.y,
            r.w - 16.0,
            LANE_STRIP.min(r.h / 3.0),
        )),
        Glyph::Diamond => Some(r.inflate(-r.w * 0.15)),
        Glyph::Actor => {
            let band = actor_band(r);
            Some(Rect::new(r.x - 40.0, r.bottom() - band, r.w + 80.0, band))
        }
        Glyph::Service => Some(Rect::new(r.x - 40.0, r.bottom() + 4.0, r.w + 80.0, 18.0)),
        Glyph::Package => Some(Rect::new(
            r.x + 8.0,
            r.y + package_tab(r) + 4.0,
            r.w - 16.0,
            18.0,
        )),
        Glyph::Boundary => Some(Rect::new(r.x + 8.0, r.y + 4.0, r.w - 16.0, 22.0)),
        Glyph::Lifeline => Some(Rect::new(r.x, r.y, r.w, lifeline_head(r)).inflate(-4.0)),
        Glyph::Fragment => Some(fragment(r, 3).1),
        Glyph::Document | Glyph::Documents => {
            Some(Rect::new(r.x + 4.0, r.y + 2.0, r.w - 8.0, r.h * 0.8 - 4.0))
        }
        Glyph::Cylinder => {
            let cap = cylinder_cap(r);
            Some(Rect::new(
                r.x + 4.0,
                r.y + cap + 2.0,
                r.w - 8.0,
                r.h - cap - 6.0,
            ))
        }
        Glyph::Hexagon => Some(r.inflate(-r.w * 0.12)),
        Glyph::Cloud => Some(r.inflate(-r.w * 0.15)),
        Glyph::Component => {
            let (jw, _) = component_jetty(r);
            Some(Rect::new(r.x + jw, r.y, r.w - jw, r.h).inflate(-4.0))
        }
        Glyph::Cube => {
            let d = cube_depth(r);
            Some(Rect::new(r.x, r.y + d, r.w - d, r.h - d).inflate(-4.0))
        }
        Glyph::Ui(w) => Some(super::widgets::label_rect(w, r)),
        Glyph::Dfd(_) | Glyph::Sticky(_) => Some(r.inflate(-8.0)),
        Glyph::Bpmn(b) => {
            use cardinal_core::shapes::Bpmn;
            Some(match b {
                Bpmn::Start | Bpmn::Intermediate | Bpmn::End | Bpmn::DataObject => {
                    Rect::new(r.x - 42.0, r.bottom() + 4.0, r.w + 84.0, 32.0)
                }
                Bpmn::Gateway => Rect::new(r.x - 45.0, r.y - 38.0, r.w + 90.0, 32.0),
                Bpmn::Task | Bpmn::Subprocess => r.inflate(-10.0),
                Bpmn::Pool | Bpmn::Lane => Rect::new(r.x, r.y, BPMN_BAND.min(r.w / 3.0), r.h),
            })
        }
        Glyph::C4(cardinal_core::shapes::C4::Person) => Some(c4_body(r).inflate(-8.0)),
        Glyph::C4(cardinal_core::shapes::C4::Database) => {
            let cap = cylinder_cap(r);
            Some(Rect::new(
                r.x + 8.0,
                r.y + cap + 4.0,
                r.w - 16.0,
                r.h - cap * 1.5 - 8.0,
            ))
        }
        Glyph::C4(cardinal_core::shapes::C4::Boundary) => Some(Rect::new(
            r.x + 10.0,
            r.bottom() - 38.0,
            (r.w - 20.0).max(0.0),
            32.0,
        )),
        Glyph::C4(_) => Some(r.inflate(-8.0)),
        Glyph::Device(_) => Some(super::devices::device_label(r)),
        Glyph::Zone => Some(super::devices::zone_label(r)),
        Glyph::Feature => {
            let dot = status_dot(r);
            Some(Rect::new(
                dot.right() + 6.0,
                r.y,
                r.right() - dot.right() - 12.0,
                r.h,
            ))
        }
        Glyph::Person => {
            let rect = avatar(r);
            Some(Rect::new(
                rect.right() + 8.0,
                r.y + 4.0,
                r.right() - rect.right() - 12.0,
                r.h - 8.0,
            ))
        }
        Glyph::Tile(_) => {
            let top = tile_icon(r).bottom() + 2.0;
            Some(Rect::new(r.x + 4.0, top, r.w - 8.0, r.bottom() - top - 4.0))
        }
        _ => Some(r.inflate(-4.0)),
    }
}

/// Where to draw the glyph inside the 18x18 rail icon grid so that every glyph has similar visual weight.
pub fn icon_rect(glyph: Glyph) -> Rect {
    match glyph {
        Glyph::Bar => Rect::new(2.0, 7.0, 14.0, 4.0),
        Glyph::Dot | Glyph::Bullseye | Glyph::Ellipse | Glyph::Triangle => {
            Rect::new(3.0, 3.0, 12.0, 12.0)
        }
        Glyph::Diamond => Rect::new(1.5, 4.0, 15.0, 10.0),
        Glyph::Actor => Rect::new(4.5, 1.5, 9.0, 16.0),
        Glyph::Lifeline => Rect::new(4.0, 1.5, 10.0, 15.0),
        Glyph::Class => Rect::new(3.0, 2.0, 12.0, 14.0),
        Glyph::Tile(_) => Rect::new(1.5, 1.5, 15.0, 15.0),
        _ => Rect::new(2.0, 3.5, 14.0, 11.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_fits_its_rail_icon_and_a_canvas_box() {
        for d in cardinal_core::shapes::SHAPES {
            for r in [icon_rect(d.glyph), Rect::new(0.0, 0.0, d.size.0, d.size.1)] {
                assert!(!parts(d.glyph, r).is_empty(), "{}", d.id);
                let _ = label_rect(d.glyph, r);
            }
        }
        let (_, tag) = fragment(icon_rect(Glyph::Fragment), 40);
        assert!(tag.w.is_finite());
    }
}
