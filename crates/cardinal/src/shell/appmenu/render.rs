//! Drawing of the menu popup and its submenus.
use super::*;

use gpui::{
    deferred, div, prelude::*, px, Context, IntoElement, MouseButton, SharedString, Styled,
};

use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// Renders the open menu with a click-away backdrop, or an empty element when none is open.
    pub(crate) fn render_app_menu(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(menu) = self.app_menu else {
            return div().into_any_element();
        };
        let entries = self.menu_entries(menu.which);
        let hov = tokens.hover;
        let row = |id: SharedString, on: bool| {
            div()
                .id(id)
                .h(px(ROW))
                .px(px(10.0))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .rounded(px(4.0))
                .text_size(px(12.5))
                .text_color(tokens.text)
                .cursor_pointer()
                .when(on, |d| d.bg(hov))
                .hover(move |s| s.bg(hov))
        };
        let keys = |cmd: &Cmd| {
            div()
                .flex_none()
                .text_size(px(11.0))
                .font_family(crate::theme::MONO_FONT)
                .text_color(tokens.text_faint)
                .child(match cmd {
                    Cmd::Language(code) if *code == cardinal_i18n::language() => "✓".to_string(),
                    cmd => crate::workspace::actions::hint(cmd),
                })
        };
        let mut list = div().flex().flex_col();
        let mut sub_top = 0.0;
        let mut y = 4.0;
        for (i, entry) in entries.iter().enumerate() {
            let on = menu.sel == i && menu.sub.is_none_or(|(s, _)| s == i);
            match entry {
                Entry::Rule => {
                    list = list.child(div().h(px(1.0)).my(px(4.0)).flex_none().bg(tokens.hairline));
                    y += 9.0;
                }
                Entry::Item { label, cmd } => {
                    let keys = keys(cmd);
                    let cmd = cmd.clone();
                    list = list.child(
                        row(SharedString::from(format!("menu-{i}")), on)
                            .child(div().flex_1().child(SharedString::from(label.clone())))
                            .child(keys)
                            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                if let Some(menu) = this.app_menu.as_mut() {
                                    if menu.sel != i || menu.sub.is_some() {
                                        menu.sel = i;
                                        menu.sub = None;
                                        cx.notify();
                                    }
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_menu(cmd.clone(), window, cx)
                            })),
                    );
                    y += ROW;
                }
                Entry::Sub { label, .. } => {
                    if menu.sub.is_some_and(|(s, _)| s == i) {
                        sub_top = y;
                    }
                    list = list.child(
                        row(SharedString::from(format!("menu-{i}")), on)
                            .child(div().flex_1().child(*label))
                            .child(crate::ui::icon(
                                gpui_kit_assets::IconName::ChevronRight,
                                tokens.text_muted,
                                13.0,
                            ))
                            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                if let Some(menu) = this.app_menu.as_mut() {
                                    if menu.sub.is_none_or(|(s, _)| s != i) {
                                        menu.sel = i;
                                        menu.sub = Some((i, usize::MAX));
                                        cx.notify();
                                    }
                                }
                            }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(app_menu) = this.app_menu.as_mut() {
                                    app_menu.sel = i;
                                    app_menu.sub = Some((i, 0));
                                    cx.notify();
                                }
                            })),
                    );
                    y += ROW;
                }
            }
        }
        let room = menu.view.1 - menu.top - 8.0;
        // Only a menu taller than the window scrolls: scrolling clips the colour bar's popovers.
        let overflows = menu.view.1 > 0.0 && entries.len() as f32 * ROW + 16.0 > room;
        let panel = |d: gpui::Div| {
            d.p(px(4.0))
                .w(px(W))
                .flex()
                .flex_col()
                .rounded(px(8.0))
                .bg(tokens.raised)
                .border_1()
                .border_color(tokens.hairline_strong)
                .shadow_md()
                .occlude()
        };
        let submenu = menu.sub.and_then(|(s, k)| match &entries[s] {
            Entry::Sub { items, .. } => {
                let rows = items.iter().enumerate().map(|(j, (label, cmd))| {
                    let keys = keys(cmd);
                    let cmd = cmd.clone();
                    row(SharedString::from(format!("menu-{s}-{j}")), j == k)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .truncate()
                                .child(SharedString::from(label.clone())),
                        )
                        .child(keys)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run_menu(cmd.clone(), window, cx)
                        }))
                });
                let (vw, vh) = menu.view;
                let tall = items.len() as f32 * ROW + 8.0;
                let left = if vw > 0.0 && menu.left + 2.0 * W > vw {
                    -W + 4.0
                } else {
                    W - 4.0
                };
                let top = if vh > 0.0 {
                    (sub_top - 4.0)
                        .min(vh - menu.top - tall - 8.0)
                        .max(8.0 - menu.top)
                } else {
                    sub_top - 4.0
                };
                Some(
                    panel(div())
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .children(rows),
                )
            }
            _ => None,
        });
        deferred(
            div()
                .id("app-menu-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_app_menu(window, cx)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                        this.close_app_menu(window, cx);
                        if this.canvas_bounds.get().contains(&ev.position) {
                            this.mouse_down(ev, window, cx);
                        }
                    }),
                )
                .child(
                    div()
                        .id("app-menu")
                        .track_focus(&self.app_menu_focus)
                        .absolute()
                        .top(px(menu.top))
                        .left(px(menu.left))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_key_down(cx.listener(Self::menu_key))
                        .child(
                            panel(div())
                                .id("app-menu-list")
                                .when(overflows, |d| d.max_h(px(room)).overflow_y_scroll())
                                .child(list),
                        )
                        .children(submenu),
                ),
        )
        .with_priority(2)
        .into_any_element()
    }
}
