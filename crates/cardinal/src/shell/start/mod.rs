//! The start screen shown when no document is open: new-diagram actions and recent files.
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;
use gpui::{
    div, prelude::*, px, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use gpui_component::scroll::ScrollableElement as _;

use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::Workspace;

impl Workspace {
    /// Renders the start screen, listing at most eight recent files.
    pub fn render_start(&mut self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let hov = t.hover;
        let action =
            |id: &'static str, label: &'static str, detail: &'static str, keys: &'static str| {
                div()
                    .id(id)
                    .h(px(44.0))
                    .px(px(12.0))
                    .mx(px(-12.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(t.text_muted)
                                    .child(detail),
                            ),
                    )
                    .child(ui::kbd(t, keys))
            };
        let mut recent = div().flex().flex_col();
        for (i, r) in self.settings.recent.iter().enumerate().take(8) {
            let path = r.path.clone();
            let name = r
                .path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default();
            let dir = r
                .path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            recent = recent.child(
                div()
                    .id(SharedString::from(format!("recent-{i}")))
                    .h(px(36.0))
                    .px(px(12.0))
                    .mx(px(-12.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_path(&path, cx)))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .whitespace_nowrap()
                            .child(SharedString::from(name)),
                    )
                    .when(r.legacy, |d| {
                        d.child(
                            div()
                                .px(px(5.0))
                                .rounded(px(3.0))
                                .bg(t.accent_wash)
                                .text_color(t.accent_text)
                                .text_size(px(10.5))
                                .child("brModelo 3"),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_size(px(11.5))
                            .text_color(t.text_muted)
                            .child(SharedString::from(dir)),
                    ),
            );
        }
        let has_recent = !self.settings.recent.is_empty();
        let recovered = self.recovered;
        div()
            .flex_1()
            .min_h(px(0.0))
            .bg(t.panel)
            .flex()
            .justify_center()
            .id("start")
            .overflow_y_scrollbar()
            .child(
                div()
                    .w(px(560.0))
                    .pt(px(88.0))
                    .pb(px(48.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(26.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Cardinal"),
                    )
                    .child(
                        div()
                            .pt(px(4.0))
                            .pb(px(28.0))
                            .text_size(px(13.5))
                            .text_color(t.text_muted)
                            .child(tr!("shell.tagline")),
                    )
                    .when(recovered > 0, |d| {
                        d.child(
                            div()
                                .mb(px(20.0))
                                .p(px(12.0))
                                .rounded(px(6.0))
                                .bg(t.accent_wash)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div().text_size(px(12.5)).child(SharedString::from(tr_n!(
                                        "shell.unsaved",
                                        recovered
                                    ))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(6.0))
                                        .child(
                                            ui::button(
                                                t,
                                                "discard",
                                                tr!("shell.discard"),
                                                ui::Kind::Quiet,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    crate::io::discard_recoverable();
                                                    this.recovered = 0;
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                        .child(
                                            ui::button(
                                                t,
                                                "recover",
                                                tr!("shell.recover"),
                                                ui::Kind::Primary,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.recover(cx)),
                                            ),
                                        ),
                                ),
                        )
                    })
                    .child(
                        action(
                            "new-c",
                            tr!("menu.new_conceptual"),
                            tr!("shell.new_conceptual_detail"),
                            "Ctrl N",
                        )
                        .on_click(
                            cx.listener(|this, _, _, cx| this.new_doc(DiagramKind::Conceptual, cx)),
                        ),
                    )
                    .child(
                        action(
                            "new-l",
                            tr!("menu.new_logical"),
                            tr!("shell.new_logical_detail"),
                            "Ctrl Shift N",
                        )
                        .on_click(
                            cx.listener(|this, _, _, cx| this.new_doc(DiagramKind::Logical, cx)),
                        ),
                    )
                    .child(
                        action("open", tr!("menu.open"), tr!("shell.open_detail"), "Ctrl O")
                            .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))),
                    )
                    .when(has_recent, |d| {
                        d.child(ui::section_label(t, tr!("shell.recent")))
                            .child(recent)
                    })
                    .child(
                        div()
                            .pt(px(36.0))
                            .flex()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child(tr!("shell.all_commands"))
                            .child(div().font_family(MONO_FONT).child("Ctrl K")),
                    ),
            )
    }
}
