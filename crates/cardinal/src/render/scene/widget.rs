use cardinal_core::shapes::Widget;
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::widgets::{
    self, cells, label_rect, tab_names, tab_rects, table_columns, table_rows,
};

/// Draws wireframe widget `w` for element `e`: its parts, then its text where the widget keeps it, the tab names
/// on their tabs and the table text in its cells.
pub(super) fn widget(cx: &mut Ctx, element: &Element, widget: Widget, style: &Style) {
    let Style {
        ink,
        tc,
        fill,
        bounds: b,
        ..
    } = *style;
    let icon = cardinal_core::extra::ui_icon(&element.extra);
    cx.parts(
        widgets::parts(widget, b, &element.text, icon),
        Some(fill),
        ink,
        true,
    );
    let muted = super::table::muted(cx, element, style);
    match widget {
        Widget::Tabs => {
            let names = tab_names(&element.text);
            for (i, (name, rect)) in names.iter().zip(tab_rects(b, names.len())).enumerate() {
                let color = [muted, tc][(i == 0) as usize];
                cx.label(
                    element,
                    rect.inflate(-4.0),
                    name,
                    color,
                    12.0,
                    i == 0,
                    Align::Center,
                );
            }
        }
        Widget::Table => table_text(cx, element, b, tc),
        Widget::Phone | Widget::Icon => {}
        Widget::Browser => {
            cx.label(
                element,
                label_rect(widget, b),
                &element.text,
                muted,
                11.0,
                false,
                Align::Left,
            );
        }
        Widget::Window | Widget::Panel => {
            cx.label(
                element,
                label_rect(widget, b),
                &element.text,
                tc,
                12.0,
                true,
                Align::Left,
            );
        }
        Widget::Input | Widget::Select | Widget::Checkbox | Widget::Radio | Widget::Toggle => {
            cx.label(
                element,
                label_rect(widget, b),
                &element.text,
                tc,
                12.0,
                false,
                Align::Left,
            );
        }
        Widget::Button | Widget::Image => {
            super::shape::stacked(cx, element, label_rect(widget, b), tc, false, Align::Center)
        }
    }
}

/// The cells of a table: one text line per row, `|` between cells, the header row in bold.
fn table_text(cx: &mut Ctx, element: &Element, bounds: Rect, tc: Rgba) {
    let (h, _) = table_rows(bounds, element.text.lines().count());
    let cw = bounds.w / table_columns(&element.text) as f32;
    for (i, line) in element.text.lines().enumerate() {
        for (j, cell) in cells(line).into_iter().enumerate() {
            let rect = Rect::new(
                bounds.x + j as f32 * cw + 6.0,
                bounds.y + i as f32 * h,
                cw - 12.0,
                h,
            );
            cx.label(element, rect, cell, tc, 12.0, i == 0, Align::Left);
        }
    }
}
