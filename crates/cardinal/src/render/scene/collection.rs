use cardinal_core::edit::is_embedded;
use cardinal_core::layout::{DISCLOSURE_W, NEST_INDENT, ROW_H};
use cardinal_core::{has_children, ConstraintKind, Element, Point, Rect, Table};

use super::table::{frame, muted};
use super::*;

/// Appends the primitives of collection `element` with data `tb`: the table box, then one row per visible field,
/// indented by its depth, with a disclosure triangle on fields that hold nested ones and the collection a
/// reference points to in place of its type.
pub(super) fn collection(cx: &mut Ctx, element: &Element, tb: &Table, style: &Style) {
    frame(cx, element, style);
    let Style { tc, bounds: b, .. } = *style;
    let muted = muted(cx, element, style);
    for (position, i) in tb.rows().into_iter().enumerate() {
        let field = &tb.fields[i];
        let y = cardinal_core::layout::row_top(b, position);
        let x = b.x + 8.0 + field.depth as f32 * NEST_INDENT;
        if has_children(&tb.fields, i) {
            disclosure(
                cx,
                Point::new(x + DISCLOSURE_W / 2.0 - 2.0, y + ROW_H / 2.0),
                field.collapsed,
                muted,
            );
        }
        let nx = x + DISCLOSURE_W;
        let row = Rect::new(b.x + 8.0, y, b.w - 16.0, ROW_H);
        cx.text(
            Rect::new(nx, y, row.right() - nx, ROW_H),
            field.name.clone(),
            12.0,
            tc,
            Align::Left,
            false,
            field.primary_key,
        );
        let kind = target(cx.diagram, tb, i).map_or(field.data_type.clone(), |(name, embedded)| {
            if embedded {
                format!("{} {name}", field.data_type)
            } else {
                format!("→ {name}")
            }
        });
        if !kind.trim().is_empty() {
            cx.text(row, kind, 11.0, muted, Align::Right, true, false);
        }
    }
}

/// The name of the collection field `i` of `tb` stands for, and whether its documents are embedded rather than
/// referenced.
fn target(diagram: &cardinal_core::Diagram, tb: &Table, i: usize) -> Option<(String, bool)> {
    let constraint = tb
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey && c.fields.first() == Some(&i))?;
    let name = diagram.get(constraint.references?)?.text.clone();
    let embedded = constraint
        .line
        .and_then(|l| diagram.get(l))
        .and_then(|l| l.line())
        .is_some_and(is_embedded);
    Some((name, embedded))
}

/// A small filled triangle centered on `point`: pointing right when `closed`, down when open.
fn disclosure(cx: &mut Ctx, point: Point, closed: bool, color: Rgba) {
    let h = 3.5;
    let pts = [
        vec![
            Point::new(point.x - h, point.y - h * 0.8),
            Point::new(point.x + h, point.y - h * 0.8),
            Point::new(point.x, point.y + h * 0.9),
        ],
        vec![
            Point::new(point.x - h * 0.8, point.y - h),
            Point::new(point.x + h * 0.9, point.y),
            Point::new(point.x - h * 0.8, point.y + h),
        ],
    ];
    cx.out.push(Prim::Path {
        pts: pts[closed as usize].clone(),
        closed: true,
        fill: Some(color),
        stroke: None,
    });
}
