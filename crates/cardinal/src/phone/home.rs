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

/// The height of the picture of a tile in the sheet of new diagrams, about the shape of a phone's diagram.
const TILE_PICTURE_H: f32 = 64.0;

/// The side of the miniature of a diagram in the list of files.
const ROW_PICTURE: f32 = 44.0;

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
        let last = self.docs.len().saturating_sub(1);
        let rows = self.docs.iter().enumerate().map(|(i, doc)| {
            let id = doc.id;
            let button = ui::plain_button(SharedString::from(format!("phone-doc-{id}")))
                .w_full()
                .h(ui::height(Control::TouchRow))
                .px(px(MARGIN))
                .justify_start()
                .accessibility_label(doc.title())
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .items_center()
                        .gap(px(space::ROWS))
                        .child(
                            div()
                                .flex_none()
                                .size(px(ROW_PICTURE))
                                .p(px(space::INSIDE))
                                .rounded(ui::radius(ui::Component::Control))
                                .border_1()
                                .border_color(tokens.hairline)
                                .bg(tokens.sheet)
                                .overflow_hidden()
                                .child(crate::starters::picture(&doc.diagram, &tokens)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .items_start()
                                .child(
                                    div()
                                        .w_full()
                                        .text_size(ui::text_size(TextRole::Body))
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
                                        .child(doc.diagram.kind.label()),
                                ),
                        ),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.reopen(id, cx)));
            // The line between rows starts under the names, as iOS and Android lists draw it; a colored border on the
            // kit button would outline the whole row instead, since its focus border takes that color.
            div().child(button).when(i < last, |row| {
                row.child(
                    div()
                        .ml(px(MARGIN + ROW_PICTURE + space::ROWS))
                        .h(px(1.0))
                        .bg(tokens.hairline),
                )
            })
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

    /// One choice of the sheet of new diagrams: a picture of what it starts with, and its name under it.
    fn tile(
        &self,
        id: SharedString,
        label: &'static str,
        picture: AnyElement,
    ) -> gpui_component::button::Button {
        let tokens = self.tokens;
        ui::plain_button(id)
            .w_full()
            .accessibility_label(label)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(space::LABEL))
                    .child(
                        div()
                            .w_full()
                            .h(px(TILE_PICTURE_H))
                            .p(px(space::INSIDE))
                            .rounded(ui::radius(ui::Component::Control))
                            .border_1()
                            .border_color(tokens.hairline)
                            .bg(tokens.sheet)
                            .overflow_hidden()
                            .child(picture),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(ui::text_size(TextRole::Label))
                            .line_height(ui::line_height(TextRole::Label))
                            .text_color(tokens.text)
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(label),
                    ),
            )
    }

    fn section(&self, label: &'static str, tiles: Vec<AnyElement>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Label))
                    .text_color(self.tokens.text_muted)
                    .child(label),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap_x(px(space::RELATED))
                    .gap_y(px(space::ROWS))
                    .children(tiles),
            )
    }

    /// The sheet that rises from the bottom with the kinds of diagram to start blank.
    fn render_new_sheet(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let insets = window.insets().effective();
        let blank = KINDS
            .into_iter()
            .map(|kind| {
                self.tile(
                    SharedString::from(format!("phone-kind-{}", kind as usize)),
                    kind.label(),
                    crate::templates::Template::ALL
                        .into_iter()
                        .find(|template| template.kind == kind)
                        .map_or_else(
                            || {
                                crate::thumb::thumbnail(kind, tokens.text_muted, tokens.sheet)
                                    .into_any_element()
                            },
                            |template| crate::starters::cover(template, &tokens, false),
                        ),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.start(kind, cx)))
                .into_any_element()
            })
            .collect();
        let sheet = div()
            .id("phone-new-sheet")
            .occlude()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .max_h(window.viewport_size().height - insets.top - px(space::SECTIONS))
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
                div().pt(px(space::LABEL)).flex().justify_center().child(
                    div()
                        .w(px(36.0))
                        .h(px(4.0))
                        .rounded_full()
                        .bg(tokens.hairline),
                ),
            )
            .child(
                div()
                    .h(px(44.0))
                    .pl(px(MARGIN))
                    .pr(px(space::RELATED))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(ui::text_size(TextRole::Body))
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
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(MARGIN))
                    .pb(px(MARGIN))
                    .flex()
                    .flex_col()
                    .gap(px(space::SECTIONS))
                    .child(self.section(tr!("phone.diagrams"), blank)),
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
