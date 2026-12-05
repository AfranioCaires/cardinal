//! The custom title bar: brand mark, document tabs with close buttons and the new-tab menu, built on gpui-component's `TitleBar`.
//!
//! The brand mark is painted as a path (a crow's foot) rather than loaded as an image, so it follows the theme colors.
use crate::workspace::*;
use cardinal_i18n::tr;

use gpui::{
    div, prelude::*, px, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use gpui_component::TitleBar;
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui::{self, Kind};

/// Paints the brand mark `h` pixels tall; the width follows from the 45-unit design height.
pub(crate) fn brand_mark_sized(tokens: &Tokens, h: f32) -> gpui::Canvas<()> {
    let (ink, acc) = (tokens.text, tokens.accent);
    let scale = h / 45.0;
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let at =
                |a: f32, c: f32| gpui::point(px(x + (a - 3.5) * scale), px(y + (c - 9.5) * scale));
            let w = 5.0 * scale;
            let line = |segs: &[((f32, f32), (f32, f32))],
                        color: gpui::Rgba,
                        window: &mut gpui::Window| {
                let mut pen = gpui::PathBuilder::stroke(px(w));
                for &((from_x, from_y), (to_x, to_y)) in segs {
                    pen.move_to(at(from_x, from_y));
                    pen.line_to(at(to_x, to_y));
                }
                if let Ok(path) = pen.build() {
                    window.paint_path(path, color);
                }
                let mut path_builder = gpui::PathBuilder::fill();
                for &(end_x, end_y) in segs.iter().flat_map(|(m, n)| [m, n]) {
                    let point = at(end_x, end_y);
                    path_builder.move_to(gpui::point(point.x + px(w / 2.0), point.y));
                    path_builder.arc_to(
                        gpui::point(px(w / 2.0), px(w / 2.0)),
                        px(0.0),
                        false,
                        true,
                        gpui::point(point.x - px(w / 2.0), point.y),
                    );
                    path_builder.arc_to(
                        gpui::point(px(w / 2.0), px(w / 2.0)),
                        px(0.0),
                        false,
                        true,
                        gpui::point(point.x + px(w / 2.0), point.y),
                    );
                    path_builder.close();
                }
                if let Ok(path) = path_builder.build() {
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
pub(crate) fn brand_mark(tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .child(brand_mark_sized(tokens, 13.0))
}

/// Narrowest a tab gets when many are open: its kind tag and close button stay visible, the title is cut.
const MIN_TAB: f32 = 64.0;

/// Title bar width taken by everything but the tabs and the actions: side padding, brand button, gaps, the new-tab
/// button and the three window buttons of gpui-component's `TitleBar` (34 px each).
const FIXED_W: f32 = 12.0 + 26.0 + 20.0 + 28.0 + 3.0 * 34.0 + 12.0 + SPACE_W + 10.0;

/// Widest the workspace name button gets: its name is cut past [`SPACE_NAME_W`], and the chevron and padding follow.
const SPACE_W: f32 = SPACE_NAME_W + 30.0;
const SPACE_NAME_W: f32 = 130.0;

impl Workspace {
    /// Renders the title bar for the current tabs.
    ///
    /// Tabs shrink to share the width, as in browsers, down to [`MIN_TAB`]; past that the strip scrolls sideways.
    ///
    /// gpui-component's `TitleBar` never shrinks its content, so the strip is given the width left by the other
    /// parts explicitly, using the actions width measured in the previous frame. During the first-run setup only the
    /// brand mark and the window buttons are shown, so nothing leads out of the setup.
    pub(crate) fn render_titlebar(
        &mut self,
        tokens: &Tokens,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.onboarding.is_some() {
            return TitleBar::new()
                .bg(tokens.chrome)
                .border_color(tokens.hairline)
                .child(
                    div()
                        .h_full()
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .child(brand_mark(tokens)),
                );
        }
        let room = f32::from(window.viewport_size().width) - FIXED_W - self.actions_w.get();
        let hint = self.merge_hint;
        let mut tabs = div()
            .id("tab-strip")
            .flex()
            .items_center()
            .h(px(30.0))
            .px(px(2.0))
            .gap(px(2.0))
            .min_w(px(0.0))
            .max_w(px(room.max(MIN_TAB)))
            .flex_shrink(1.0)
            .rounded(px(7.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(hint, |d| {
                d.bg(tokens.accent_wash).border_color(tokens.accent)
            })
            .track_scroll(&self.tab_scroll.0)
            .overflow_x_scroll();
        if self.tab_scroll.1 != self.active {
            self.tab_scroll.1 = self.active;
            if let Some(i) = self.active {
                self.tab_scroll.0.scroll_to_item(i);
            }
        }
        let ws = cx.entity().downgrade();
        let me = cx.entity_id();
        for (i, document) in self.docs.iter().enumerate() {
            let active = self.active == Some(i) && !self.home_tab;
            let hov = tokens.hover;
            let kind = document.diagram.kind;
            let tag = (crate::kinds::ui(kind).chip)();
            let (ws, title, tokens, accent) =
                (ws.clone(), document.title(), *tokens, tokens.accent);
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("tab-{}", document.id)))
                    .group("tab")
                    .h(px(26.0))
                    .pl(px(10.0))
                    .pr(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .rounded(px(5.0))
                    .max_w(px(220.0))
                    .min_w(px(MIN_TAB))
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .cursor_pointer()
                    .occlude()
                    .when(active, |s| {
                        s.bg(tokens.panel).border_1().border_color(tokens.hairline)
                    })
                    .when(!active, |s| s.hover(move |s| s.bg(hov)))
                    .tooltip({
                        let title = document.title();
                        move |w, cx| {
                            gpui_component::tooltip::Tooltip::new(title.clone()).build(w, cx)
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.activate(Some(i), cx);
                    }))
                    .on_drag(
                        crate::workspace::tabs::TabDrag {
                            from: me,
                            doc: document.id,
                        },
                        move |drag, _, _, cx| {
                            let doc = drag.doc;
                            if let Some(ws) = ws.upgrade() {
                                ws.update(cx, |w, _| w.tab_drag = Some(doc));
                            }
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
                            .text_color(if active {
                                tokens.accent_text
                            } else {
                                tokens.text_muted
                            })
                            .flex_none()
                            .child(tag),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(if active {
                                tokens.text
                            } else {
                                tokens.text_muted
                            })
                            .flex_1()
                            .min_w(px(0.0))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(SharedString::from(document.title())),
                    )
                    .child(
                        ui::plain_button(SharedString::from(format!("close-{}", document.id)))
                            .size(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.0))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close_tab(i, window, cx);
                            }))
                            .child(if document.dirty {
                                div()
                                    .size(px(7.0))
                                    .rounded(px(4.0))
                                    .bg(tokens.text_muted)
                                    .into_any_element()
                            } else {
                                ui::icon(IconName::X, tokens.text_muted, 12.0).into_any_element()
                            }),
                    ),
            );
        }
        if self.home_tab && !self.docs.is_empty() {
            tabs = tabs.child(
                div()
                    .id("tab-home")
                    .h(px(26.0))
                    .pl(px(10.0))
                    .pr(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .rounded(px(5.0))
                    .min_w(px(MIN_TAB))
                    .flex_none()
                    .occlude()
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .child(ui::icon(IconName::House, tokens.accent_text, 13.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(tokens.text)
                            .whitespace_nowrap()
                            .child(tr!("shell.home_tab")),
                    )
                    .child(
                        ui::plain_button("close-home")
                            .size(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.home_tab = false;
                                cx.notify();
                            }))
                            .child(ui::icon(IconName::X, tokens.text_muted, 12.0)),
                    ),
            );
        }
        let tabs = tabs.when(hint, |d| {
            d.child(
                div()
                    .w(px(2.0))
                    .h(px(20.0))
                    .flex_none()
                    .rounded(px(1.0))
                    .bg(tokens.accent),
            )
        });
        let primary = self.primary_label();
        TitleBar::new()
            .bg(tokens.chrome)
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h_full()
                    .flex_1()
                    .w(px(0.0))
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .child(
                        ui::plain_button("brand")
                            .h(px(26.0))
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .rounded(px(5.0))
                            .occlude()
                            .when(self.app_menu.is_none(), |d| {
                                d.tooltip(tr!("shell.menu_tip"))
                            })
                            .when(self.app_menu.is_some(), |d| d.bg(tokens.hover))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_app_menu(window, cx)),
                            )
                            .child(brand_mark(tokens)),
                    )
                    .child(self.render_space_button(tokens, cx))
                    .child(tabs)
                    .child(
                        ui::icon_button(tokens, "new-tab", IconName::Plus, false)
                            .flex_none()
                            .occlude()
                            .when(self.app_menu.is_none(), |b| {
                                b.tooltip(tr!("shell.new_tab_tip"))
                            })
                            // Like a browser's new tab: the start screen, where every kind and template is.
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app_menu = None;
                                this.gallery_open = false;
                                this.home_tab = true;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("titlebar-actions")
                    .occlude()
                    .relative()
                    .flex_none()
                    .flex()
                    .child({
                        let cell = self.actions_w.clone();
                        gpui::canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let w = f32::from(bounds.size.width);
                                if (cell.get() - w).abs() > 0.5 {
                                    cell.set(w);
                                    window.refresh();
                                }
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                    })
                    .items_center()
                    .gap(px(6.0))
                    .pr(px(8.0))
                    .child(
                        ui::plain_button("palette-btn")
                            .h(px(26.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(tokens.hairline)
                            .bg(tokens.panel)
                            .text_size(px(12.0))
                            .text_color(tokens.text_muted)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                            )
                            .child(ui::icon(IconName::Search, tokens.text_muted, 13.0))
                            .child(tr!("shell.commands"))
                            .child(ui::kbd(tokens, "Ctrl K")),
                    )
                    .when(self.docs.is_empty(), |d| {
                        d.child(
                            ui::icon_button(
                                tokens,
                                "theme",
                                if self.theme.tokens.dark {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                },
                                false,
                            )
                            .tooltip(tr!("shell.toggle_theme_tip"))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_theme(window, cx)),
                            ),
                        )
                    })
                    .when_some(primary, |d, label| {
                        d.child(
                            ui::button(tokens, "primary", label, Kind::Primary)
                                .child(ui::kbd(
                                    &Tokens {
                                        text_muted: tokens.on_accent,
                                        ..*tokens
                                    },
                                    "Ctrl ↵",
                                ))
                                .on_click(cx.listener(|this, _, _, cx| this.primary_action(cx))),
                        )
                    }),
            )
    }

    /// The workspace name with a chevron; it opens the menu that switches workspaces.
    fn render_space_button(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self
            .app_menu
            .as_ref()
            .is_some_and(|menu| menu.which == crate::shell::appmenu::Which::Space);
        ui::plain_button("space-button")
            .h(px(26.0))
            .pl(px(8.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .rounded(px(5.0))
            .occlude()
            .when(self.app_menu.is_none(), |d| {
                d.tooltip(tr!("shell.space_tip"))
            })
            .when(open, |d| d.bg(tokens.hover))
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_menu(crate::shell::appmenu::Which::Space, 44.0, window, cx)
            }))
            .child(
                div()
                    .max_w(px(SPACE_NAME_W))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(SharedString::from(self.settings.space_name.clone())),
            )
            .child(ui::icon(IconName::ChevronDown, tokens.text_muted, 13.0))
    }
}
