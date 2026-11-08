//! The custom title bar: brand mark, document tabs with close buttons and the new-tab menu, built on gpui-component's `TitleBar`.
//!
//! The brand mark is painted as a path (a crow's foot) rather than loaded as an image, so it follows the theme colors.
use crate::workspace::*;
use cardinal_i18n::tr;

use cardinal_core::DiagramKind;
use gpui::{
    div, prelude::*, px, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use gpui_component::TitleBar;
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui::{self, Kind};

/// Paints the brand mark `h` pixels tall; the width follows from the 45-unit design height.
pub(crate) fn brand_mark_sized(t: &Tokens, h: f32) -> gpui::Canvas<()> {
    let (ink, acc) = (t.text, t.accent);
    let k = h / 45.0;
    gpui::canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
            let p = |a: f32, c: f32| gpui::point(px(x + (a - 3.5) * k), px(y + (c - 9.5) * k));
            let w = 5.0 * k;
            let line = |segs: &[((f32, f32), (f32, f32))],
                        color: gpui::Rgba,
                        window: &mut gpui::Window| {
                let mut s = gpui::PathBuilder::stroke(px(w));
                for &((a, c), (d, e)) in segs {
                    s.move_to(p(a, c));
                    s.line_to(p(d, e));
                }
                if let Ok(path) = s.build() {
                    window.paint_path(path, color);
                }
                let mut f = gpui::PathBuilder::fill();
                for &(a, c) in segs.iter().flat_map(|(m, n)| [m, n]) {
                    let o = p(a, c);
                    f.move_to(gpui::point(o.x + px(w / 2.0), o.y));
                    f.arc_to(
                        gpui::point(px(w / 2.0), px(w / 2.0)),
                        px(0.0),
                        false,
                        true,
                        gpui::point(o.x - px(w / 2.0), o.y),
                    );
                    f.arc_to(
                        gpui::point(px(w / 2.0), px(w / 2.0)),
                        px(0.0),
                        false,
                        true,
                        gpui::point(o.x + px(w / 2.0), o.y),
                    );
                    f.close();
                }
                if let Ok(path) = f.build() {
                    window.paint_path(path, color);
                }
            };
            line(
                &[
                    ((6.0, 32.0), (34.0, 32.0)),
                    ((34.0, 32.0), (58.0, 12.0)),
                    ((34.0, 32.0), (58.0, 32.0)),
                    ((34.0, 32.0), (58.0, 52.0)),
                ],
                ink,
                window,
            );
            line(&[((20.0, 22.0), (20.0, 42.0))], acc, window);
        },
    )
    .w(px(h * 57.0 / 45.0))
    .h(px(h))
}

/// The brand mark at title-bar size.
pub(crate) fn brand_mark(t: &Tokens) -> impl IntoElement {
    div().flex().items_center().child(brand_mark_sized(t, 13.0))
}

impl Workspace {
    /// Renders the title bar for the current tabs.
    pub(crate) fn render_titlebar(
        &mut self,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut tabs = div()
            .flex()
            .items_center()
            .h_full()
            .gap(px(2.0))
            .min_w(px(0.0))
            .overflow_hidden();
        let ws = cx.entity().downgrade();
        let me = cx.entity_id();
        for (i, d) in self.docs.iter().enumerate() {
            let active = self.active == Some(i);
            let hov = t.hover;
            let kind = d.diagram.kind;
            let tag = match kind {
                DiagramKind::Conceptual => tr!("shell.chip.conceptual"),
                DiagramKind::Logical => tr!("shell.chip.logical"),
                DiagramKind::Flowchart => tr!("shell.chip.flowchart"),
                DiagramKind::Activity => tr!("shell.chip.activity"),
                DiagramKind::Wbs => tr!("shell.chip.wbs"),
                DiagramKind::Free => tr!("shell.chip.free"),
            };
            let (ws, title, tokens, accent) = (ws.clone(), d.title(), *t, t.accent);
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("tab-{}", d.id)))
                    .group("tab")
                    .h(px(26.0))
                    .pl(px(10.0))
                    .pr(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .rounded(px(5.0))
                    .max_w(px(220.0))
                    .cursor_pointer()
                    .occlude()
                    .when(active, |s| {
                        s.bg(t.panel).border_1().border_color(t.hairline)
                    })
                    .when(!active, |s| s.hover(move |s| s.bg(hov)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active = Some(i);
                        this.after_switch(cx);
                    }))
                    .on_drag(
                        crate::workspace::tabs::TabDrag {
                            from: me,
                            doc: d.id,
                        },
                        move |drag, _, _, cx| {
                            let doc = drag.doc;
                            let _ = ws.update(cx, |w, _| w.tab_drag = Some(doc));
                            crate::workspace::tabs::ghost(tag, title.clone(), tokens, cx)
                        },
                    )
                    .drag_over::<crate::workspace::tabs::TabDrag>(move |s, _, _, _| {
                        s.border_l_2().border_color(accent)
                    })
                    .on_drop(cx.listener(
                        move |this, drag: &crate::workspace::tabs::TabDrag, _, cx| {
                            this.tab_drop_on(drag, i, cx)
                        },
                    ))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if active { t.accent_text } else { t.text_muted })
                            .child(tag),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(if active { t.text } else { t.text_muted })
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(SharedString::from(d.title())),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("close-{}", d.id)))
                            .size(px(18.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.0))
                            .hover(move |s| s.bg(hov))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close_tab(i, window, cx);
                            }))
                            .child(if d.dirty {
                                div()
                                    .size(px(7.0))
                                    .rounded(px(4.0))
                                    .bg(t.text_muted)
                                    .into_any_element()
                            } else {
                                ui::icon(IconName::X, t.text_muted, 12.0).into_any_element()
                            }),
                    ),
            );
        }
        let primary = self.doc().and_then(|d| match d.diagram.kind {
            DiagramKind::Conceptual => Some(tr!("shell.convert_logical")),
            DiagramKind::Logical => Some(if self.side == crate::panels::side::Side::Sql {
                tr!("shell.close_sql")
            } else {
                tr!("shell.generate_sql")
            }),
            _ => None,
        });
        TitleBar::new()
            .bg(t.chrome)
            .border_color(t.hairline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h_full()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .id("brand")
                            .h(px(26.0))
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .rounded(px(5.0))
                            .cursor_pointer()
                            .occlude()
                            .hover({
                                let hov = t.hover;
                                move |s| s.bg(hov)
                            })
                            .when(self.app_menu.is_none(), |d| {
                                d.tooltip(|w, cx| {
                                    gpui_component::tooltip::Tooltip::new(tr!("shell.menu_tip"))
                                        .build(w, cx)
                                })
                            })
                            .when(self.app_menu.is_some(), |d| d.bg(t.hover))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_app_menu(window, cx)),
                            )
                            .child(brand_mark(t)),
                    )
                    .child(tabs)
                    .child(
                        ui::icon_button(t, "new-tab", IconName::Plus, false)
                            .occlude()
                            .when(self.app_menu.is_none(), |b| {
                                b.tooltip(|w, cx| {
                                    gpui_component::tooltip::Tooltip::new(tr!("shell.new_tab_tip"))
                                        .build(w, cx)
                                })
                            })
                            .on_click(cx.listener(|this, ev: &gpui::ClickEvent, window, cx| {
                                let left = (f32::from(ev.position().x) - 20.0).max(6.0);
                                this.toggle_menu(
                                    crate::shell::appmenu::Which::NewTab,
                                    left,
                                    window,
                                    cx,
                                )
                            })),
                    ),
            )
            .child(
                div()
                    .id("titlebar-actions")
                    .occlude()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .pr(px(8.0))
                    .child(
                        div()
                            .id("palette-btn")
                            .h(px(26.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(t.hairline)
                            .bg(t.panel)
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                            )
                            .child(ui::icon(IconName::Search, t.text_muted, 13.0))
                            .child(tr!("shell.commands"))
                            .child(ui::kbd(t, "Ctrl K")),
                    )
                    .when(self.docs.is_empty(), |d| {
                        d.child(
                            ui::icon_button(
                                t,
                                "theme",
                                if self.dark {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                },
                                false,
                            )
                            .tooltip(|w, cx| {
                                gpui_component::tooltip::Tooltip::new(tr!("shell.toggle_theme_tip"))
                                    .build(w, cx)
                            })
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_theme(window, cx)),
                            ),
                        )
                    })
                    .when_some(primary, |d, label| {
                        d.child(
                            ui::button(t, "primary", label, Kind::Primary)
                                .child(ui::kbd(
                                    &Tokens {
                                        text_muted: t.on_accent,
                                        ..*t
                                    },
                                    "Ctrl ↵",
                                ))
                                .on_click(cx.listener(|this, _, _, cx| this.primary_action(cx))),
                        )
                    }),
            )
    }
}
