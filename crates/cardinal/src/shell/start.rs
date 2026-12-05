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

/// The tiles that create blank diagrams and the cards that open templates.
mod cards;
/// Kind categories and what each kind is for.
pub mod catalog;
/// The gallery dialog, saving diagrams as templates and removing them.
mod gallery;
/// The recent files table.
mod recent;
/// The covers of the templates, drawn small and monochrome.
mod starters;
/// The settings shortcut at the foot of the sidebar.
mod status;
/// Small sketches of each diagram kind for the blank tiles.
mod thumb;

pub use catalog::{Category, StartTab};
pub use recent::RecentDelegate;

/// Group name tying the drop overlay to the start screen area files are dragged over.
const DROP_GROUP: &str = "start-drop";

/// A full-area hint that appears only while files are dragged over the start screen.
fn drop_overlay(tokens: &Tokens) -> impl IntoElement {
    let wash = tokens.accent_wash;
    let accent = tokens.accent;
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
                .text_color(tokens.accent_text)
                .child(tr!("start.drop_hint")),
        )
}

impl Workspace {
    /// Asks for confirmation, then deletes the autosaves left by the last session without opening them.
    pub(crate) fn discard_autosaves(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) {
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("shell.discard_title"),
            tr!("shell.discard_detail"),
            vec![
                (tr!("shell.discard"), ui::Kind::Danger),
                (tr!("shell.cancel"), ui::Kind::Quiet),
            ],
            1,
            |this, choice, _, cx| {
                if choice != 0 {
                    return;
                }
                crate::io::discard_recoverable();
                this.recovered = 0;
                cx.notify();
            },
        );
        self.ask(confirm, window, cx);
    }

    /// Renders the start screen: template categories on the left, templates and recent files on the right.
    pub fn render_start(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        self.paper_covers(cx);
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .child(self.render_start_sidebar(tokens, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .relative()
                    .group(DROP_GROUP)
                    .child(self.render_start_main(tokens, cx))
                    // The overlay takes the pointer, so it only exists during a drag or the cards below lose their hover.
                    .when(cx.has_active_drag(), |d| d.child(drop_overlay(tokens))),
            )
    }

    fn render_start_main(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(tokens.sheet)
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
                    .child(self.render_start_header(tokens, cx))
                    .children(self.render_recovery(tokens, cx))
                    .children(self.render_start_tab(tokens, cx)),
            )
    }

    /// What the chosen sidebar entry lists: every category's cards, one category's, or the recent files.
    fn render_start_tab(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        match self.start_tab {
            StartTab::All => self.create_blocks(tokens, None, cx),
            StartTab::Of(category) => self.create_blocks(tokens, Some(category), cx),
            StartTab::Mine => vec![self.mine_block(tokens, cx)],
            StartTab::Recent => vec![match self.render_recent(tokens, cx) {
                Some(table) => table.into_any_element(),
                None => div()
                    .text_size(px(13.0))
                    .text_color(tokens.text_muted)
                    .child(tr!("start.no_recent"))
                    .into_any_element(),
            }],
        }
    }

    fn render_start_sidebar(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.start_tab;
        let item =
            |id: SharedString, icon: IconName, label: &'static str, count: usize, tab: StartTab| {
                let on = current == tab;
                let tint = if on {
                    tokens.accent_text
                } else {
                    tokens.text_muted
                };
                ui::plain_button(id)
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(13.0))
                    .when(on, |d| {
                        d.bg(tokens.accent_wash).text_color(tokens.accent_text)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.start_tab = tab;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .min_w(px(0.0))
                            .child(ui::icon(icon, tint, 15.0))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(count.to_string())),
                    )
            };
        let all = item(
            "start-all".into(),
            IconName::LayoutGrid,
            tr!("start.all_templates"),
            DiagramKind::ALL.len() + crate::templates::Template::ALL.len(),
            StartTab::All,
        );
        let recent = item(
            "start-recent".into(),
            IconName::Clock,
            tr!("start.recent"),
            self.settings.recent.len(),
            StartTab::Recent,
        );
        let mine = item(
            "start-mine".into(),
            IconName::Star,
            tr!("start.mine"),
            self.my_templates.len(),
            StartTab::Mine,
        );
        let cats: Vec<_> = Category::ALL
            .into_iter()
            .map(|c| {
                item(
                    SharedString::from(format!("start-cat-{c:?}")),
                    c.icon(),
                    c.label(),
                    c.count(),
                    StartTab::Of(c),
                )
            })
            .collect();
        div()
            .w(px(220.0))
            .flex_none()
            .px(px(10.0))
            .py(px(16.0))
            .bg(tokens.panel)
            .border_r_1()
            .border_color(tokens.hairline)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(all)
            .child(recent)
            .child(mine)
            .child(
                div()
                    .px(px(10.0))
                    .pt(px(14.0))
                    .pb(px(4.0))
                    .text_size(px(11.0))
                    .text_color(tokens.text_muted)
                    .child(tr!("start.categories")),
            )
            .children(cats)
            .child(div().flex_1())
            .child(self.render_start_footer(tokens, cx))
    }

    fn render_start_header(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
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
                ui::plain_button("start-search")
                    .w(px(320.0))
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .bg(tokens.raised)
                    .border_1()
                    .border_color(tokens.hairline)
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_text()
                    .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)))
                    .child(ui::icon(IconName::Search, tokens.text_muted, 14.0))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.0))
                            .text_color(tokens.text_faint)
                            .child(tr!("start.search")),
                    )
                    .child(ui::kbd(tokens, "Ctrl K")),
            )
            .child(
                ui::button(tokens, "start-import", tr!("start.import"), ui::Kind::Quiet)
                    .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))),
            )
    }

    /// The banner offering to restore documents autosaved by a previous session, if any.
    fn render_recovery(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let recovered = self.recovered;
        (recovered > 0).then(|| {
            div()
                .p(px(12.0))
                .rounded(px(6.0))
                .bg(tokens.accent_wash)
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
                            ui::button(tokens, "discard", tr!("shell.discard"), ui::Kind::Quiet)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.discard_autosaves(window, cx)
                                })),
                        )
                        .child(
                            ui::button(tokens, "recover", tr!("shell.recover"), ui::Kind::Primary)
                                .on_click(cx.listener(|this, _, _, cx| this.recover(cx))),
                        ),
                )
        })
    }
}
