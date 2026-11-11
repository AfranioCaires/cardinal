use cardinal_core::edit::is_embedded;
use cardinal_core::layout::{DISCLOSURE_W, HEADER_H, NEST_INDENT, ROW_H};
use cardinal_core::{has_children, ConstraintKind, Element, Point, Rect, Table};

use super::table::{frame, muted};
use super::*;

/// Appends the primitives of collection `e` with data `tb`: the table box, then one row per visible field,
/// indented by its depth, with a disclosure triangle on fields that hold nested ones and the collection a
/// reference points to in place of its type.
pub(super) fn collection(cx: &mut Ctx, e: &Element, tb: &Table, s: &Style) {
    frame(cx, e, s);
    let Style { tc, b, .. } = *s;
    let muted = muted(cx, e, s);
    for (r, i) in tb.rows().into_iter().enumerate() {
        let f = &tb.fields[i];
        let y = b.y + HEADER_H + 4.0 + r as f32 * ROW_H;
        let x = b.x + 8.0 + f.depth as f32 * NEST_INDENT;
        if has_children(&tb.fields, i) {
            disclosure(
                cx,
                Point::new(x + DISCLOSURE_W / 2.0 - 2.0, y + ROW_H / 2.0),
                f.collapsed,
                muted,
            );
        }
        let nx = x + DISCLOSURE_W;
        let row = Rect::new(b.x + 8.0, y, b.w - 16.0, ROW_H);
        cx.text(
            Rect::new(nx, y, row.right() - nx, ROW_H),
            f.name.clone(),
            12.0,
            tc,
            Align::Left,
            false,
            f.primary_key,
        );
        let kind = target(cx.d, tb, i).map_or(f.data_type.clone(), |(name, embedded)| {
            if embedded {
                format!("{} {name}", f.data_type)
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
fn target(d: &cardinal_core::Diagram, tb: &Table, i: usize) -> Option<(String, bool)> {
    let c = tb
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey && c.fields.first() == Some(&i))?;
    let name = d.get(c.references?)?.text.clone();
    let embedded = c
        .line
        .and_then(|l| d.get(l))
        .and_then(|l| l.line())
        .is_some_and(is_embedded);
    Some((name, embedded))
}

/// A small filled triangle centered on `c`: pointing right when `closed`, down when open.
fn disclosure(cx: &mut Ctx, c: Point, closed: bool, color: Rgba) {
    let h = 3.5;
    let pts = [
        vec![
            Point::new(c.x - h, c.y - h * 0.8),
            Point::new(c.x + h, c.y - h * 0.8),
            Point::new(c.x, c.y + h * 0.9),
        ],
        vec![
            Point::new(c.x - h * 0.8, c.y - h),
            Point::new(c.x + h * 0.9, c.y),
            Point::new(c.x - h * 0.8, c.y + h),
        ],
    ];
    cx.out.push(Prim::Path {
        pts: pts[closed as usize].clone(),
        closed: true,
        fill: Some(color),
        stroke: None,
    });
}
