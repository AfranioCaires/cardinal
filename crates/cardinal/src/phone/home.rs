use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, SharedString, Window,
};
use gpui_kit_assets::IconName;

use super::{Phone, TAP};
use crate::theme::tokens::{space, Control, TextRole};

use crate::ui::{self, ButtonSize, ButtonVariant, Face as _};

/// The kinds the sheet of new diagrams offers, the ones that read well on a phone first.
const KINDS: [DiagramKind; 9] = [
    DiagramKind::Flowchart,
    DiagramKind::SystemDesign,
    DiagramKind::MindMap,
    DiagramKind::Sequence,
    DiagramKind::Free,
    DiagramKind::C4,
    DiagramKind::State,
    DiagramKind::Bpmn,
    DiagramKind::OrgChart,
];

/// Side margin of the phone screens.
pub(super) const MARGIN: f32 = 16.0;

impl Phone {
    pub(super) fn render_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = self.tokens;
        let insets = window.insets().effective();
        let header = div()
            .h(px(TAP))
            .px(px(MARGIN))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .child(crate::shell::titlebar::brand_mark_sized(&tokens, 14.0))
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("cardinal"),
            );
        let title = div()
            .px(px(MARGIN))
            .pt(px(space::RELATED))
            .pb(px(space::GROUPS))
            .flex()
            .flex_col()
            .gap(px(space::LABEL))
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Heading))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("phone.files")),
            )
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Body))
                    .text_color(tokens.text_muted)
                    .child(if self.docs.is_empty() {
                        tr!("phone.in_this_browser").to_string()
                    } else {
                        tr!("phone.in_this_browser_count", count = self.docs.len())
                    }),
            );
        let list = if self.docs.is_empty() {
            self.render_empty(cx)
        } else {
            self.render_list(cx)
        };
        let failure = self.failure.as_ref().map(|failure| {
            div()
                .mx(px(MARGIN))
                .mb(px(space::RELATED))
                .p(px(space::ROWS))
                .rounded(ui::radius(ui::Component::Control))
                .bg(tokens.danger_wash)
                .text_size(ui::text_size(TextRole::Body))
                .flex()
                .flex_col()
                .gap(px(space::LABEL))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(failure.title.clone()),
                )
                .child(
                    div()
                        .text_color(tokens.text_muted)
                        .child(failure.detail.clone()),
                )
        });
        let actions = div()
            .px(px(MARGIN))
            .pt(px(space::RELATED))
            .pb(px(space::RELATED).max(insets.bottom))
            .flex()
            .gap(px(space::RELATED))
            .child(
                touch(ui::control(
                    "phone-open",
                    ButtonVariant::Secondary,
                    ButtonSize::Default,
                ))
                .flex_1()
                .icon_caption(IconName::Upload, tr!("phone.open_file"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_file(cx))),
            )
            .child(
                touch(ui::control(
                    "phone-new",
                    ButtonVariant::Primary,
                    ButtonSize::Default,
                ))
                .flex_1()
                .icon_caption(IconName::Plus, tr!("phone.new"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.new_open = true;
                    cx.notify();
                })),
            );
        let screen = div()
            .size_full()
            .flex()
            .flex_col()
            .pt(insets.top)
            .bg(tokens.chrome)
            .child(header)
            .child(title)
            .children(failure)
            .child(div().flex_1().min_h(px(0.0)).child(list))
            .child(actions);
        div()
            .size_full()
            .relative()
            .child(screen)
            .when(self.new_open, |this| {
                this.child(self.render_new_sheet(window, cx))
            })
            .into_any_element()
    }

    fn render_empty(&self, _cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::LABEL))
            .px(px(MARGIN * 2.0))
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("phone.empty_title")),
            )
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Body))
                    .text_color(tokens.text_muted)
                    .text_center()
                    .child(tr!("phone.empty_detail")),
            )
            .into_any_element()
    }

    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let rows = self.docs.iter().map(|doc| {
            let id = doc.id;
            let detail = doc.diagram.kind.label();
            ui::plain_button(SharedString::from(format!("phone-doc-{id}")))
                .w_full()
                .h(ui::height(Control::TouchRow))
                .px(px(MARGIN))
                .justify_start()
                .border_b_1()
                .border_color(tokens.hairline)
                .accessibility_label(doc.title())
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .items_start()
                        .child(
                            div()
                                .text_size(ui::text_size(TextRole::Title))
                                .text_color(tokens.text)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(doc.title()),
                        )
                        .child(
                            div()
                                .text_size(ui::text_size(TextRole::Label))
                                .text_color(tokens.text_muted)
                                .child(detail),
                        ),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.reopen(id, cx)))
        });
        div()
            .id("phone-docs")
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    /// The sheet that rises from the bottom with the kinds of diagram to start.
    fn render_new_sheet(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let insets = window.insets().effective();
        let rows = KINDS.into_iter().map(|kind| {
            ui::plain_button(SharedString::from(format!("phone-kind-{}", kind as usize)))
                .w_full()
                .h(ui::height(Control::Touch))
                .px(px(MARGIN))
                .justify_start()
                .child(
                    div()
                        .flex_1()
                        .text_size(ui::text_size(TextRole::Title))
                        .text_color(tokens.text)
                        .child(kind.label()),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.start(kind, cx)))
        });
        let sheet = div()
            .id("phone-new-sheet")
            .occlude()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .max_h(px(560.0))
            .pb(insets.bottom)
            .bg(tokens.raised)
            .rounded_t(ui::radius(ui::Component::Dialog))
            .shadow(ui::shadow(
                &tokens,
                crate::theme::tokens::Elevation::Floating,
            ))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(52.0))
                    .pl(px(MARGIN))
                    .pr(px(space::RELATED))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(ui::text_size(TextRole::Title))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("phone.new")),
                    )
                    .child(
                        touch_icon(ui::control(
                            "phone-new-close",
                            ButtonVariant::Icon,
                            ButtonSize::Bar,
                        ))
                        .icon(IconName::X)
                        .tooltip(tr!("phone.close"))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.new_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(
                div()
                    .id("phone-kinds")
                    .flex()
                    .flex_col()
                    .px(px(space::RELATED))
                    .pb(px(space::RELATED))
                    .overflow_y_scroll()
                    .children(rows),
            );
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("phone-new-scrim")
                    .absolute()
                    .inset_0()
                    .bg(gpui::black().opacity(0.4))
                    // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                            this.new_open = false;
                            cx.notify();
                        }),
                    ),
            )
            .child(sheet)
            .into_any_element()
    }
}

/// A kit text button grown to the height a finger taps.
pub(super) fn touch(button: gpui_component::button::Button) -> gpui_component::button::Button {
    button
        .h(ui::height(Control::Touch))
        .text_size(ui::text_size(TextRole::Title))
}

/// A kit icon button grown to the square a finger taps.
pub(super) fn touch_icon(button: gpui_component::button::Button) -> gpui_component::button::Button {
    button.size(ui::height(Control::Touch))
}
