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

/// Appends the primitives of element `e` to `cx`.
///
/// User colors are kept on both themes: [`Ctx::fill_of`] darkens light fills on a dark theme, and the text color is
/// checked against the fill so a label stays readable.
pub(super) fn element(cx: &mut Ctx, e: &Element) {
    let t = cx.p.t;
    let (ink, tc) = cx.state(e.id);
    let fill = cx.fill_of(e);
    let ink = cx.border_of(e, ink);
    let tc = cx.text_on(e, tc, fill);
    let b = layout::drawn_bounds(e);
    let s = Style {
        t,
        ink,
        tc,
        fill,
        b,
    };
    match &e.kind {
        ElementKind::Entity => {
            cx.out.push(Prim::Rect {
                r: b,
                fill: Some(fill),
                stroke: cx.stroke(ink),
                radius: 0.0,
            });
            cx.label(e, b.inflate(-4.0), &e.text, tc, 12.5, true, Align::Center);
        }
        ElementKind::AssociativeEntity => {
            cx.out.push(Prim::Rect {
                r: b,
                fill: Some(fill),
                stroke: cx.stroke(ink),
                radius: 0.0,
            });
            let inner = b.inflate(-6.0);
            let c = inner.center();
            cx.out.push(Prim::Path {
                pts: vec![
                    Point::new(c.x, inner.y),
                    Point::new(inner.right(), c.y),
                    Point::new(c.x, inner.bottom()),
                    Point::new(inner.x, c.y),
                ],
                closed: true,
                fill: None,
                stroke: cx.stroke(ink),
            });
            let rel = e
                .extra
                .get(cardinal_core::extra::RELATIONSHIP)
                .cloned()
                .unwrap_or_default();
            let name = if rel.trim().is_empty() {
                e.text.clone()
            } else {
                rel
            };
            cx.label(
                e,
                inner.inflate(-8.0),
                &name,
                tc,
                11.5,
                false,
                Align::Center,
            );
            if name != e.text {
                cx.label(
                    e,
                    Rect::new(b.x + 4.0, b.y - 18.0, b.w - 8.0, 16.0),
                    &e.text,
                    tc,
                    12.0,
                    true,
                    Align::Left,
                );
            }
        }
        ElementKind::Relationship => {
            let c = b.center();
            cx.out.push(Prim::Path {
                pts: vec![
                    Point::new(c.x, b.y),
                    Point::new(b.right(), c.y),
                    Point::new(c.x, b.bottom()),
                    Point::new(b.x, c.y),
                ],
                closed: true,
                fill: Some(fill),
                stroke: cx.stroke(ink),
            });
            let room = Rect::new(b.x + b.w * 0.15, b.y, b.w * 0.7, b.h);
            let size = fitting_size(&e.text, room.w, 11.5);
            cx.label(e, room, &e.text, tc, size, false, Align::Center);
        }
        ElementKind::Attribute(a) => {
            let circle = layout::attribute_circle(e);
            let stroke = Some(Stroke {
                color: ink,
                width: 1.3,
                dash: a.optional.then_some(DASH),
            });
            cx.out.push(Prim::Ellipse {
                r: circle,
                fill: Some(if a.identifier { ink } else { t.sheet }),
                stroke,
            });
            let mut name = e.text.clone();
            if a.multivalued {
                name.push_str(&format!(" ({}, {})", a.card_min.trim(), a.card_max.trim()));
            }
            let r = if a.direction != 0 {
                Rect::new(
                    b.x - 200.0,
                    b.y - 3.0,
                    b.w - circle.w - 3.0 + 200.0,
                    b.h + 6.0,
                )
            } else {
                Rect::new(circle.right() + 3.0, b.y - 3.0, b.w + 200.0, b.h + 6.0)
            };
            cx.label(
                e,
                r,
                &name,
                tc,
                11.5,
                false,
                if a.direction != 0 {
                    Align::Right
                } else {
                    Align::Left
                },
            );
        }
        ElementKind::Specialization(s) | ElementKind::Union(s) => {
            let tri = layout::triangle(b, s.direction);
            cx.out.push(Prim::Path {
                pts: tri.to_vec(),
                closed: true,
                fill: Some(fill),
                stroke: cx.stroke(ink),
            });
            let mark = match (&e.kind, s.total) {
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
            if !e.text.trim().is_empty() {
                cx.label(
                    e,
                    Rect::new(b.right() + 4.0, b.y, 160.0, b.h),
                    &e.text,
                    tc,
                    11.0,
                    false,
                    Align::Left,
                );
            }
        }
        ElementKind::Table(tb) => table::table(cx, e, tb, &s),
        ElementKind::Text => note::text(cx, e, &s),
        ElementKind::Legend { items } => note::legend(cx, e, items, &s),
        ElementKind::Shape { shape } if cardinal_core::shapes::def(shape).is_some() => {
            shape::glyph_shape(cx, e, shape, &s)
        }
        ElementKind::Shape { .. } => shape::outline_shape(cx, e, &s),
        ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Group => {}
    }
}
