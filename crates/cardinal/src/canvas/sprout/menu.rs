use cardinal_core::layout::drawn_bounds;
use cardinal_i18n::tr;
use gpui::{canvas, div, prelude::*, px, AnyElement, Context, MouseButton, SharedString, Styled};
use gpui_kit_assets::IconName;

use super::choices;
use crate::theme::Tokens;
use crate::tools::Tool;
use crate::ui;
use crate::workspace::Workspace;

/// Side of a choice in the menu, in pixels.
const CELL: f32 = 32.0;
/// Choices in a row of the menu.
const COLS: usize = 6;
/// Room between the port and the menu, in pixels.
const OFF: f32 = 26.0;

impl Workspace {
    /// The menu open on a link port, just outside it: an empty copy of the shape first, then every shape the diagram
    /// offers; picking one grows it there, linked.
    pub(crate) fn render_sprout_menu(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.sprout_menu?;
        let doc = self.doc()?;
        let rect = drawn_bounds(doc.diagram.get(menu.from)?);
        let shapes = choices(doc.diagram.kind);
        let count = shapes.len() + 1;
        let cols = count.min(COLS);
        let (w, h) = (
            cols as f32 * CELL + 10.0,
            count.div_ceil(cols) as f32 * CELL + 10.0,
        );
        let point = rect.center();
        let (ax, ay) = [
            (point.x, rect.y),
            (rect.right(), point.y),
            (point.x, rect.bottom()),
            (rect.x, point.y),
        ][menu.side];
        let (sx, sy) = (doc.ox + ax * doc.zoom, doc.oy + ay * doc.zoom);
        let (x, y) = [
            (sx - w / 2.0, sy - OFF - h),
            (sx + OFF, sy - h / 2.0),
            (sx - w / 2.0, sy + OFF),
            (sx - OFF - w, sy - h / 2.0),
        ][menu.side];
        let bounds = self.canvas_bounds.get();
        let (cw, ch) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let x = x.clamp(8.0, (cw - w - 8.0).max(8.0));
        let y = y.clamp(8.0, (ch - h - 8.0).max(8.0));
        let (from, side) = (menu.from, menu.side);
        let hov = tokens.hover;
        let cell = |id: SharedString, tip: &'static str| {
            div()
                .id(id)
                .size(px(CELL))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .cursor_pointer()
                .hover(move |s| s.bg(hov))
                .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
        };
        let same = cell("sprout-same".into(), tr!("canvas.sprout_same"))
            .on_click(
                cx.listener(move |this, _, window, cx| this.sprout(from, side, None, window, cx)),
            )
            .child(ui::icon(IconName::Copy, tokens.text_muted, 16.0));
        let color = tokens.text_muted;
        let picks = shapes.into_iter().map(|i| {
            let tool = Tool::Shape(i);
            cell(SharedString::from(format!("sprout-{i}")), tool.label())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.sprout(from, side, Some(i), window, cx)
                }))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            crate::tools::paint_glyph(tool, bounds, color, window, cx)
                        },
                    )
                    .size(px(18.0)),
                )
        });
        Some(
            div()
                .id("sprout-menu")
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .p(px(5.0))
                .flex()
                .flex_wrap()
                .rounded(px(8.0))
                .bg(tokens.raised)
                .border_1()
                .border_color(tokens.hairline_strong)
                .shadow_md()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(same)
                .children(picks)
                .into_any_element(),
        )
    }
}
