use cardinal_core::DiagramKind;
use cardinal_i18n::{tr, tr_n};
use gpui::{
    div, prelude::*, px, Context, ExternalPaths, FontWeight, IntoElement, ParentElement,
    SharedString, Styled,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Template categories and what each kind is for.
pub mod catalog;
/// The recent files table.
mod recent;
/// The settings shortcut at the foot of the sidebar.
mod status;
/// Small sketches of each diagram kind for the template cards.
mod thumb;

pub use catalog::Category;

/// Width of a template card; the grid wraps as many as fit.
const CARD_W: f32 = 178.0;

/// Group name tying the drop overlay to the start screen area files are dragged over.
const DROP_GROUP: &str = "start-drop";

/// A full-area hint that appears only while files are dragged over the start screen.
fn drop_overlay(t: &Tokens) -> impl IntoElement {
    let wash = t.accent_wash;
    let accent = t.accent;
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .p(px(16.0))
        .opacity(0.0)
        .group_drag_over::<ExternalPaths>(DROP_GROUP, |s| s.opacity(1.0))
        .child(
            div()
                .size_full()
                .rounded(px(10.0))
                .border_2()
                .border_dashed()
                .border_color(accent)
                .bg(wash)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(15.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.accent_text)
                .child(tr!("start.drop_hint")),
        )
}

impl Workspace {
    /// Renders the start screen: template categories on the left, templates and recent files on the right.
    pub fn render_start(&mut self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .child(self.render_start_sidebar(t, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .relative()
                    .group(DROP_GROUP)
                    .child(self.render_start_main(t, cx))
                    // The overlay takes the pointer, so it only exists during a drag or the cards below lose their hover.
                    .when(cx.has_active_drag(), |d| d.child(drop_overlay(t))),
            )
    }

    fn render_start_main(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(t.sheet)
            .id("start")
            .overflow_y_scrollbar()
            .child(
                        div()
                            .px(px(32.0))
                            .pt(px(24.0))
                            .pb(px(40.0))
                            .flex()
                            .flex_col()
                            .gap(px(22.0))
                            .child(self.render_start_header(t, cx))
                            .children(self.render_recovery(t, cx))
                            .child(self.render_templates(t, cx))
                            .children(self.render_recent(t, cx).map(|table| {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(tr!("shell.recent")),
                                    )
                                    .child(table)
                            })),
                    )
    }

    fn render_start_sidebar(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let hov = t.hover;
        let current = self.start_filter;
        let item = |id: SharedString,
                        label: &'static str,
                        count: Option<usize>,
                        filter: Option<Category>| {
            let on = current == filter;
            div()
                .id(id)
                .h(px(30.0))
                .px(px(10.0))
                .rounded(px(4.0))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .text_size(px(13.0))
                .when(on, |d| d.bg(t.accent_wash).text_color(t.accent_text))
                .when(!on, |d| d.hover(move |s| s.bg(hov)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.start_filter = filter;
                    cx.notify();
                }))
                .child(label)
                .children(count.map(|n| {
                    div()
                        .text_size(px(11.5))
                        .text_color(t.text_muted)
                        .child(SharedString::from(n.to_string()))
                }))
        };
        let all = item("start-all".into(), tr!("start.all_templates"), None, None);
        let cats: Vec<_> = Category::ALL
            .into_iter()
            .map(|c| {
                item(
                    SharedString::from(format!("start-cat-{c:?}")),
                    c.label(),
                    Some(c.count()),
                    Some(c),
                )
            })
            .collect();
        div()
            .w(px(220.0))
            .flex_none()
            .px(px(10.0))
            .py(px(16.0))
            .bg(t.panel)
            .border_r_1()
            .border_color(t.hairline)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(all)
            .child(
                div()
                    .px(px(10.0))
                    .pt(px(14.0))
                    .pb(px(4.0))
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child(tr!("start.categories")),
            )
            .children(cats)
            .child(div().flex_1())
            .child(self.render_start_footer(t, cx))
    }

    fn render_start_header(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("start.title")),
            )
            .child(
                div()
                    .id("start-search")
                    .w(px(320.0))
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_text()
                    .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)))
                    .child(ui::icon(IconName::Search, t.text_muted, 14.0))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.0))
                            .text_color(t.text_faint)
                            .child(tr!("start.search")),
                    )
                    .child(ui::kbd(t, "Ctrl K")),
            )
            .child(
                ui::button(t, "start-import", tr!("start.import"), ui::Kind::Quiet).on_click(
                    cx.listener(|this, _, _, cx| this.open_dialog(cx)),
                ),
            )
    }

    /// The banner offering to restore documents autosaved by a previous session, if any.
    fn render_recovery(&self, t: &Tokens, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let recovered = self.recovered;
        (recovered > 0).then(|| {
            div()
                .p(px(12.0))
                .rounded(px(6.0))
                .bg(t.accent_wash)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .child(SharedString::from(tr_n!("shell.unsaved", recovered))),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            ui::button(t, "discard", tr!("shell.discard"), ui::Kind::Quiet)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::io::discard_recoverable();
                                    this.recovered = 0;
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::button(t, "recover", tr!("shell.recover"), ui::Kind::Primary)
                                .on_click(cx.listener(|this, _, _, cx| this.recover(cx))),
                        ),
                )
        })
    }

    fn render_templates(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = t.accent;
        let cards: Vec<_> = catalog::templates(self.start_filter)
            .map(|kind: DiagramKind| {
                div()
                    .id(SharedString::from(format!("template-{kind:?}")))
                    .w(px(CARD_W))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.new_doc(kind, cx)))
                    .child(
                        div()
                            .h(px(104.0))
                            .p(px(10.0))
                            .rounded(px(6.0))
                            .bg(t.panel)
                            .border_1()
                            .border_color(t.hairline)
                            .hover(move |s| s.border_color(accent))
                            .child(thumb::thumbnail(kind, t.text_muted, t.panel)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(kind.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(t.text_muted)
                                    .child(catalog::detail(kind)),
                            ),
                    )
            })
            .collect();
        div().flex().flex_wrap().gap(px(14.0)).children(cards)
    }
}
