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
pub fn fragment(bounds: Rect, chars: usize) -> (Vec<Part>, Rect) {
    let (tw, th) = fragment_tag(bounds, chars);
    let cut = th * 0.4;
    let at = Point::new;
    let parts = vec![
        part(rect(bounds), true, false),
        stroke_only(vec![
            at(bounds.x, bounds.y + th),
            at(bounds.x + tw - cut, bounds.y + th),
            at(bounds.x + tw, bounds.y + th - cut),
            at(bounds.x + tw, bounds.y),
        ]),
    ];
    (parts, Rect::new(bounds.x + 6.0, bounds.y, tw - 10.0, th))
}

pub(super) fn ellipse(rect: Rect) -> Vec<Point> {
    rect.ellipse_points(32)
}

/// Corner radius of a [`Glyph::Rounded`] shape filling `rect`.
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
                let angle = (start + i as f32 * 15.0).to_radians();
                Point::new(cx + rad * angle.cos(), cy + rad * angle.sin())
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
            let angle = from + (to - from) * i as f32 / 16.0;
            Point::new(cx + rx * angle.cos(), cy + ry * angle.sin())
        })
    };
    let pi = std::f32::consts::PI;
    let mut body: Vec<Point> = arc(rect.bottom() - ry, pi, 0.0).collect();
    body.extend(arc(rect.y + ry, 0.0, -pi));
    let top = Rect::new(rect.x, rect.y, rect.w, ry * 2.0);
    vec![part(body, true, false), part(ellipse(top), true, false)]
}

fn hexagon(rect: Rect) -> Vec<Point> {
    let inset = (rect.w * 0.2).min(rect.h * 0.5);
    let cy = rect.y + rect.h / 2.0;
    vec![
        Point::new(rect.x + inset, rect.y),
        Point::new(rect.right() - inset, rect.y),
        Point::new(rect.right(), cy),
        Point::new(rect.right() - inset, rect.bottom()),
        Point::new(rect.x + inset, rect.bottom()),
        Point::new(rect.x, cy),
    ]
}

fn parallelogram(rect: Rect) -> Vec<Point> {
    let slant = (rect.w * 0.2).min(rect.h * 0.5);
    vec![
        Point::new(rect.x + slant, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.right() - slant, rect.bottom()),
        Point::new(rect.x, rect.bottom()),
    ]
}

fn trapezoid(rect: Rect) -> Vec<Point> {
    let slant = (rect.w * 0.2).min(rect.h * 0.5);
    vec![
        Point::new(rect.x + slant, rect.y),
        Point::new(rect.right() - slant, rect.y),
        Point::new(rect.right(), rect.bottom()),
        Point::new(rect.x, rect.bottom()),
    ]
}

/// A five-pointed star whose outer points touch the top, left and right of `rect`, stretched to fill it.
fn star(rect: Rect) -> Vec<Point> {
    let center = rect.center();
    let (outer_x, outer_y) = (rect.w / 2.0, rect.h / 2.0);
    let (inner_x, inner_y) = (outer_x * 0.382, outer_y * 0.382);
    (0..10)
        .map(|i| {
            let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            let (radius_x, radius_y) = if i % 2 == 0 {
                (outer_x, outer_y)
            } else {
                (inner_x, inner_y)
            };
            Point::new(
                center.x + radius_x * angle.cos(),
                center.y + radius_y * angle.sin(),
            )
        })
        .collect()
}

/// Width and height of the two tabs of a UML component.
fn component_jetty(rect: Rect) -> (f32, f32) {
    ((rect.w * 0.2).min(20.0), (rect.h * 0.2).min(10.0))
}

/// A UML component: the body, then two tabs centered on its left edge at a third and two thirds of its height.
fn component(bounds: Rect) -> Vec<Part> {
    let (jw, jh) = component_jetty(bounds);
    let body = Rect::new(bounds.x + jw / 2.0, bounds.y, bounds.w - jw / 2.0, bounds.h);
    let tab = |k: f32| {
        part(
            rect(Rect::new(
                bounds.x,
                bounds.y + bounds.h * k - jh / 2.0,
                jw,
                jh,
            )),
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
    let depth = cube_depth(rect);
    let at = Point::new;
    let outline = vec![
        at(rect.x, rect.y + depth),
        at(rect.x + depth, rect.y),
        at(rect.right(), rect.y),
        at(rect.right(), rect.bottom() - depth),
        at(rect.right() - depth, rect.bottom()),
        at(rect.x, rect.bottom()),
    ];
    let corner = at(rect.right() - depth, rect.y + depth);
    vec![
        part(outline, true, false),
        stroke_only(vec![
            at(rect.x, rect.y + depth),
            corner,
            at(rect.right(), rect.y),
        ]),
        stroke_only(vec![corner, at(rect.right() - depth, rect.bottom())]),
    ]
}

/// An ellipse whose radius swells into eight bumps.
fn cloud(rect: Rect) -> Vec<Point> {
    let point = rect.center();
    (0..96)
        .map(|i| {
            let angle = i as f32 / 96.0 * std::f32::consts::TAU;
            let scale = 0.86 + 0.14 * (angle * 4.0).sin().abs();
            Point::new(
                point.x + rect.w / 2.0 * scale * angle.cos(),
                point.y + rect.h / 2.0 * scale * angle.sin(),
            )
        })
        .collect()
}

fn document(rect: Rect) -> Vec<Point> {
    let amp = (rect.h * 0.1).min(8.0);
    let base = rect.bottom() - amp;
    let mut pts = vec![Point::new(rect.x, rect.y), Point::new(rect.right(), rect.y)];
    pts.extend((0..=16).map(|i| {
        let progress = i as f32 / 16.0;
        let x = rect.right() - progress * rect.w;
        Point::new(x, base - amp * (progress * std::f32::consts::TAU).sin())
    }));
    pts
}

/// Where a tile's icon sits: a square centered near the top of the tile, with the label below it.
pub(crate) fn tile_icon(rect: Rect) -> Rect {
    let side = (rect.h * 0.42).min(rect.w * 0.5).min(32.0);
    Rect::new(
        rect.center().x - side / 2.0,
        rect.y + (rect.h * 0.1).min(10.0),
        side,
        side,
    )
}

/// Tiles no bigger than this are drawn as their bare icon, as on the tool rail.
pub(crate) const BARE_TILE: f32 = 24.0;

/// The avatar circle of an org chart card filling `rect`, at its left end.
pub fn avatar(rect: Rect) -> Rect {
    let side = 32.0f32.min(rect.h - 12.0).max(rect.h * 0.5);
    Rect::new(
        rect.x + 10.0f32.min(rect.w * 0.08),
        rect.center().y - side / 2.0,
        side,
        side,
    )
}

/// The head of a C4 person filling `rect`, centered at its top.
pub fn c4_head(rect: Rect) -> Rect {
    let diameter = (rect.w.min(rect.h) * 0.36).min(56.0);
    Rect::new(rect.center().x - diameter / 2.0, rect.y, diameter, diameter)
}

/// The box of a C4 person filling `bounds`, below its head and overlapped by it.
fn c4_body(bounds: Rect) -> Rect {
    let rect = c4_head(bounds);
    let top = rect.y + rect.h * 0.78;
    Rect::new(bounds.x, top, bounds.w, bounds.bottom() - top)
}

/// The status dot of a feature tree node filling `rect`, near its left end.
pub fn status_dot(rect: Rect) -> Rect {
    let side = 10.0f32.min(rect.h * 0.4);
    Rect::new(
        rect.x + 10.0f32.min(rect.w * 0.1),
        rect.center().y - side / 2.0,
        side,
        side,
    )
}

/// Corner radius of an org chart card filling `rect`.
pub fn card_radius(rect: Rect) -> f32 {
    6.0f32.min(rect.h * 0.15)
}

/// Expands glyph `glyph` into polylines that fit `bounds`.
pub fn parts(glyph: Glyph, bounds: Rect) -> Vec<Part> {
    let at = Point::new;
    match glyph {
        Glyph::Sticky(_) => vec![part(rect(bounds), true, false)],
        Glyph::Frame => vec![part(rect(bounds), false, false)],
        Glyph::Bpmn(bpmn) => {
            use cardinal_core::shapes::Bpmn;
            let pts = match bpmn {
                Bpmn::Start | Bpmn::Intermediate | Bpmn::End => ellipse(bounds),
                Bpmn::Gateway => diamond(bounds),
                Bpmn::Task | Bpmn::Subprocess => rounded(bounds, 10.0f32.min(bounds.h * 0.2)),
                Bpmn::DataObject | Bpmn::Pool | Bpmn::Lane => rect(bounds),
            };
            vec![part(pts, true, false)]
        }
        Glyph::Dfd(cardinal_core::shapes::Dfd::Process) => {
            vec![part(
                rounded(bounds, 10.0f32.min(bounds.h * 0.15)),
                true,
                false,
            )]
        }
        Glyph::Dfd(cardinal_core::shapes::Dfd::Bubble) => vec![part(ellipse(bounds), true, false)],
        Glyph::Dfd(_) => vec![part(rect(bounds), true, false)],
        Glyph::C4(cardinal_core::shapes::C4::Person) => vec![
            part(
                rounded(c4_body(bounds), 16.0f32.min(bounds.h * 0.15)),
                true,
                false,
            ),
            part(ellipse(c4_head(bounds)), true, false),
        ],
        Glyph::C4(cardinal_core::shapes::C4::Database) => cylinder(bounds),
        Glyph::C4(cardinal_core::shapes::C4::Boundary) => {
            let mut frame = part(rect(bounds), true, false);
            frame.dashed = true;
            vec![frame]
        }
        Glyph::C4(_) => vec![part(
            rounded(bounds, 8.0f32.min(bounds.h * 0.1)),
            true,
            false,
        )],
        Glyph::Device(device) => super::devices::parts(device, bounds),
        Glyph::Zone => super::devices::zone(bounds),
        Glyph::Feature => vec![
            part(rounded(bounds, rounded_radius(bounds)), true, false),
            part(ellipse(status_dot(bounds)), true, true),
        ],
        Glyph::Person => vec![
            part(rounded(bounds, card_radius(bounds)), true, false),
            part(ellipse(avatar(bounds)), true, false),
        ],
        Glyph::Ui(w) => super::widgets::parts(
            w,
            bounds,
            [super::widgets::SAMPLE_TABS, super::widgets::SAMPLE_TABLE]
                [(w == cardinal_core::shapes::Widget::Table) as usize],
            cardinal_core::shapes::UI_ICONS[0],
        ),
        Glyph::Tile(i) if bounds.w <= BARE_TILE => super::icons::icon(i, bounds),
        Glyph::Tile(i) => {
            let mut out = vec![part(
                rounded(bounds, (bounds.h * 0.12).min(10.0)),
                true,
                false,
            )];
            out.extend(super::icons::icon(i, tile_icon(bounds)));
            out
        }
        Glyph::Service => vec![part(
            rounded(bounds, (bounds.h * 0.12).min(8.0)),
            true,
            false,
        )],
        Glyph::Rect | Glyph::Bare => vec![part(
            vec![
                at(bounds.x, bounds.y),
                at(bounds.right(), bounds.y),
                at(bounds.right(), bounds.bottom()),
                at(bounds.x, bounds.bottom()),
            ],
            true,
            false,
        )],
        Glyph::Rounded => vec![part(rounded(bounds, rounded_radius(bounds)), true, false)],
        Glyph::Stadium => vec![part(rounded(bounds, bounds.h / 2.0), true, false)],
        Glyph::Ellipse => vec![part(ellipse(bounds), true, false)],
        Glyph::Dot => vec![part(ellipse(bounds), true, true)],
        Glyph::Bullseye => {
            let inner = bounds.inflate(-bounds.w.min(bounds.h) * 0.22);
            vec![
                part(ellipse(bounds), true, false),
                part(ellipse(inner), true, true),
            ]
        }
        Glyph::Diamond => {
            let point = bounds.center();
            vec![part(
                vec![
                    at(point.x, bounds.y),
                    at(bounds.right(), point.y),
                    at(point.x, bounds.bottom()),
                    at(bounds.x, point.y),
                ],
                true,
                false,
            )]
        }
        Glyph::Triangle => vec![part(
            vec![
                at(bounds.center().x, bounds.y),
                at(bounds.right(), bounds.bottom()),
                at(bounds.x, bounds.bottom()),
            ],
            true,
            false,
        )],
        Glyph::Document => vec![part(document(bounds), true, false)],
        Glyph::Cylinder => cylinder(bounds),
        Glyph::Hexagon => vec![part(hexagon(bounds), true, false)],
        Glyph::Parallelogram => vec![part(parallelogram(bounds), true, false)],
        Glyph::Trapezoid => vec![part(trapezoid(bounds), true, false)],
        Glyph::Star => vec![part(star(bounds), true, false)],
        Glyph::Cloud => vec![part(cloud(bounds), true, false)],
        Glyph::Component => component(bounds),
        Glyph::Cube => cube(bounds),
        Glyph::Line => vec![stroke_only(vec![
            at(bounds.x, bounds.center().y),
            at(bounds.right(), bounds.center().y),
        ])],
        Glyph::Documents => {
            let offset = (bounds.w.min(bounds.h) * 0.08).max(2.0);
            let shrink = |k: f32| {
                Rect::new(
                    bounds.x + offset * k,
                    bounds.y + offset * (2.0 - k),
                    bounds.w - offset * 2.0,
                    bounds.h - offset * 2.0,
                )
            };
            vec![
                part(document(shrink(2.0)), true, false),
                part(document(shrink(1.0)), true, false),
                part(document(shrink(0.0)), true, false),
            ]
        }
        Glyph::Note => {
            let fold = (bounds.w.min(bounds.h) * 0.22).min(14.0);
            vec![
                part(
                    vec![
                        at(bounds.x, bounds.y),
                        at(bounds.right() - fold, bounds.y),
                        at(bounds.right(), bounds.y + fold),
                        at(bounds.right(), bounds.bottom()),
                        at(bounds.x, bounds.bottom()),
                    ],
                    true,
                    false,
                ),
                part(
                    vec![
                        at(bounds.right() - fold, bounds.y),
                        at(bounds.right() - fold, bounds.y + fold),
                        at(bounds.right(), bounds.y + fold),
                    ],
                    false,
                    false,
                ),
            ]
        }
        Glyph::Bar => vec![part(
            vec![
                at(bounds.x, bounds.y),
                at(bounds.right(), bounds.y),
                at(bounds.right(), bounds.bottom()),
                at(bounds.x, bounds.bottom()),
            ],
            true,
            true,
        )],
        Glyph::Class => vec![
            part(rect(bounds), true, false),
            stroke_only(vec![
                at(bounds.x, bounds.y + bounds.h * 0.3),
                at(bounds.right(), bounds.y + bounds.h * 0.3),
            ]),
            stroke_only(vec![
                at(bounds.x, bounds.y + bounds.h * 0.62),
                at(bounds.right(), bounds.y + bounds.h * 0.62),
            ]),
        ],
        Glyph::Actor => {
            let figure = Rect::new(bounds.x, bounds.y, bounds.w, bounds.h - actor_band(bounds));
            let head = figure.w.min(figure.h * 0.28);
            let center = figure.center().x;
            let neck = figure.y + head;
            let hip = figure.y + figure.h * 0.62;
            let arms = figure.y + figure.h * 0.4;
            vec![
                part(
                    ellipse(Rect::new(center - head / 2.0, figure.y, head, head)),
                    true,
                    false,
                ),
                stroke_only(vec![at(center, neck), at(center, hip)]),
                stroke_only(vec![at(figure.x, arms), at(figure.right(), arms)]),
                stroke_only(vec![
                    at(figure.x, figure.bottom()),
                    at(center, hip),
                    at(figure.right(), figure.bottom()),
                ]),
            ]
        }
        Glyph::Package => {
            let tab = package_tab(bounds);
            vec![
                part(
                    rect(Rect::new(bounds.x, bounds.y, bounds.w * 0.4, tab)),
                    true,
                    false,
                ),
                part(
                    rect(Rect::new(
                        bounds.x,
                        bounds.y + tab,
                        bounds.w,
                        bounds.h - tab,
                    )),
                    true,
                    false,
                ),
            ]
        }
        Glyph::Boundary => vec![part(rect(bounds), true, false)],
        Glyph::Lifeline => {
            let head = lifeline_head(bounds);
            let center = bounds.center().x;
            vec![
                part(
                    rect(Rect::new(bounds.x, bounds.y, bounds.w, head)),
                    true,
                    false,
                ),
                Part {
                    dashed: true,
                    ..stroke_only(vec![
                        at(center, bounds.y + head),
                        at(center, bounds.bottom()),
                    ])
                },
            ]
        }
        Glyph::Fragment => fragment(bounds, 3).0,
        Glyph::Lane => {
            let strip = LANE_STRIP.min(bounds.h / 3.0);
            vec![
                part(
                    vec![
                        at(bounds.x, bounds.y),
                        at(bounds.right(), bounds.y),
                        at(bounds.right(), bounds.bottom()),
                        at(bounds.x, bounds.bottom()),
                    ],
                    true,
                    false,
                ),
                part(
                    vec![
                        at(bounds.x, bounds.y + strip),
                        at(bounds.right(), bounds.y + strip),
                    ],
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
pub fn label_rect(glyph: Glyph, bounds: Rect) -> Option<Rect> {
    match glyph {
        Glyph::Dot | Glyph::Bullseye | Glyph::Bar => None,
        Glyph::Lane => Some(Rect::new(
            bounds.x + 8.0,
            bounds.y,
            bounds.w - 16.0,
            LANE_STRIP.min(bounds.h / 3.0),
        )),
        Glyph::Diamond => Some(bounds.inflate(-bounds.w * 0.15)),
        Glyph::Actor => {
            let band = actor_band(bounds);
            Some(Rect::new(
                bounds.x - 40.0,
                bounds.bottom() - band,
                bounds.w + 80.0,
                band,
            ))
        }
        Glyph::Service => Some(Rect::new(
            bounds.x - 40.0,
            bounds.bottom() + 4.0,
            bounds.w + 80.0,
            18.0,
        )),
        Glyph::Package => Some(Rect::new(
            bounds.x + 8.0,
            bounds.y + package_tab(bounds) + 4.0,
            bounds.w - 16.0,
            18.0,
        )),
        Glyph::Boundary => Some(Rect::new(
            bounds.x + 8.0,
            bounds.y + 4.0,
            bounds.w - 16.0,
            22.0,
        )),
        Glyph::Lifeline => {
            Some(Rect::new(bounds.x, bounds.y, bounds.w, lifeline_head(bounds)).inflate(-4.0))
        }
        Glyph::Fragment => Some(fragment(bounds, 3).1),
        Glyph::Document | Glyph::Documents => Some(Rect::new(
            bounds.x + 4.0,
            bounds.y + 2.0,
            bounds.w - 8.0,
            bounds.h * 0.8 - 4.0,
        )),
        Glyph::Cylinder => {
            let cap = cylinder_cap(bounds);
            Some(Rect::new(
                bounds.x + 4.0,
                bounds.y + cap + 2.0,
                bounds.w - 8.0,
                bounds.h - cap - 6.0,
            ))
        }
        Glyph::Hexagon | Glyph::Parallelogram | Glyph::Trapezoid => {
            Some(bounds.inflate(-bounds.w * 0.12))
        }
        Glyph::Stadium => Some(Rect::new(
            bounds.x + bounds.h * 0.25,
            bounds.y + 2.0,
            (bounds.w - bounds.h * 0.5).max(0.0),
            (bounds.h - 4.0).max(0.0),
        )),
        Glyph::Ellipse => Some(Rect::new(
            bounds.x + bounds.w * 0.146,
            bounds.y + bounds.h * 0.146,
            bounds.w * 0.708,
            bounds.h * 0.708,
        )),
        Glyph::Star => Some(bounds.inflate(-bounds.w * 0.3)),
        Glyph::Cloud => Some(bounds.inflate(-bounds.w * 0.15)),
        Glyph::Component => {
            let (jw, _) = component_jetty(bounds);
            Some(Rect::new(bounds.x + jw, bounds.y, bounds.w - jw, bounds.h).inflate(-4.0))
        }
        Glyph::Cube => {
            let depth = cube_depth(bounds);
            Some(
                Rect::new(
                    bounds.x,
                    bounds.y + depth,
                    bounds.w - depth,
                    bounds.h - depth,
                )
                .inflate(-4.0),
            )
        }
        Glyph::Ui(w) => Some(super::widgets::label_rect(w, bounds)),
        Glyph::Dfd(_) | Glyph::Sticky(_) => Some(bounds.inflate(-8.0)),
        Glyph::Bpmn(bpmn) => {
            use cardinal_core::shapes::Bpmn;
            Some(match bpmn {
                Bpmn::Start | Bpmn::Intermediate | Bpmn::End | Bpmn::DataObject => Rect::new(
                    bounds.x - 42.0,
                    bounds.bottom() + 4.0,
                    bounds.w + 84.0,
                    32.0,
                ),
                Bpmn::Gateway => Rect::new(bounds.x - 45.0, bounds.y - 38.0, bounds.w + 90.0, 32.0),
                Bpmn::Task | Bpmn::Subprocess => bounds.inflate(-10.0),
                Bpmn::Pool | Bpmn::Lane => {
                    Rect::new(bounds.x, bounds.y, BPMN_BAND.min(bounds.w / 3.0), bounds.h)
                }
            })
        }
        Glyph::C4(cardinal_core::shapes::C4::Person) => Some(c4_body(bounds).inflate(-8.0)),
        Glyph::C4(cardinal_core::shapes::C4::Database) => {
            let cap = cylinder_cap(bounds);
            Some(Rect::new(
                bounds.x + 8.0,
                bounds.y + cap + 4.0,
                bounds.w - 16.0,
                bounds.h - cap * 1.5 - 8.0,
            ))
        }
        Glyph::C4(cardinal_core::shapes::C4::Boundary) => Some(Rect::new(
            bounds.x + 10.0,
            bounds.bottom() - 38.0,
            (bounds.w - 20.0).max(0.0),
            32.0,
        )),
        Glyph::C4(_) => Some(bounds.inflate(-8.0)),
        Glyph::Device(_) => Some(super::devices::device_label(bounds)),
        Glyph::Zone => Some(super::devices::zone_label(bounds)),
        Glyph::Feature => {
            let dot = status_dot(bounds);
            Some(Rect::new(
                dot.right() + 6.0,
                bounds.y,
                bounds.right() - dot.right() - 12.0,
                bounds.h,
            ))
        }
        Glyph::Person => {
            let rect = avatar(bounds);
            Some(Rect::new(
                rect.right() + 8.0,
                bounds.y + 4.0,
                bounds.right() - rect.right() - 12.0,
                bounds.h - 8.0,
            ))
        }
        Glyph::Tile(_) => {
            let top = tile_icon(bounds).bottom() + 2.0;
            Some(Rect::new(
                bounds.x + 4.0,
                top,
                bounds.w - 8.0,
                bounds.bottom() - top - 4.0,
            ))
        }
        _ => Some(bounds.inflate(-4.0)),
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
        Glyph::Tile(_) | Glyph::Sticky(_) => Rect::new(1.5, 1.5, 15.0, 15.0),
        _ => Rect::new(2.0, 3.5, 14.0, 11.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_fits_its_rail_icon_and_a_canvas_box() {
        for shape in cardinal_core::shapes::SHAPES {
            for bounds in [
                icon_rect(shape.glyph),
                Rect::new(0.0, 0.0, shape.size.0, shape.size.1),
            ] {
                assert!(!parts(shape.glyph, bounds).is_empty(), "{}", shape.id);
                // Only checks that it does not panic.
                let _ = label_rect(shape.glyph, bounds);
            }
        }
        let (_, tag) = fragment(icon_rect(Glyph::Fragment), 40);
        assert!(tag.w.is_finite());
    }
}
