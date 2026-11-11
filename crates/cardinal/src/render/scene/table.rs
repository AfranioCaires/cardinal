//! Drawing of a logical-model table.
//!
//! A table is a rounded box with a tinted header holding the name, followed by one row of
//! `cardinal_core::layout::ROW_H` units per field. Rows show the key tag (PK, FK or both) and the data type. Row
//! and header heights must match the layout module, because hit-testing and field selection use the same constants.

use cardinal_core::layout::{HEADER_H, ROW_H};
use cardinal_core::{Element, Point, Rect};

use super::*;

/// Appends the primitives of table element `e` with data `tb`; collections of document diagrams are drawn by
/// [`super::collection::collection`].
pub(super) fn table(cx: &mut Ctx, e: &Element, tb: &cardinal_core::Table, s: &Style) {
    if cx.d.kind == cardinal_core::DiagramKind::Document {
        super::collection::collection(cx, e, tb, s);
        return;
    }
    frame(cx, e, s);
    rows(cx, e, tb, s);
}

/// The box of a table or collection: the body, the tinted header with the name and the rule under it.
pub(super) fn frame(cx: &mut Ctx, e: &Element, s: &Style) {
    let Style { t, ink, tc, b, .. } = *s;
    let header = Rect::new(b.x, b.y, b.w, HEADER_H);
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(t.shape_fill),
        stroke: None,
        radius: 3.0,
    });
    cx.out.push(Prim::Rect {
        r: header,
        fill: Some(t.header_fill),
        stroke: None,
        radius: 3.0,
    });
    cx.out.push(Prim::Rect {
        r: Rect::new(
            header.x,
            header.y + header.h / 2.0,
            header.w,
            header.h / 2.0,
        ),
        fill: Some(t.header_fill),
        stroke: None,
        radius: 0.0,
    });
    cx.out.push(Prim::Path {
        pts: vec![
            Point::new(b.x, b.y + HEADER_H),
            Point::new(b.right(), b.y + HEADER_H),
        ],
        closed: false,
        fill: None,
        stroke: Some(Stroke {
            color: mix(t.header_fill, ink, 0.3),
            width: 1.0,
            dash: None,
        }),
    });
    cx.out.push(Prim::Rect {
        r: b,
        fill: None,
        stroke: cx.stroke(ink),
        radius: 3.0,
    });
    cx.label(
        e,
        header.inflate(-6.0),
        &e.text,
        tc,
        12.5,
        true,
        Align::Center,
    );
}

/// The color of the secondary text of element `e`: types, tags and markers.
pub(super) fn muted(cx: &Ctx, e: &Element, s: &Style) -> gpui::Rgba {
    match cx.look(e.id) {
        Look::Highlighted => s.t.accent_text,
        Look::Faded => s.tc,
        Look::Normal => s.t.ink_muted,
    }
}

/// One row per field of a relational table: key tag, name and type.
fn rows(cx: &mut Ctx, e: &Element, tb: &cardinal_core::Table, s: &Style) {
    let Style { t, tc, b, .. } = *s;
    let muted = muted(cx, e, s);
    for (i, f) in tb.fields.iter().enumerate() {
        let y = b.y + HEADER_H + 4.0 + i as f32 * ROW_H;
        let row = Rect::new(b.x + 8.0, y, b.w - 16.0, ROW_H);
        if f.separator {
            cx.out.push(Prim::Path {
                pts: vec![
                    Point::new(b.x + 8.0, y + ROW_H / 2.0),
                    Point::new(b.right() - 8.0, y + ROW_H / 2.0),
                ],
                closed: false,
                fill: None,
                stroke: Some(Stroke {
                    color: muted,
                    width: 1.0,
                    dash: Some(DASH),
                }),
            });
            continue;
        }
        let tag = key_tag(f);
        let tag_w = if f.primary_key && f.foreign_key {
            40.0
        } else {
            22.0
        };
        if !tag.is_empty() {
            let col = if f.primary_key && !cx.p.dim_others {
                t.accent_text
            } else {
                muted
            };
            cx.text(
                Rect::new(row.x, row.y, tag_w, row.h),
                tag,
                9.5,
                col,
                Align::Left,
                true,
                true,
            );
        }
        let nx = row.x
            + if tb.fields.iter().any(|f| f.primary_key && f.foreign_key) {
                44.0
            } else {
                26.0
            };
        cx.text(
            Rect::new(nx, row.y, row.w - (nx - row.x), row.h),
            f.name.clone(),
            12.0,
            tc,
            Align::Left,
            false,
            f.primary_key,
        );
        if !f.data_type.trim().is_empty() {
            cx.text(
                row,
                f.data_type.clone(),
                11.0,
                muted,
                Align::Right,
                true,
                false,
            );
        }
    }
}
