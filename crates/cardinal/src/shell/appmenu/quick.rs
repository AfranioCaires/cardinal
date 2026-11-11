use cardinal_core::Style;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_kit_assets::IconName;

use super::AppMenu;
use crate::inspector::colors::{rgba, swatch, Slot, LOOKS};
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Height of the color bar at the top of the canvas menu, with the rule under it.
const BAR: f32 = 34.0 + 9.0;
/// Height added by the open palette.
const PALETTE: f32 = 32.0;

/// What the color bar of the canvas menu has open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quick {
    /// The ready-made looks.
    Looks,
    /// The palette of one color.
    Color(Slot),
}

/// Height of the color bar, at its tallest when `open`.
pub(super) fn height(open: bool) -> f32 {
    if open {
        BAR + PALETTE
    } else {
        BAR
    }
}

impl Workspace {
    /// The style of the first selected shape, when the canvas menu acts on shapes.
    pub(super) fn quick_style(&self) -> Option<Style> {
        let doc = self.doc()?;
        doc.selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .find(|e| crate::canvas::guides::is_shape(e))
            .map(|e| e.style.clone())
    }

    /// The color bar of the canvas menu: fill, border, text and looks, each opening its swatches below.
    ///
    /// A swatch applies to the selection and leaves the menu open, so colors can be tried one after another.
    pub(super) fn render_quick(
        &self,
        t: &Tokens,
        m: &AppMenu,
        style: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hov = t.hover;
        let wash = t.accent_wash;
        let button = |id: &'static str, which: Quick| {
            let on = m.quick == Some(which);
            div()
                .id(id)
                .h(px(28.0))
                .min_w(px(30.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(5.0))
                .rounded(px(5.0))
                .cursor_pointer()
                .hover(move |s| s.bg(hov))
                .when(on, |d| d.bg(wash))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(m) = this.app_menu.as_mut() {
                        m.quick = (m.quick != Some(which)).then_some(which);
                        cx.notify();
                    }
                }))
        };
        let fill = style.fill.map_or(t.shape_fill, rgba);
        let border = style.border.map_or(t.ink, rgba);
        let text = style.text_color.map_or(t.ink, rgba);
        let tip = |label: &'static str| {
            move |w: &mut gpui::Window, cx: &mut gpui::App| {
                gpui_component::tooltip::Tooltip::new(label).build(w, cx)
            }
        };
        let bar = div()
            .h(px(34.0))
            .px(px(2.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(
                button("quick-fill", Quick::Color(Slot::Fill))
                    .tooltip(tip(Slot::Fill.label(false)))
                    .child(
                        div()
                            .size(px(16.0))
                            .rounded_full()
                            .border_1()
                            .border_color(t.hairline_strong)
                            .bg(fill),
                    ),
            )
            .child(
                button("quick-border", Quick::Color(Slot::Border))
                    .tooltip(tip(Slot::Border.label(false)))
                    .child(
                        div()
                            .size(px(16.0))
                            .rounded_full()
                            .border_2()
                            .border_color(border),
                    ),
            )
            .child(
                button("quick-text", Quick::Color(Slot::Text))
                    .tooltip(tip(Slot::Text.label(false)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::BOLD)
                            .line_height(px(13.0))
                            .child("A")
                            .child(div().w(px(14.0)).h(px(3.0)).rounded(px(2.0)).bg(text)),
                    ),
            )
            .child(div().w(px(1.0)).h(px(18.0)).mx(px(4.0)).bg(t.hairline))
            .child(
                button("quick-looks", Quick::Looks)
                    .text_size(px(12.0))
                    .text_color(t.text_muted)
                    .child(tr!("menu.looks"))
                    .child(crate::ui::icon(IconName::ChevronDown, t.text_muted, 11.0)),
            );
        let palette = m.quick.map(|q| {
            let swatches: Vec<_> = match q {
                Quick::Looks => std::iter::once(None)
                    .chain(LOOKS.iter().copied().map(Some))
                    .enumerate()
                    .map(|(i, look)| {
                        let on = look.map(|l| (Some(l.0), Some(l.1)))
                            == Some((style.fill, style.border))
                            || (look.is_none() && style.fill.is_none() && style.border.is_none());
                        swatch(
                            t,
                            format!("quick-look-{i}"),
                            look.map(|l| l.0),
                            look.map(|l| l.1),
                            on,
                            18.0,
                            true,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.set_look(look, cx)))
                        .into_any_element()
                    })
                    .collect(),
                Quick::Color(slot) => std::iter::once(None)
                    .chain(slot.palette().iter().copied().map(Some))
                    .enumerate()
                    .map(|(i, c)| {
                        swatch(
                            t,
                            format!("quick-{slot:?}-{i}"),
                            c,
                            None,
                            c == slot.get(style),
                            18.0,
                            true,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.set_color(slot, c, cx)))
                        .into_any_element()
                    })
                    .collect(),
            };
            div()
                .h(px(PALETTE))
                .px(px(4.0))
                .flex()
                .items_center()
                .gap(px(1.0))
                .children(swatches)
        });
        div()
            .id(SharedString::from("quick"))
            .flex()
            .flex_col()
            .child(bar)
            .children(palette)
            .child(div().h(px(1.0)).my(px(4.0)).bg(t.hairline))
            .into_any_element()
    }
}
