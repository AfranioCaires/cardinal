//! The command palette and element finder.
//!
//! One overlay serves two modes: the palette lists commands ([`Cmd`]) plus, after two typed characters, the diagram's elements; find mode (`PaletteState::find`) lists elements only.
//! `items.rs` builds the candidate list for the current document and `commands.rs` dispatches the chosen [`Cmd`].
//! Matching is accent- and case-insensitive and requires every typed word to appear in the label.
use crate::panels::side::Side;
use crate::theme::Tokens;
use crate::tools::Tool;
use crate::ui;
use crate::workspace::Workspace;
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, Entity, FontWeight, IntoElement, KeyDownEvent, ParentElement,
    SharedString, Styled, Subscription, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

mod commands;
mod items;
pub use commands::*;

/// State of the open palette.
pub struct PaletteState {
    pub input: Entity<InputState>,
    /// Index of the highlighted row; reset to `0` whenever the query changes.
    pub sel: usize,
    /// `true` in find mode, which lists elements instead of commands.
    pub find: bool,
    _sub: Subscription,
}

impl Workspace {
    /// Opens the palette with `query` already typed.
    pub fn open_palette_with(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        self.open_palette(window, cx);
        if let Some(p) = &self.palette {
            let q = query.to_string();
            p.input.update(cx, |s, cx| s.set_value(q, window, cx));
        }
    }

    /// Opens the command palette, or closes it when it is already open.
    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_palette_mode(false, window, cx);
    }

    /// Opens find mode, or closes it when open; does nothing without a document.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.doc().is_none() {
            return;
        }
        self.open_palette_mode(true, window, cx);
    }

    fn open_palette_mode(&mut self, find: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.palette = None;
            cx.notify();
            return;
        }
        self.inspector.cancel_focus();
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if find {
                tr!("palette.find_placeholder")
            } else {
                tr!("palette.placeholder")
            })
        });
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    if let Some(p) = &mut this.palette {
                        p.sel = 0;
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.run_palette(None, window, cx),
                _ => {}
            },
        );
        input.update(cx, |s, cx| s.focus(window, cx));
        self.palette = Some(PaletteState {
            input,
            sel: 0,
            find,
            _sub: sub,
        });
        cx.notify();
    }

    fn run_palette(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.filtered(cx);
        let i = index.unwrap_or(self.palette.as_ref().map(|p| p.sel).unwrap_or(0));
        self.palette = None;
        self.canvas_focus.focus(window, cx);
        let Some(it) = items.into_iter().nth(i) else {
            cx.notify();
            return;
        };
        self.run_cmd(it.cmd, window, cx);
        cx.notify();
    }

    /// Renders the overlay with at most 14 matches; Up and Down move the highlight and Enter runs it.
    pub fn render_palette(
        &mut self,
        t: &Tokens,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let items = self.filtered(cx);
        let sel = self
            .palette
            .as_ref()
            .map(|p| p.sel.min(items.len().saturating_sub(1)))
            .unwrap_or(0);
        let input = self.palette.as_ref().map(|p| p.input.clone());
        let n = items.len();
        let mut list = div().flex().flex_col().p(px(4.0));
        if items.is_empty() {
            list = list.child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(12.5))
                    .text_color(t.text_muted)
                    .child(if self.palette.as_ref().is_some_and(|p| p.find) {
                        tr!("palette.no_element")
                    } else {
                        tr!("palette.no_match")
                    }),
            );
        }
        for (i, it) in items.into_iter().enumerate().take(14) {
            let active = i == sel;
            let hov = t.hover;
            list =
                list.child(
                    div()
                        .id(SharedString::from(format!("pal-{i}")))
                        .h(px(30.0))
                        .px(px(10.0))
                        .rounded(px(5.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .text_size(px(13.0))
                        .cursor_pointer()
                        .when(active, |d| d.bg(t.accent_wash).text_color(t.text))
                        .when(!active, |d| d.hover(move |s| s.bg(hov)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run_palette(Some(i), window, cx)
                        }))
                        .child(
                            div()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(SharedString::from(it.label)),
                        )
                        .child(ui::kbd(t, &it.hint)),
                );
        }
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(72.0))
            .bg(if t.dark {
                gpui::hsla(0.0, 0.0, 0.0, 0.35)
            } else {
                gpui::hsla(220.0 / 360.0, 0.2, 0.2, 0.12)
            })
            .id("palette-backdrop")
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| {
                this.palette = None;
                this.canvas_focus.focus(window, cx);
                cx.notify();
            }))
            .child(
                div()
                    .id("palette")
                    .w(px(560.0))
                    .max_h(px(480.0))
                    .flex()
                    .flex_col()
                    .bg(t.raised)
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(t.hairline_strong)
                    .shadow(vec![gpui::BoxShadow {
                        color: t.shadow,
                        offset: gpui::point(px(0.0), px(12.0)),
                        blur_radius: px(32.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .capture_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        let key = ev.keystroke.key.as_str();
                        if let Some(p) = &mut this.palette {
                            match key {
                                "down" => {
                                    p.sel = (p.sel + 1).min(n.saturating_sub(1));
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                                "up" => {
                                    p.sel = p.sel.saturating_sub(1);
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                                _ => {}
                            }
                        }
                    }))
                    .child(
                        div()
                            .p(px(8.0))
                            .border_b_1()
                            .border_color(t.hairline)
                            .when_some(input, |d, i| d.child(Input::new(&i).appearance(false))),
                    )
                    .child(list)
                    .child(
                        div()
                            .h(px(28.0))
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .border_t_1()
                            .border_color(t.hairline)
                            .text_size(px(11.0))
                            .text_color(t.text_muted)
                            .font_weight(FontWeight::NORMAL)
                            .child(tr!("palette.nav"))
                            .child(tr!("palette.run"))
                            .child(tr!("palette.close")),
                    ),
            )
    }
}
