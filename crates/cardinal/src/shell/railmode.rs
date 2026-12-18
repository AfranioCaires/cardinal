use crate::theme::tokens::{inset, space};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Styled,
};

use crate::io::RailMode;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Size of the miniature drawn in each mode card.
const W: f32 = 132.0;
const H: f32 = 84.0;

/// A miniature window showing how the tool rail looks in `mode`.
fn preview(tokens: &Tokens, mode: RailMode) -> Div {
    let dot = |on: bool| {
        div()
            .size(px(8.0))
            .flex_none()
            .rounded(ui::radius(ui::Component::Chip))
            .bg(if on {
                tokens.accent
            } else {
                tokens.hairline_strong
            })
    };
    let bar = |w: f32| {
        div()
            .w(px(w))
            .h(px(4.0))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.hairline_strong)
    };
    let narrow = || {
        div()
            .w(px(18.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(space::TIGHT))
            .pt(px(space::RELATED))
            .bg(tokens.chrome)
            .border_r_1()
            .border_color(tokens.hairline)
            .child(dot(true))
            .children((0..5).map(|_| dot(false)))
    };
    let wide = || {
        div()
            .w(px(60.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(space::TIGHT))
            .pt(px(space::RELATED))
            .px(px(inset::POPOVER))
            .bg(tokens.chrome)
            .border_r_1()
            .border_color(tokens.hairline)
            .children((0..6).map(|i| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::TIGHT))
                    .child(dot(i == 0))
                    .child(bar(if i % 2 == 0 { 34.0 } else { 24.0 }))
            }))
    };
    let shape = |x: f32, y: f32| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(28.0))
            .h(px(14.0))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.shape_fill)
            .border_1()
            .border_color(tokens.ink_muted)
    };
    let sheet = div()
        .relative()
        .flex_1()
        .h_full()
        .bg(tokens.sheet)
        .child(shape(28.0, 16.0))
        .child(shape(52.0, 50.0));
    let frame = div().relative().w(px(W)).h(px(H)).flex().bg(tokens.chrome);
    match mode {
        RailMode::Compact => frame.child(narrow()).child(sheet),
        RailMode::Wide => frame.child(wide()).child(sheet),
    }
}

impl Workspace {
    /// One card per rail mode, each with a miniature of the rail; the current mode is outlined in the accent.
    pub(crate) fn rail_mode_picker(
        &self,
        tokens: &Tokens,
        id: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.settings.tool_rail;
        let cards: Vec<_> = RailMode::ALL
            .iter()
            .map(|mode| {
                let mode = *mode;
                let on = mode == current;
                let card = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::LABEL))
                    .child(
                        div()
                            .rounded(ui::radius(ui::Component::Control))
                            .p(px(inset::ICON))
                            .border_2()
                            .border_color(if on {
                                tokens.accent
                            } else {
                                gpui::transparent_black().into()
                            })
                            .child(
                                div()
                                    .rounded(ui::radius(ui::Component::ListRow))
                                    .border_1()
                                    .border_color(tokens.hairline_strong)
                                    .overflow_hidden()
                                    .child(preview(tokens, mode)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .when(on, |d| {
                                d.text_color(tokens.accent_text)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!on, |d| d.text_color(tokens.text_muted))
                            .child(mode.label()),
                    );
                ui::plain_button(SharedString::from(format!("{id}-{mode:?}")))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_rail_mode(mode, cx)))
                    .child(card)
            })
            .collect();
        div()
            .flex()
            .gap(px(space::GROUPS))
            .children(cards)
            .into_any_element()
    }
}
