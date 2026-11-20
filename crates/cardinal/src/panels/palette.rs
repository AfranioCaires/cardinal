//! The command palette.
//!
//! The overlay lists commands ([`Cmd`]) plus, after two typed characters, the diagram's elements. Searching inside the diagram is the find bar's job, see `crate::canvas`.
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

mod items;
use crate::commands::Cmd;

/// State of the open palette.
pub struct PaletteState {
    pub input: Entity<InputState>,
    /// Index of the highlighted row; reset to `0` whenever the query changes.
    pub sel: usize,
    _sub: Subscription,
}

impl Workspace {
    /// Opens the palette with `query` already typed.
    pub fn open_palette_with(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        self.open_palette(window, cx);
        if let Some(palette_state) = &self.palette {
            let text = query.to_string();
            palette_state
                .input
                .update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    /// Opens the command palette, or closes it when it is already open.
    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.palette = None;
            cx.notify();
            return;
        }
        self.inspector.cancel_focus();
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("palette.placeholder")));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    if let Some(palette_state) = &mut this.palette {
                        palette_state.sel = 0;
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
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let height = f32::from(window.viewport_size().height);
        let top = (height * 0.12).clamp(8.0, 72.0);
        let items = self.filtered(cx);
        let sel = self
            .palette
            .as_ref()
            .map(|p| p.sel.min(items.len().saturating_sub(1)))
            .unwrap_or(0);
        let input = self.palette.as_ref().map(|p| p.input.clone());
        let count = items.len();
        let mut list = div().flex().flex_col().p(px(4.0));
        if items.is_empty() {
            list = list.child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(12.5))
                    .text_color(tokens.text_muted)
                    .child(tr!("palette.no_match")),
            );
        }
        for (i, it) in items.into_iter().enumerate().take(14) {
            let active = i == sel;
            let hov = tokens.hover;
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
                        .when(active, |d| d.bg(tokens.accent_wash).text_color(tokens.text))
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
                        .child(ui::kbd(tokens, &it.hint)),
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
            .pt(px(top))
            .bg(if tokens.dark {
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
                    .max_w_full()
                    .max_h(px((height - top - 8.0).clamp(120.0, 480.0)))
                    .flex()
                    .flex_col()
                    .bg(tokens.raised)
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(tokens.hairline_strong)
                    .shadow(vec![gpui::BoxShadow {
                        color: tokens.shadow,
                        offset: gpui::point(px(0.0), px(12.0)),
                        blur_radius: px(32.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .capture_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        let key = ev.keystroke.key.as_str();
                        if let Some(palette_state) = &mut this.palette {
                            match key {
                                "down" => {
                                    palette_state.sel =
                                        (palette_state.sel + 1).min(count.saturating_sub(1));
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                                "up" => {
                                    palette_state.sel = palette_state.sel.saturating_sub(1);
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
                            .border_color(tokens.hairline)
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
                            .border_color(tokens.hairline)
                            .text_size(px(11.0))
                            .text_color(tokens.text_muted)
                            .font_weight(FontWeight::NORMAL)
                            .child(tr!("palette.nav"))
                            .child(tr!("palette.run"))
                            .child(tr!("palette.close")),
                    ),
            )
    }
}
