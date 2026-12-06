//! Drawing of a single non-link element.
//!
//! [`element`] picks the symbol for the element kind following Heuser's conceptual notation: a rectangle for
//! an entity, a rectangle with an inner diamond for an associative entity, a diamond for a relationship, a small
//! circle for an attribute (filled when it is an identifier, dashed when optional, with `(min, max)` appended when
//! multivalued), and a triangle for a specialization (`t`otal or `p`artial) or a union (`u`). Tables,
//! text boxes, legends and free-form shapes are delegated to their own modules.

use cardinal_core::layout::{self};
use cardinal_core::{Element, ElementKind, Point, Rect};

use super::*;
use super::{note, shape, table};

/// Appends the primitives of element `element` to `cx`.
///
/// User colors are kept on both themes: [`Ctx::fill_of`] darkens light fills on a dark theme, and the text color is
/// checked against the fill so a label stays readable.
pub(super) fn element(cx: &mut Ctx, element: &Element) {
    let tokens = cx.paint.tokens;
    let (ink, tc) = cx.state(element.id);
    let fill = cx.fill_of(element);
    let ink = cx.node_border(cx.border_of(element, ink));
    let tc = cx.text_on(element, tc, fill);
    let bounds = layout::drawn_bounds(element);
    let style = Style {
        tokens,
        ink,
        tc,
        fill,
        bounds,
    };
    match &element.kind {
        ElementKind::Entity => {
            cx.out.push(Prim::Rect {
                r: bounds,
                fill: Some(fill),
                stroke: cx.outline(ink),
                radius: cx.node_radius(0.0),
            });
            cx.label(
                element,
                bounds.inflate(-4.0),
                &element.text,
                tc,
                12.5,
                true,
                Align::Center,
            );
        }
        ElementKind::AssociativeEntity => {
            cx.out.push(Prim::Rect {
                r: bounds,
                fill: Some(fill),
                stroke: cx.outline(ink),
                radius: cx.node_radius(0.0),
            });
            let inner = bounds.inflate(-6.0);
            cx.out.push(Prim::Path {
                pts: inner.diamond().to_vec(),
                closed: true,
                fill: None,
                stroke: cx.outline(ink),
            });
            let rel = element
                .extra
                .get(cardinal_core::extra::RELATIONSHIP)
                .cloned()
                .unwrap_or_default();
            let name = if rel.trim().is_empty() {
                element.text.clone()
            } else {
                rel
            };
            cx.label(
                element,
                inner.inflate(-8.0),
                &name,
                tc,
                11.5,
                false,
                Align::Center,
            );
            if name != element.text {
                cx.label(
                    element,
                    Rect::new(bounds.x + 4.0, bounds.y - 18.0, bounds.w - 8.0, 16.0),
                    &element.text,
                    tc,
                    12.0,
                    true,
                    Align::Left,
                );
            }
        }
        ElementKind::Relationship => {
            cx.out.push(Prim::Path {
                pts: bounds.diamond().to_vec(),
                closed: true,
                fill: Some(fill),
                stroke: cx.outline(ink),
            });
            let room = Rect::new(
                bounds.x + bounds.w * 0.15,
                bounds.y,
                bounds.w * 0.7,
                bounds.h,
            );
            let size = fitting_size(&element.text, room.w, 11.5);
            cx.label(element, room, &element.text, tc, size, false, Align::Center);
        }
        ElementKind::Attribute(attribute) => {
            let circle = layout::attribute_circle(element);
            let stroke = Some(Stroke {
                color: ink,
                width: if cx.paint.screen_style { 1.0 } else { 1.3 },
                dash: attribute.optional.then_some(DASH),
            });
            cx.out.push(Prim::Ellipse {
                r: circle,
                fill: Some(if attribute.identifier {
                    cx.solid(ink)
                } else if cx.paint.screen_style {
                    fill
                } else {
                    tokens.sheet
                }),
                stroke,
            });
            let mut name = element.text.clone();
            if attribute.multivalued {
                name.push_str(&format!(
                    " ({}, {})",
                    attribute.card_min.trim(),
                    attribute.card_max.trim()
                ));
            }
            let rect = if attribute.direction != 0 {
                Rect::new(
                    bounds.x - 200.0,
                    bounds.y - 3.0,
                    bounds.w - circle.w - 3.0 + 200.0,
                    bounds.h + 6.0,
                )
            } else {
                Rect::new(
                    circle.right() + 3.0,
                    bounds.y - 3.0,
                    bounds.w + 200.0,
                    bounds.h + 6.0,
                )
            };
            cx.label(
                element,
                rect,
                &name,
                tc,
                11.5,
                false,
                if attribute.direction != 0 {
                    Align::Right
                } else {
                    Align::Left
                },
            );
        }
        ElementKind::Specialization(specialization) | ElementKind::Union(specialization) => {
            let tri = layout::triangle(bounds, specialization.direction);
            cx.out.push(Prim::Path {
                pts: tri.to_vec(),
                closed: true,
                fill: Some(fill),
                stroke: cx.outline(ink),
            });
            let mark = match (&element.kind, specialization.total) {
                (ElementKind::Union(_), _) => "u",
                (_, true) => "t",
                (_, false) => "p",
            };
            let cxp = Point::new(
                (tri[0].x + tri[1].x + tri[2].x) / 3.0,
                (tri[0].y + tri[1].y + tri[2].y) / 3.0,
            );
            cx.text(
                Rect::new(cxp.x - 10.0, cxp.y - 8.0, 20.0, 16.0),
                mark,
                11.0,
                tc,
                Align::Center,
                false,
                true,
            );
            if !element.text.trim().is_empty() {
                cx.label(
                    element,
                    Rect::new(bounds.right() + 4.0, bounds.y, 160.0, bounds.h),
                    &element.text,
                    tc,
                    11.0,
                    false,
                    Align::Left,
                );
            }
        }
        ElementKind::Table(tb) => table::table(cx, element, tb, &style),
        ElementKind::Text if extra::is_code(&element.extra) => note::code(cx, element, &style),
        ElementKind::Text => note::text(cx, element, &style),
        ElementKind::Legend { items } => note::legend(cx, element, items, &style),
        ElementKind::Shape { shape } if cardinal_core::shapes::def(shape).is_some() => {
            shape::glyph_shape(cx, element, shape, &style)
        }
        ElementKind::Shape { .. } => shape::outline_shape(cx, element, &style),
        ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Group => {}
    }
}
