//! Free-form shapes of flowcharts, activity diagrams and the like.
//!
//! A shape definition in `cardinal_core::shapes` names a [`Glyph`](cardinal_core::shapes::Glyph); [`glyph_shape`] draws it
//! through [`crate::render::glyphs`]. Shapes whose id is not in the registry (typically from imported files) fall back to
//! [`outline_shape`], which uses the generic outline geometry from `cardinal_core::layout`.

use cardinal_core::layout::{self};
use cardinal_core::shapes::Glyph;
use cardinal_core::{uml, Element, Point};

use super::*;

/// Whether the label of `e` is drawn bold where its text has no stretch saying otherwise.
pub(crate) fn label_is_bold(e: &Element) -> bool {
    if let Some(f) = &e.style.font {
        return f.bold;
    }
    match &e.kind {
        cardinal_core::ElementKind::Entity | cardinal_core::ElementKind::Table(_) => true,
        cardinal_core::ElementKind::Shape { shape } => matches!(
            cardinal_core::shapes::glyph(shape),
            Glyph::Lane | Glyph::Package | Glyph::Fragment | Glyph::Boundary | Glyph::Class
        ),
        _ => false,
    }
}

/// Draws a registered shape from its glyph parts, with the label placed by [`crate::render::glyphs::label_rect`].
///
/// Class boxes are drawn by [`class_box`] instead, since their dividers depend on the text.
pub(super) fn glyph_shape(cx: &mut Ctx, e: &Element, shape: &str, s: &Style) {
    let Style {
        ink, tc, fill, b, ..
    } = *s;
    let g = cardinal_core::shapes::glyph(shape);
    if g == Glyph::Class {
        class_box(cx, e, s);
        return;
    }
    if g == Glyph::Service {
        service(cx, e, b, ink, tc);
        return;
    }
    if g == Glyph::Frame {
        frame(cx, e, s);
        return;
    }
    if e.extra.contains_key(cardinal_core::extra::COLLAPSED) {
        super::topic::folded(cx, e, s);
    }
    if g == Glyph::Feature {
        super::feature::feature(cx, e, s);
        return;
    }
    if let Glyph::Bpmn(k) = g {
        super::bpmn::bpmn(cx, e, k, s);
        return;
    }
    if let Glyph::Sticky(k) = g {
        super::sticky::sticky(cx, e, k, s);
        return;
    }
    if let Glyph::Dfd(k) = g {
        super::dfd::dfd(cx, e, k, s);
        return;
    }
    if let Glyph::C4(k) = g {
        super::c4::c4(cx, e, k, s);
        return;
    }
    if let Glyph::Device(d) = g {
        super::device::device(cx, e, d, s);
        return;
    }
    if g == Glyph::Zone {
        super::device::zone(cx, e, s);
        return;
    }
    if g == Glyph::Person {
        super::person::person(cx, e, s);
        return;
    }
    if let Glyph::Ui(w) = g {
        super::widget::widget(cx, e, w, s);
        return;
    }
    let label_chars = e.text.lines().next().map_or(0, |l| l.chars().count());
    let (parts, label) = match g {
        Glyph::Fragment => {
            let (parts, tag) = crate::render::glyphs::fragment(b, label_chars);
            (parts, Some(tag))
        }
        _ => (
            crate::render::glyphs::parts(g, b),
            crate::render::glyphs::label_rect(g, b),
        ),
    };
    if let (Glyph::Rect, Some(sides)) = (g, e.style.sides) {
        partial_rect(cx, b, sides, ink, fill);
        if let Some(r) = label {
            stacked(cx, e, r, tc, false, Align::Center);
        }
        return;
    }
    let stroke = cx.stroke(ink);
    let whole = match g {
        Glyph::Ellipse => Some(Prim::Ellipse {
            r: b,
            fill: Some(fill),
            stroke,
        }),
        Glyph::Rect | Glyph::Rounded => Some(Prim::Rect {
            r: b,
            fill: Some(fill),
            stroke,
            radius: [0.0, crate::render::glyphs::rounded_radius(b)][(g == Glyph::Rounded) as usize],
        }),
        _ => None,
    };
    let parts = if whole.is_some() { Vec::new() } else { parts };
    let (parts, emblem) = service_emblem(e, g, b, parts);
    cx.out.extend(whole);
    for part in parts {
        let solid = part.solid;
        let bare = g == Glyph::Bare;
        cx.out.push(Prim::Path {
            pts: part.pts,
            closed: part.closed,
            fill: if solid {
                Some(ink)
            } else {
                (part.closed && !bare).then_some(fill)
            },
            stroke: if bare {
                None
            } else {
                cx.stroke(ink).map(|st| Stroke {
                    dash: part.dashed.then_some(DASH),
                    ..st
                })
            },
        });
    }
    cx.out.extend(emblem);
    if let Some(r) = label {
        let (bold, align) = match g {
            Glyph::Lane | Glyph::Package | Glyph::Fragment => (true, Align::Left),
            Glyph::Boundary => (true, Align::Center),
            _ => (false, Align::Center),
        };
        stacked(cx, e, r, tc, bold, align);
    }
}

/// How round the corners of the image of `e` filling `b` are: its own radius, or the usual rounding when its edges
/// are round.
fn picture_radius(e: &Element, b: Rect) -> f32 {
    let round = e
        .extra
        .get(cardinal_core::extra::EDGES)
        .is_some_and(|v| v == "round");
    e.style
        .corner_radius
        .unwrap_or([0.0, crate::render::glyphs::rounded_radius(b)][round as usize])
}

/// Side of the badge a service shows on a shape that is not a tile, in diagram units.
const BADGE: f32 = 24.0;

/// The parts to draw for `e` and the picture of the service it stands for, if it is bound to one.
///
/// A tile shows the service in place of its own icon; any other shape keeps its drawing and wears the service as a
/// badge on its lower right corner.
fn service_emblem(
    e: &Element,
    g: Glyph,
    b: Rect,
    parts: Vec<crate::render::glyphs::Part>,
) -> (Vec<crate::render::glyphs::Part>, Option<Prim>) {
    let Some(icon) = crate::render::services::bound(e) else {
        return (parts, None);
    };
    let (parts, r) = match g {
        Glyph::Tile(_) if b.w <= crate::render::glyphs::BARE_TILE => (Vec::new(), b),
        Glyph::Tile(_) => (
            parts.into_iter().take(1).collect(),
            crate::render::glyphs::tile_icon(b),
        ),
        _ => (
            parts,
            Rect::new(
                b.right() - BADGE * 0.65,
                b.bottom() - BADGE * 0.65,
                BADGE,
                BADGE,
            ),
        ),
    };
    (parts, Some(Prim::Image { r, icon: icon.id }))
}

/// How far above its top edge an Excalidraw frame writes its name.
const FRAME_NAME_GAP: f32 = 22.0;

/// An Excalidraw frame: a thin gray outline, filled only when given a color, with its name above the top left corner.
fn frame(cx: &mut Ctx, e: &Element, s: &Style) {
    let t = cx.p.t;
    let gray = mix(t.ink, t.sheet, 0.55);
    let ink = cx.border_of(e, gray);
    cx.out.push(Prim::Rect {
        r: s.b,
        fill: e.style.fill.map(|_| s.fill),
        stroke: Some(Stroke {
            color: ink,
            width: 1.0,
            dash: None,
        }),
        radius: 0.0,
    });
    let name = Rect::new(s.b.x, s.b.y - FRAME_NAME_GAP, s.b.w.max(40.0), 18.0);
    let tc = cx.text_on(e, gray, t.sheet);
    stacked(cx, e, name, tc, false, Align::Left);
}

/// Fills `b` and borders only the chosen sides of it.
fn partial_rect(cx: &mut Ctx, b: Rect, sides: cardinal_core::Sides, ink: Rgba, fill: Rgba) {
    let p = Point::new;
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(fill),
        stroke: None,
        radius: 0.0,
    });
    let edges = [
        (sides.top, p(b.x, b.y), p(b.right(), b.y)),
        (sides.right, p(b.right(), b.y), p(b.right(), b.bottom())),
        (sides.bottom, p(b.x, b.bottom()), p(b.right(), b.bottom())),
        (sides.left, p(b.x, b.y), p(b.x, b.bottom())),
    ];
    for (_, from, to) in edges.into_iter().filter(|(on, _, _)| *on) {
        cx.out.push(Prim::Path {
            pts: vec![from, to],
            closed: false,
            fill: None,
            stroke: cx.stroke(ink),
        });
    }
}

/// Height of one line of a shape label, in diagram units.
const LABEL_LINE: f32 = 15.0;

/// Draws every line of the element's text, wrapped to the width of `r`, stacked and centered vertically on it.
/// Draws the element's image or service icon filling `b`, or a dashed box when it has neither, with the label lines
/// running down from just below it.
fn service(cx: &mut Ctx, e: &Element, b: Rect, ink: Rgba, tc: Rgba) {
    let icon = e
        .extra
        .get(cardinal_core::extra::ICON)
        .and_then(|id| crate::render::services::find(id));
    match (&e.picture, icon) {
        (Some(pic), _) => {
            let radius = picture_radius(e, b);
            let shown = Prim::Picture {
                r: e.crop.map_or(b, |c| c.whole(b)),
                pic: pic.clone(),
                frame: b,
                radius,
            };
            match e.crop {
                Some(_) => cx
                    .out
                    .extend([Prim::Clip(Some(b)), shown, Prim::Clip(None)]),
                None => cx.out.push(shown),
            }
            if e.style.border.is_some() {
                let color = cx.border_of(e, ink);
                cx.out.push(Prim::Rect {
                    r: b,
                    fill: None,
                    stroke: cx.stroke(color),
                    radius,
                });
            }
        }
        (None, Some(icon)) => cx.out.push(Prim::Image {
            r: b,
            icon: icon.id,
        }),
        (None, None) => cx.out.push(Prim::Rect {
            r: b,
            fill: None,
            stroke: cx.stroke(ink).map(|s| Stroke {
                dash: Some(DASH),
                ..s
            }),
            radius: 6.0,
        }),
    }
    let Some(r) = crate::render::glyphs::label_rect(Glyph::Service, b) else {
        return;
    };
    let size = e.style.font.as_ref().map_or(12.0, |f| f.size);
    let step = LABEL_LINE * size / 12.0;
    for (i, line) in super::wrap(&e.text, r.w - 8.0, size).iter().enumerate() {
        let lr = Rect::new(r.x, r.y + i as f32 * step, r.w, step);
        cx.label(e, lr, line, tc, 12.0, false, Align::Center);
    }
}

pub(super) fn stacked(cx: &mut Ctx, e: &Element, r: Rect, tc: Rgba, bold: bool, align: Align) {
    let align = e.style.align.map_or(align, Align::from);
    let size = e.style.font.as_ref().map_or(12.0, |f| f.size);
    let step = LABEL_LINE * size / 12.0;
    let lines = super::wrap(&e.text, r.w - 8.0, size);
    let top = r.center().y - lines.len() as f32 * step / 2.0;
    for (i, line) in lines.iter().enumerate() {
        let lr = Rect::new(r.x, top + i as f32 * step, r.w, step);
        cx.label(e, lr, line, tc, 12.0, bold, align);
    }
}

/// Draws a UML classifier: the box, a divider above each compartment after the first, the name block
/// centered (stereotypes in regular weight, the name in bold) and the members left-aligned. Lines that
/// do not fit the bounds are left out.
fn class_box(cx: &mut Ctx, e: &Element, s: &Style) {
    let Style {
        ink, tc, fill, b, ..
    } = *s;
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(fill),
        stroke: cx.stroke(ink),
        radius: 0.0,
    });
    let mut y = b.y;
    for (i, lines) in uml::compartments(&e.text).iter().enumerate() {
        if y >= b.bottom() - 1.0 {
            break;
        }
        if i > 0 {
            cx.out.push(Prim::Path {
                pts: vec![Point::new(b.x, y), Point::new(b.right(), y)],
                closed: false,
                fill: None,
                stroke: cx.stroke(ink),
            });
        }
        for (j, line) in lines.iter().enumerate() {
            let r = Rect::new(
                b.x + 8.0,
                y + uml::PADDING + j as f32 * uml::LINE_HEIGHT,
                b.w - 16.0,
                uml::LINE_HEIGHT,
            );
            if r.bottom() > b.bottom() + 0.5 {
                break;
            }
            if i > 0 {
                cx.label(e, r, line.trim_end(), tc, 12.0, false, Align::Left);
                continue;
            }
            let stereotype = uml::is_stereotype(line);
            let size = if stereotype { 11.0 } else { 12.5 };
            cx.label(e, r, line.trim(), tc, size, !stereotype, Align::Center);
        }
        y += uml::compartment_height(lines.len());
    }
}

/// Draws an unregistered shape as an ellipse, diamond or rectangle, with only the first line of its text as the label.
pub(super) fn outline_shape(cx: &mut Ctx, e: &Element, s: &Style) {
    let Style {
        ink, tc, fill, b, ..
    } = *s;
    match layout::outline(e) {
        layout::Outline::Ellipse(r) => cx.out.push(Prim::Ellipse {
            r,
            fill: Some(fill),
            stroke: cx.stroke(ink),
        }),
        layout::Outline::Diamond(r) => {
            let c = r.center();
            cx.out.push(Prim::Path {
                pts: vec![
                    Point::new(c.x, r.y),
                    Point::new(r.right(), c.y),
                    Point::new(c.x, r.bottom()),
                    Point::new(r.x, c.y),
                ],
                closed: true,
                fill: Some(fill),
                stroke: cx.stroke(ink),
            });
        }
        _ => cx.out.push(Prim::Rect {
            r: b,
            fill: Some(fill),
            stroke: cx.stroke(ink),
            radius: 0.0,
        }),
    }
    let first = e.text.lines().next().unwrap_or("");
    cx.label(e, b.inflate(-4.0), first, tc, 12.0, false, Align::Center);
}
