//! Drawing of the menu popup and its submenus.
use super::*;

use gpui::{
    deferred, div, prelude::*, px, Context, IntoElement, MouseButton, SharedString, Styled,
};

use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// Renders the open menu with a click-away backdrop, or an empty element when none is open.
    pub(crate) fn render_app_menu(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(m) = self.app_menu else {
            return div().into_any_element();
        };
        let entries = self.menu_entries(m.which);
        let hov = t.hover;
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
                .text_color(t.text)
                .cursor_pointer()
                .when(on, |d| d.bg(hov))
                .hover(move |s| s.bg(hov))
        };
        let keys = |k: &'static str| {
            div()
                .flex_none()
                .text_size(px(11.0))
                .font_family(crate::theme::MONO_FONT)
                .text_color(t.text_faint)
                .child(k)
        };
        let quick = (m.which == Which::Canvas)
            .then(|| self.quick_style())
            .flatten()
            .map(|style| {
                (
                    self.render_quick(t, &m, &style, cx),
                    super::quick::height(m.quick.is_some()),
                )
            });
        let mut list = div().flex().flex_col();
        let mut sub_top = 0.0;
        let mut y = 4.0 + quick.as_ref().map_or(0.0, |q| q.1);
        for (i, e) in entries.iter().enumerate() {
            let on = m.sel == i && m.sub.is_none_or(|(s, _)| s == i);
            match e {
                Entry::Rule => {
                    list = list.child(div().h(px(1.0)).my(px(4.0)).flex_none().bg(t.hairline));
                    y += 9.0;
                }
                Entry::Item {
                    label,
                    keys: k,
                    cmd,
                } => {
                    let cmd = cmd.clone();
                    list = list.child(
                        row(SharedString::from(format!("menu-{i}")), on)
                            .child(div().flex_1().child(SharedString::from(label.clone())))
                            .child(keys(k))
                            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                if let Some(m) = this.app_menu.as_mut() {
                                    if m.sel != i || m.sub.is_some() {
                                        m.sel = i;
                                        m.sub = None;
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
                    if m.sub.is_some_and(|(s, _)| s == i) {
                        sub_top = y;
                    }
                    list = list.child(
                        row(SharedString::from(format!("menu-{i}")), on)
                            .child(div().flex_1().child(*label))
                            .child(crate::ui::icon(
                                gpui_kit_assets::IconName::ChevronRight,
                                t.text_muted,
                                13.0,
                            ))
                            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                if let Some(m) = this.app_menu.as_mut() {
                                    if m.sub.is_none_or(|(s, _)| s != i) {
                                        m.sel = i;
                                        m.sub = Some((i, usize::MAX));
                                        cx.notify();
                                    }
                                }
                            }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(m) = this.app_menu.as_mut() {
                                    m.sel = i;
                                    m.sub = Some((i, 0));
                                    cx.notify();
                                }
                            })),
                    );
                    y += ROW;
                }
            }
        }
        let room = m.view.1 - m.top - 8.0;
        // Only a menu taller than the window scrolls: scrolling clips the colour bar's popovers.
        let overflows = m.view.1 > 0.0 && entries.len() as f32 * ROW + 16.0 > room;
        let panel = |d: gpui::Div| {
            d.p(px(4.0))
                .w(px(W))
                .flex()
                .flex_col()
                .rounded(px(8.0))
                .bg(t.raised)
                .border_1()
                .border_color(t.hairline_strong)
                .shadow_md()
                .occlude()
        };
        let submenu = m.sub.and_then(|(s, k)| match &entries[s] {
            Entry::Sub { items, .. } => {
                let rows = items.iter().enumerate().map(|(j, (label, k2, cmd))| {
                    let cmd = cmd.clone();
                    row(SharedString::from(format!("menu-{s}-{j}")), j == k)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .truncate()
                                .child(SharedString::from(label.clone())),
                        )
                        .child(keys(k2))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run_menu(cmd.clone(), window, cx)
                        }))
                });
                let (vw, vh) = m.view;
                let tall = items.len() as f32 * ROW + 8.0;
                let left = if vw > 0.0 && m.left + 2.0 * W > vw {
                    -W + 4.0
                } else {
                    W - 4.0
                };
                let top = if vh > 0.0 {
                    (sub_top - 4.0).min(vh - m.top - tall - 8.0).max(8.0 - m.top)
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
                        .top(px(m.top))
                        .left(px(m.left))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_key_down(cx.listener(Self::menu_key))
                        .child(
                            panel(div())
                                .id("app-menu-list")
                                .when(overflows, |d| {
                                    d.max_h(px(room)).overflow_y_scroll()
                                })
                                .children(quick.map(|q| q.0))
                                .child(list),
                        )
                        .children(submenu),
                ),
        )
        .with_priority(2)
        .into_any_element()
    }
}
