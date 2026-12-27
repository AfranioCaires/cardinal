use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, SharedString, Window,
};
use gpui_kit_assets::IconName;

use super::{backdrop, sheet, Phone, TAP};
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

/// The name of diagram kind `kind` short enough for a tile or a list line on a phone.
fn short_label(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Flowchart => tr!("phone.kind_flowchart"),
        DiagramKind::SystemDesign => tr!("phone.kind_architecture"),
        DiagramKind::MindMap => tr!("phone.kind_mind_map"),
        DiagramKind::Sequence => tr!("phone.kind_sequence"),
        DiagramKind::Free => tr!("phone.kind_whiteboard"),
        DiagramKind::C4 => tr!("phone.kind_c4"),
        DiagramKind::State => tr!("phone.kind_states"),
        DiagramKind::Bpmn => tr!("phone.kind_bpmn"),
        DiagramKind::OrgChart => tr!("phone.kind_org_chart"),
        other => other.label(),
    }
}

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
        // The gear's glyph, not its tap square, lines up with the margin.
        let glyph = crate::theme::tokens::Region::Touch.icon().px();
        let header = div()
            .h(px(TAP))
            .pl(px(MARGIN))
            .pr(px(MARGIN - (TAP - glyph) / 2.0))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .child(crate::shell::titlebar::brand_mark_sized(&tokens, 14.0))
            .child(
                div()
                    .flex_1()
                    .text_size(ui::text_size(TextRole::Title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("cardinal"),
            )
            .child(
                touch_icon(ui::control(
                    "phone-settings",
                    ButtonVariant::Icon,
                    ButtonSize::Default,
                ))
                .icon(IconName::Settings)
                .tooltip(tr!("phone.settings"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.show(
                        super::Screen::Settings(super::preferences::Page::Main),
                        true,
                        cx,
                    )
                })),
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
        let tools =
            (!self.docs.is_empty()).then(|| {
                div()
                    .px(px(MARGIN))
                    .pb(px(space::RELATED))
                    .flex()
                    .gap(px(space::RELATED))
                    .child(div().flex_1().min_w(px(0.0)).child(
                        ui::touch_input(&self.search).prefix(div().pr(px(space::INSIDE)).child(
                            ui::icon_sized(IconName::Search, tokens.text_muted, ui::Region::Button),
                        )),
                    ))
                    .child(
                        touch(ui::control(
                            "phone-sort",
                            ButtonVariant::Secondary,
                            ButtonSize::Default,
                        ))
                        .icon_caption(
                            IconName::ArrowDownNarrowWide,
                            if self.by_name {
                                tr!("phone.sort_name")
                            } else {
                                tr!("phone.sort_recent")
                            },
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.by_name = !this.by_name;
                                cx.notify();
                            },
                        )),
                    )
            });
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
                    this.new_sheet = Some(sheet::Drawer::opening(
                        ui::motion::now(cx),
                        cx.reduce_motion(),
                    ));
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
            .children(tools)
            .children(failure)
            .child(div().flex_1().min_h(px(0.0)).child(list))
            .child(actions);
        let sheet = self
            .new_sheet
            .as_ref()
            .or(self.managing.as_ref().map(|managed| &managed.sheet));
        div()
            .size_full()
            .relative()
            .child(backdrop::behind(screen, sheet, window, cx))
            .when(self.new_sheet.is_some(), |this| {
                this.child(self.render_new_sheet(window, cx))
            })
            .children(self.render_managing(window, cx))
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

    /// The files the list shows: those whose name holds the searched words, in the chosen order.
    fn shown(&self, cx: &Context<Self>) -> Vec<&crate::doc::Document> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut shown: Vec<_> = self
            .docs
            .iter()
            .filter(|doc| query.is_empty() || doc.title().to_lowercase().contains(&query))
            .collect();
        if self.by_name {
            shown.sort_by_cached_key(|doc| doc.title().to_lowercase());
        }
        shown
    }

    fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let shown = self.shown(cx);
        if shown.is_empty() {
            return div()
                .size_full()
                .pt(px(space::SECTIONS))
                .px(px(MARGIN * 2.0))
                .text_center()
                .text_size(ui::text_size(TextRole::Body))
                .text_color(tokens.text_muted)
                .child(tr!("phone.no_results"))
                .into_any_element();
        }
        let last = shown.len().saturating_sub(1);
        let rows = shown.into_iter().enumerate().map(|(i, doc)| {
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
                                        .child(short_label(doc.diagram.kind)),
                                ),
                        ),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.reopen(id, cx)));
            // The line between rows starts under the names, as iOS and Android lists draw it; a colored border on the
            // kit button would outline the whole row instead, since its focus border takes that color.
            let more = touch_icon(ui::control(
                SharedString::from(format!("phone-doc-more-{id}")),
                ButtonVariant::Icon,
                ButtonSize::Default,
            ))
            .icon(IconName::Ellipsis)
            .tooltip(tr!("phone.more"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.manage(id, cx)));
            let line = div()
                .flex()
                .items_center()
                .pr(px(space::INSIDE))
                .child(div().flex_1().min_w(px(0.0)).child(button))
                .child(more);
            div().child(line).when(i < last, |row| {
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

    /// Lowers the sheet of new diagrams, and drops it once it is down.
    fn close_new(&mut self, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(drawer) = self.new_sheet.as_mut().filter(|drawer| !drawer.closing()) else {
            return;
        };
        let number = drawer.close(now, reduced);
        let duration = drawer.duration();
        self.after_new_closes(duration, number, cx);
    }

    fn after_new_closes(
        &mut self,
        duration: std::time::Duration,
        number: u64,
        cx: &mut Context<Self>,
    ) {
        sheet::after_close(
            duration,
            move |this: &Self| {
                this.new_sheet
                    .as_ref()
                    .is_some_and(|drawer| drawer.gone(number))
            },
            |this, cx| {
                this.new_sheet = None;
                this.new_all = false;
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    fn pull_new(&mut self, phase: gpui::TouchPhase, y: f32, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(drawer) = &mut self.new_sheet else {
            return;
        };
        let closed = drawer.follow(phase, y, now, reduced);
        let duration = drawer.duration();
        match closed {
            Some(number) => self.after_new_closes(duration, number, cx),
            None => cx.notify(),
        }
    }

    /// The tile that starts a blank diagram of `kind`, pictured by the cover of its first example.
    fn kind_tile(&self, kind: DiagramKind, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        self.tile(
            SharedString::from(format!("phone-kind-{}", kind as usize)),
            short_label(kind),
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
        let Some(drawer) = &self.new_sheet else {
            return div().into_any_element();
        };
        let tokens = self.tokens;
        let insets = window.insets().effective();
        let content = if self.new_all {
            crate::kinds::Category::ALL
                .into_iter()
                .filter_map(|category| {
                    let tiles: Vec<AnyElement> =
                        crate::shell::start::catalog::kinds(Some(category))
                            .map(|kind| self.kind_tile(kind, cx))
                            .collect();
                    (!tiles.is_empty()).then(|| self.section(category.label(), tiles))
                })
                .collect::<Vec<_>>()
        } else {
            let mut tiles: Vec<AnyElement> = KINDS
                .into_iter()
                .map(|kind| self.kind_tile(kind, cx))
                .collect();
            tiles.push(
                self.tile(
                    "phone-kind-all".into(),
                    tr!("phone.all_kinds"),
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            gpui_component::Icon::new(IconName::LayoutGrid)
                                .size(px(20.0))
                                .text_color(tokens.text_muted),
                        )
                        .into_any_element(),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.new_all = true;
                    cx.notify();
                }))
                .into_any_element(),
            );
            vec![self.section(tr!("phone.diagrams"), tiles)]
        };
        let title = if self.new_all {
            tr!("phone.all_kinds")
        } else {
            tr!("phone.new")
        };
        let header = div()
            .h(px(44.0))
            .pl(px(MARGIN))
            .pr(px(space::RELATED))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::LABEL))
                    .when(self.new_all, |row| {
                        row.ml(px(space::RELATED - MARGIN)).child(
                            touch_icon(ui::control(
                                "phone-new-back",
                                ButtonVariant::Icon,
                                ButtonSize::Bar,
                            ))
                            .icon(IconName::ChevronLeft)
                            .tooltip(tr!("phone.back"))
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.new_all = false;
                                    cx.notify();
                                },
                            )),
                        )
                    })
                    .child(
                        div()
                            .text_size(ui::text_size(TextRole::Body))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    ),
            )
            .child(
                touch_icon(ui::control(
                    "phone-new-close",
                    ButtonVariant::Icon,
                    ButtonSize::Bar,
                ))
                .icon(IconName::X)
                .tooltip(tr!("phone.close"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_new(cx))),
            );
        let closing = drawer.closing();
        let (offset, scrim) = sheet::sample(drawer, window, cx);
        let sheet = div()
            .id("phone-new-sheet")
            .occlude()
            .absolute()
            .bottom(px(-offset))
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
            .child(drawer.measure())
            .child(sheet::below(tokens.raised))
            .child(sheet::grip(drawer.grasp(), cx.entity(), Self::pull_new))
            .when(tokens.dark, |sheet| {
                sheet.border_t_1().border_color(tokens.hairline_strong)
            })
            .child(
                div()
                    .child(
                        div()
                            .pt(px(space::LABEL))
                            .child(sheet::handle(tokens.hairline_strong)),
                    )
                    .child(header),
            )
            .child(
                div()
                    .id("phone-kinds")
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .track_scroll(drawer.grasp().content())
                    .px(px(MARGIN))
                    .pb(px(MARGIN))
                    .flex()
                    .flex_col()
                    .gap(px(space::SECTIONS))
                    .children(content),
            );
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("phone-new-scrim")
                    .absolute()
                    .inset_0()
                    .bg(gpui::black().opacity(scrim))
                    .when(!closing, |scrim| {
                        // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                        scrim.occlude().on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| this.close_new(cx)),
                        )
                    }),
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
    ui::icon_at(button.size(ui::height(Control::Touch)), ui::Region::Touch)
}
