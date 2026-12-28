//! Free-form shapes of flowcharts, activity diagrams and the like.
//!
//! A shape definition in `cardinal_core::shapes` names a [`Glyph`](cardinal_core::shapes::Glyph); [`glyph_shape`] draws it
//! through [`crate::render::glyphs`]. Shapes whose id is not in the registry (typically from imported files) fall back to
//! [`outline_shape`], which uses the generic outline geometry from `cardinal_core::layout`.

use cardinal_core::layout::{self};
use cardinal_core::shapes::Glyph;
use cardinal_core::{uml, Element, Point, TextAlign};

use super::*;

/// Whether the label of `element` is drawn bold where its text has no stretch saying otherwise.
pub(crate) fn label_is_bold(element: &Element) -> bool {
    if let Some(font) = &element.style.font {
        return font.bold;
    }
    match &element.kind {
        cardinal_core::ElementKind::Entity | cardinal_core::ElementKind::Table(_) => true,
        cardinal_core::ElementKind::Shape { .. } => element.glyph().is_some_and(|g| g.bold_label()),
        _ => false,
    }
}

/// Draws a registered shape from its glyph parts, with the label placed by [`crate::render::glyphs::label_rect`].
///
/// Class boxes are drawn by [`class_box`] instead, since their dividers depend on the text.
pub(super) fn glyph_shape(cx: &mut Ctx, element: &Element, shape: &str, style: &Style) {
    let Style {
        ink,
        tc,
        fill,
        bounds: b,
        ..
    } = *style;
    let glyph = cardinal_core::shapes::glyph(shape);
    if glyph == Glyph::Class {
        class_box(cx, element, style);
        return;
    }
    if glyph == Glyph::Service {
        service(cx, element, b, ink, tc);
        return;
    }
    if glyph == Glyph::Frame {
        frame(cx, element, style);
        return;
    }
    if cardinal_core::extra::collapsed(&element.extra) {
        super::topic::folded(cx, element, style);
    }
    if glyph == Glyph::Feature {
        super::feature::feature(cx, element, style);
        return;
    }
    if let Glyph::Bpmn(bpmn) = glyph {
        super::bpmn::bpmn(cx, element, bpmn, style);
        return;
    }
    if let Glyph::Sticky(sticky) = glyph {
        super::sticky::sticky(cx, element, sticky, style);
        return;
    }
    if let Glyph::Dfd(dfd) = glyph {
        super::dfd::dfd(cx, element, dfd, style);
        return;
    }
    if let Glyph::C4(c4) = glyph {
        super::c4::c4(cx, element, c4, style);
        return;
    }
    if let Glyph::Device(device) = glyph {
        super::device::device(cx, element, device, style);
        return;
    }
    if glyph == Glyph::Zone {
        super::device::zone(cx, element, style);
        return;
    }
    if glyph == Glyph::Person {
        super::person::person(cx, element, style);
        return;
    }
    if let Glyph::Ui(widget) = glyph {
        super::widget::widget(cx, element, widget, style);
        return;
    }
    let label_chars = element.text.lines().next().map_or(0, |l| l.chars().count());
    let (parts, label) = match glyph {
        Glyph::Fragment => {
            let (parts, tag) = crate::render::glyphs::fragment(b, label_chars);
            (parts, Some(tag))
        }
        _ => (
            crate::render::glyphs::parts(glyph, b),
            crate::render::glyphs::label_rect(glyph, b),
        ),
    };
    if let (Glyph::Rect, Some(sides)) = (glyph, element.style.sides) {
        partial_rect(cx, b, sides, ink, fill);
        if let Some(area) = label {
            stacked(cx, element, area, tc, false, Align::Center);
        }
        return;
    }
    let stroke = cx.outline(ink);
    let whole = match glyph {
        Glyph::Ellipse => Some(Prim::Ellipse {
            r: b,
            fill: Some(fill),
            stroke,
        }),
        Glyph::Rect | Glyph::Rounded => Some(Prim::Rect {
            r: b,
            fill: Some(fill),
            stroke,
            radius: [
                cx.node_radius(0.0),
                crate::render::glyphs::rounded_radius(b),
            ][(glyph == Glyph::Rounded) as usize],
        }),
        _ => None,
    };
    let parts = if whole.is_some() { Vec::new() } else { parts };
    let (parts, emblem) = service_emblem(element, glyph, b, parts);
    cx.out.extend(whole);
    let bare = glyph == Glyph::Bare;
    cx.parts(parts, (!bare).then_some(fill), ink, !bare);
    cx.out.extend(emblem);
    if let Some(rect) = label {
        let align = match glyph {
            Glyph::Lane | Glyph::Package | Glyph::Fragment => Align::Left,
            _ => Align::Center,
        };
        stacked(cx, element, rect, tc, glyph.bold_label(), align);
    }
}

/// How round the corners of the image of `element` filling `bounds` are: its own radius, or the usual rounding when its
/// edges are round.
fn picture_radius(element: &Element, bounds: Rect) -> f32 {
    let round = cardinal_core::extra::rounded(&element.extra);
    element
        .style
        .corner_radius
        .unwrap_or([0.0, crate::render::glyphs::rounded_radius(bounds)][round as usize])
}

/// Side of the badge a service shows on a shape that is not a tile, in diagram units.
const BADGE: f32 = 24.0;

/// The parts to draw for `element` and the picture of the service it stands for, if it is bound to one.
///
/// A tile shows the service in place of its own icon; any other shape keeps its drawing and wears the service as a
/// badge on its lower right corner.
fn service_emblem(
    element: &Element,
    glyph: Glyph,
    bounds: Rect,
    parts: Vec<crate::render::glyphs::Part>,
) -> (Vec<crate::render::glyphs::Part>, Option<Prim>) {
    let Some(icon) = crate::render::services::bound(element) else {
        return (parts, None);
    };
    let (parts, rect) = match glyph {
        Glyph::Tile(_) if bounds.w <= crate::render::glyphs::BARE_TILE => (Vec::new(), bounds),
        Glyph::Tile(_) => (
            parts.into_iter().take(1).collect(),
            crate::render::glyphs::tile_icon(bounds),
        ),
        _ => (
            parts,
            Rect::new(
                bounds.right() - BADGE * 0.65,
                bounds.bottom() - BADGE * 0.65,
                BADGE,
                BADGE,
            ),
        ),
    };
    (parts, Some(Prim::Image { r: rect, icon }))
}

/// How far above its top edge an Excalidraw frame writes its name.
const FRAME_NAME_GAP: f32 = 22.0;

/// An Excalidraw frame: a thin gray outline, filled only when given a color, with its name above the top left corner.
fn frame(cx: &mut Ctx, element: &Element, style: &Style) {
    let tokens = cx.paint.tokens;
    let gray = mix(tokens.ink, tokens.sheet, 0.55);
    let ink = cx.border_of(element, gray);
    cx.out.push(Prim::Rect {
        r: style.bounds,
        fill: element.style.fill.map(|_| style.fill),
        stroke: Some(Stroke {
            color: ink,
            width: 1.0,
            dash: None,
        }),
        radius: 0.0,
    });
    let name = Rect::new(
        style.bounds.x,
        style.bounds.y - FRAME_NAME_GAP,
        style.bounds.w.max(40.0),
        18.0,
    );
    let tc = cx.text_on(element, gray, tokens.sheet);
    stacked(cx, element, name, tc, false, Align::Left);
}

/// Fills `bounds` and borders only the chosen sides of it.
fn partial_rect(cx: &mut Ctx, bounds: Rect, sides: cardinal_core::Sides, ink: Rgba, fill: Rgba) {
    let at = Point::new;
    cx.out.push(Prim::Rect {
        r: bounds,
        fill: Some(fill),
        stroke: None,
        radius: 0.0,
    });
    let edges = [
        (
            sides.top,
            at(bounds.x, bounds.y),
            at(bounds.right(), bounds.y),
        ),
        (
            sides.right,
            at(bounds.right(), bounds.y),
            at(bounds.right(), bounds.bottom()),
        ),
        (
            sides.bottom,
            at(bounds.x, bounds.bottom()),
            at(bounds.right(), bounds.bottom()),
        ),
        (
            sides.left,
            at(bounds.x, bounds.y),
            at(bounds.x, bounds.bottom()),
        ),
    ];
    for (_, from, to) in edges.into_iter().filter(|(on, _, _)| *on) {
        cx.out.push(Prim::Path {
            pts: vec![from, to],
            closed: false,
            fill: None,
            stroke: cx.outline(ink),
        });
    }
}

/// Height of one line of a shape label, in diagram units.
const LABEL_LINE: f32 = 15.0;

/// Draws the element's image or service icon filling `bounds`, or a dashed box when it has neither, with the label
/// lines running down from just below it.
fn service(cx: &mut Ctx, element: &Element, bounds: Rect, ink: Rgba, tc: Rgba) {
    let icon = crate::render::services::bound(element);
    match (&element.picture, icon) {
        (Some(pic), _) => {
            let radius = picture_radius(element, bounds);
            let shown = Prim::Picture {
                r: element.crop.map_or(bounds, |c| c.whole(bounds)),
                pic: pic.clone(),
                frame: bounds,
                radius,
                placeholder: cx.paint.tokens.recessed,
            };
            match element.crop {
                Some(_) => cx
                    .out
                    .extend([Prim::Clip(Some(bounds)), shown, Prim::Clip(None)]),
                None => cx.out.push(shown),
            }
            if element.style.border.is_some() {
                let color = cx.border_of(element, ink);
                cx.out.push(Prim::Rect {
                    r: bounds,
                    fill: None,
                    stroke: cx.outline(color),
                    radius,
                });
            }
        }
        (None, Some(icon)) => cx.out.push(Prim::Image { r: bounds, icon }),
        (None, None) => cx.out.push(Prim::Rect {
            r: bounds,
            fill: None,
            stroke: cx.outline(ink).map(|s| Stroke {
                dash: Some(DASH),
                ..s
            }),
            radius: 6.0,
        }),
    }
    let Some(rect) = crate::render::glyphs::label_rect(Glyph::Service, bounds) else {
        return;
    };
    let size = element.style.font.as_ref().map_or(12.0, |f| f.size);
    let step = LABEL_LINE * size / 12.0;
    for (i, line) in super::label_lines(element, &element.text, rect.w - 8.0, size)
        .iter()
        .enumerate()
    {
        let lr = Rect::new(rect.x, rect.y + i as f32 * step, rect.w, step);
        cx.label(element, lr, line, tc, 12.0, false, Align::Center);
    }
}

/// Draws every line of the element's text, wrapped to the width of `rect` unless it turns wrapping off, stacked
/// and centered vertically on it.
pub(super) fn stacked(
    cx: &mut Ctx,
    element: &Element,
    rect: Rect,
    tc: Rgba,
    bold: bool,
    align: Align,
) {
    let size = element.style.font.as_ref().map_or(12.0, |f| f.size);
    let step = LABEL_LINE * size / 12.0;
    let lines = super::label_lines(element, &element.text, rect.w - 8.0, size);
    // A text moved to a side by hand keeps the room the wrapping left there; the shape's own alignment already has it.
    let rect = match element.style.align {
        Some(TextAlign::Left | TextAlign::Right) => {
            Rect::new(rect.x + 4.0, rect.y, rect.w - 8.0, rect.h)
        }
        _ => rect,
    };
    let align = element.style.align.map_or(align, Align::from);
    let top = rect.center().y - lines.len() as f32 * step / 2.0;
    for (i, line) in lines.iter().enumerate() {
        let lr = Rect::new(rect.x, top + i as f32 * step, rect.w, step);
        cx.label(element, lr, line, tc, 12.0, bold, align);
    }
}

/// Draws a UML classifier: the box, a divider above each compartment after the first, the name block
/// centered (stereotypes in regular weight, the name in bold) and the members left-aligned. Lines that
/// do not fit the bounds are left out.
fn class_box(cx: &mut Ctx, element: &Element, style: &Style) {
    let Style {
        ink,
        tc,
        fill,
        bounds: b,
        ..
    } = *style;
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(fill),
        stroke: cx.outline(ink),
        radius: 0.0,
    });
    let mut y = b.y;
    for (i, lines) in uml::compartments(&element.text).iter().enumerate() {
        if y >= b.bottom() - 1.0 {
            break;
        }
        if i > 0 {
            cx.out.push(Prim::Path {
                pts: vec![Point::new(b.x, y), Point::new(b.right(), y)],
                closed: false,
                fill: None,
                stroke: cx.outline(ink),
            });
        }
        for (j, line) in lines.iter().enumerate() {
            let rect = Rect::new(
                b.x + 8.0,
                y + uml::PADDING + j as f32 * uml::LINE_HEIGHT,
                b.w - 16.0,
                uml::LINE_HEIGHT,
            );
            if rect.bottom() > b.bottom() + 0.5 {
                break;
            }
            if i > 0 {
                let at = cx.out.len();
                cx.label(element, rect, line.trim_end(), tc, 12.0, false, Align::Left);
                if let Some(Prim::Text(member)) = cx.out.get_mut(at) {
                    set_type_in_mono(member);
                }
                continue;
            }
            let stereotype = uml::is_stereotype(line);
            let size = if stereotype { 11.0 } else { 12.5 };
            cx.label(
                element,
                rect,
                line.trim(),
                tc,
                size,
                !stereotype,
                Align::Center,
            );
        }
        y += uml::compartment_height(lines.len());
    }
}

/// Sets the type of a class member line (`+ name: Type`, `+ op(a: A): Type`) in the monospace face and leaves its
/// name in the interface face. A line in the user's own font or with rich text keeps its single face.
fn set_type_in_mono(member: &mut super::TextPrim) {
    if member.family.is_some() || !member.runs.is_empty() {
        return;
    }
    let Some(at) = type_start(&member.text) else {
        return;
    };
    member.runs = vec![
        super::Run {
            len: at,
            ..super::Run::default()
        },
        super::Run {
            len: member.text.len() - at,
            mono: Some(true),
            ..super::Run::default()
        },
    ];
}

/// Where the type of a member line starts: after the last colon outside its parentheses, brackets and angle
/// brackets, past the spaces that follow it.
fn type_start(line: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '(' | '[' | '<' | '{' => depth += 1,
            ')' | ']' | '>' | '}' => depth -= 1,
            ':' if depth == 0 => colon = Some(i),
            _ => {}
        }
    }
    let after = colon? + 1;
    let rest = line.get(after..)?;
    let start = after + (rest.len() - rest.trim_start().len());
    (start < line.len()).then_some(start)
}

/// Draws an unregistered shape as an ellipse, diamond or rectangle, with only the first line of its text as the label.
pub(super) fn outline_shape(cx: &mut Ctx, element: &Element, style: &Style) {
    let Style {
        ink,
        tc,
        fill,
        bounds: b,
        ..
    } = *style;
    match layout::outline(element) {
        layout::Outline::Ellipse(r) => cx.out.push(Prim::Ellipse {
            r,
            fill: Some(fill),
            stroke: cx.outline(ink),
        }),
        layout::Outline::Diamond(r) => {
            cx.out.push(Prim::Path {
                pts: r.diamond().to_vec(),
                closed: true,
                fill: Some(fill),
                stroke: cx.outline(ink),
            });
        }
        _ => cx.out.push(Prim::Rect {
            r: b,
            fill: Some(fill),
            stroke: cx.outline(ink),
            radius: 0.0,
        }),
    }
    let first = element.text.lines().next().unwrap_or("");
    cx.label(
        element,
        b.inflate(-4.0),
        first,
        tc,
        12.0,
        false,
        Align::Center,
    );
}
