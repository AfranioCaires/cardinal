use cardinal_core::extra::UI_ICON;
use cardinal_core::shapes::{Widget, UI_ICONS};
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::widgets::{
    self, cells, label_rect, tab_names, tab_rects, table_columns, table_rows,
};

/// Draws wireframe widget `w` for element `e`: its parts, then its text where the widget keeps it, the tab names
/// on their tabs and the table text in its cells.
pub(super) fn widget(cx: &mut Ctx, e: &Element, w: Widget, s: &Style) {
    let Style {
        ink, tc, fill, b, ..
    } = *s;
    let icon = e.extra.get(UI_ICON).map_or(UI_ICONS[0], String::as_str);
    for part in widgets::parts(w, b, &e.text, icon) {
        cx.out.push(Prim::Path {
            pts: part.pts,
            closed: part.closed,
            fill: [part.closed.then_some(fill), Some(ink)][part.solid as usize],
            stroke: cx.stroke(ink),
        });
    }
    let muted = super::table::muted(cx, e, s);
    match w {
        Widget::Tabs => {
            let names = tab_names(&e.text);
            for (i, (name, r)) in names.iter().zip(tab_rects(b, names.len())).enumerate() {
                let color = [muted, tc][(i == 0) as usize];
                cx.label(e, r.inflate(-4.0), name, color, 12.0, i == 0, Align::Center);
            }
        }
        Widget::Table => table_text(cx, e, b, tc),
        Widget::Phone | Widget::Icon => {}
        Widget::Browser => {
            cx.label(
                e,
                label_rect(w, b),
                &e.text,
                muted,
                11.0,
                false,
                Align::Left,
            );
        }
        Widget::Window | Widget::Panel => {
            cx.label(e, label_rect(w, b), &e.text, tc, 12.0, true, Align::Left);
        }
        Widget::Input | Widget::Select | Widget::Checkbox | Widget::Radio | Widget::Toggle => {
            cx.label(e, label_rect(w, b), &e.text, tc, 12.0, false, Align::Left);
        }
        Widget::Button | Widget::Image => {
            super::shape::stacked(cx, e, label_rect(w, b), tc, false, Align::Center)
        }
    }
}

/// The cells of a table: one text line per row, `|` between cells, the header row in bold.
fn table_text(cx: &mut Ctx, e: &Element, b: Rect, tc: Rgba) {
    let (h, _) = table_rows(b, e.text.lines().count());
    let cw = b.w / table_columns(&e.text) as f32;
    for (i, line) in e.text.lines().enumerate() {
        for (j, cell) in cells(line).into_iter().enumerate() {
            let r = Rect::new(b.x + j as f32 * cw + 6.0, b.y + i as f32 * h, cw - 12.0, h);
            cx.label(e, r, cell, tc, 12.0, i == 0, Align::Left);
        }
    }
}
