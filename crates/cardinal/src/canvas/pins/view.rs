//! Rendering of comment pins and their cards, in screen space above the canvas.
//!
//! [`Workspace::render_pins`] returns the pins first and the cards after them so a card is never covered by a
//! neighboring pin. A card is anchored next to its pin and kept inside the canvas by `card_origin`.

use super::*;
use cardinal_core::project::Comment;
use cardinal_core::Point;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;
use gpui::{
    div, px, AnyElement, Context, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, SharedString, Styled,
};
use gpui_component::input::{Input, Textarea};
use gpui_component::Sizable;
use gpui_kit_assets::IconName;

use crate::doc::Document;
use crate::panels::comments::when;
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::{Drag, Workspace};

impl Workspace {
    /// Builds every visible pin and card for the active model.
    ///
    /// Replies are not shown as pins; they appear in their thread's card. Resolved threads are hidden unless the
    /// panel shows resolved ones or the thread is open, and all pins are hidden by `Settings::hide_pins` except the open one. Pins
    /// outside the canvas are skipped.
    pub(crate) fn render_pins(&self, t: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let b = self.canvas_bounds.get();
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let screen = |p: Point| (doc.ox + p.x * doc.zoom, doc.oy + p.y * doc.zoom);
        let comments = &doc.project_ref().comments;
        let dragged = match self.drag {
            Drag::Pin { id, cur, .. } => Some((id, cur)),
            _ => None,
        };
        let shown = !self.settings.hide_pins;
        let threads = comments.iter().filter(|c| {
            c.model == doc.active_model
                && c.reply_to.is_none()
                && (shown || self.pins.open == Some(c.id))
                && (!c.resolved || self.panes.show_resolved || self.pins.open == Some(c.id))
        });

        let mut pins = Vec::new();
        let mut cards = Vec::new();
        for c in threads {
            let at = dragged
                .filter(|(id, _)| *id == c.id)
                .map(|(_, p)| p)
                .or_else(|| tip(doc, c));
            let Some((x, y)) = at.map(screen) else {
                continue;
            };
            if x < -PIN || y < 0.0 || x > w + PIN || y > h + PIN {
                continue;
            }
            let replies: Vec<&Comment> = comments
                .iter()
                .filter(|r| r.reply_to == Some(c.id))
                .collect();
            let open = self.pins.open == Some(c.id);
            pins.push(self.pin(t, c, x, y, open, cx));
            let hovered = self.pins.hover == Some(c.id) && dragged.is_none();
            let card = open
                .then(|| self.thread_card(t, doc, c, &replies, (x, y, w, h), cx))
                .or_else(|| hovered.then(|| preview_card(t, c, replies.len(), (x, y, w, h))));
            cards.extend(card);
        }
        if let Some(d) = self.pins.draft {
            let (x, y) = screen(d.tip);
            pins.push(draft_pin(t, &self.settings.author, x, y));
            cards.push(self.draft_card(t, doc, d, (x, y, w, h), cx));
        }
        pins.extend(cards);
        pins
    }

    /// One pin: initials of the author, or a check once resolved. Pressing it starts a drag, which a release without movement turns into a click.
    pub(super) fn pin(
        &self,
        t: &Tokens,
        c: &Comment,
        x: f32,
        y: f32,
        open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = c.id;
        let (bg, fg) = if c.resolved {
            (t.raised, t.text_muted)
        } else {
            (t.accent, t.on_accent)
        };
        let ring = if open { t.accent_text } else { t.panel };
        let face = if c.resolved {
            ui::icon(IconName::Check, fg, 12.0).into_any_element()
        } else {
            div()
                .child(SharedString::from(initials(&c.author)))
                .into_any_element()
        };
        pin_shape(t, x, y, bg, ring)
            .id(SharedString::from(format!("pin-{id}")))
            .text_color(fg)
            .cursor_pointer()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.grab_pin(id, ev.position, cx);
                }),
            )
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let now = hovered
                    .then_some(id)
                    .or(this.pins.hover.filter(|h| *h != id));
                if now != this.pins.hover {
                    this.pins.hover = now;
                    cx.notify();
                }
            }))
            .child(face)
            .into_any_element()
    }

    /// The expanded card of a thread: the comment, its replies and the reply composer.
    pub(super) fn thread_card(
        &self,
        t: &Tokens,
        doc: &Document,
        c: &Comment,
        replies: &[&Comment],
        (x, y, w, h): (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = c.id;
        let resolved = c.resolved;
        let place = c
            .element
            .and_then(|e| element_label(doc, e))
            .map_or(tr!("canvas.comment").to_string(), |n| {
                tr!("canvas.on_element", name = n)
            });
        let tall = 34.0 + (60.0 * (1 + replies.len()) as f32).min(260.0) + 107.0;
        let (left, top) = card_origin(x, y, w, h, tall);
        let tool = |name: &str, icon: IconName, active: bool, tip: &'static str| {
            ui::icon_button(
                t,
                SharedString::from(format!("pin-{name}-{id}")),
                icon,
                active,
            )
            .size(px(24.0))
            .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
        };
        let header = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .pl(px(12.0))
            .pr(px(6.0))
            .pt(px(6.0))
            .pb(px(4.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(11.5))
                    .text_color(t.text_muted)
                    .child(SharedString::from(place)),
            )
            .child(
                tool(
                    "resolve",
                    IconName::Check,
                    resolved,
                    if resolved {
                        tr!("canvas.reopen")
                    } else {
                        tr!("canvas.resolve")
                    },
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_comment(id, cx, |c| c.resolved = !c.resolved)
                })),
            )
            .child(
                tool(
                    "delete",
                    IconName::Trash,
                    false,
                    tr!("canvas.delete_thread"),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.pins.open = None;
                    this.delete_comment(id, window, cx)
                })),
            )
            .child(
                tool("close", IconName::Close, false, tr!("canvas.close_tip")).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.close_pins(cx);
                        this.canvas_focus.focus(window, cx);
                    }),
                ),
            );
        let list = div()
            .id(SharedString::from(format!("pin-list-{id}")))
            .max_h(px(260.0))
            .overflow_y_scrollbar()
            .px(px(12.0))
            .pb(px(10.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(entry(t, c))
            .children(replies.iter().map(|r| entry(t, r)));
        card_frame(t, left, top, cx)
            .child(header)
            .child(list)
            .child(self.composer(t, tr!("canvas.reply"), false, cx))
            .into_any_element()
    }

    /// The card for a draft comment, with the composer for its first message.
    pub(super) fn draft_card(
        &self,
        t: &Tokens,
        doc: &Document,
        d: Draft,
        (x, y, w, h): (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let place = d
            .element
            .and_then(|e| element_label(doc, e))
            .map_or(tr!("canvas.new_comment").to_string(), |n| {
                tr!("canvas.comment_on", name = n)
            });
        let tall = [150.0, 184.0][self.settings.author.is_empty() as usize];
        let (left, top) = card_origin(x, y, w, h, tall);
        card_frame(t, left, top, cx)
            .child(
                div()
                    .px(px(12.0))
                    .pt(px(10.0))
                    .text_size(px(11.5))
                    .text_color(t.text_muted)
                    .truncate()
                    .child(SharedString::from(place)),
            )
            .child(self.composer(
                t,
                tr!("canvas.post_comment"),
                self.settings.author.is_empty(),
                cx,
            ))
            .into_any_element()
    }

    /// Text box and send button. `send` is the button label and `ask_name` adds an author-name field above the text box.
    pub(super) fn composer(
        &self,
        t: &Tokens,
        send: &'static str,
        ask_name: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        crate::workspace::actions::shield_canvas_keys(div())
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p(px(10.0))
            .border_t_1()
            .border_color(t.hairline)
            .when(ask_name, |d| {
                d.child(Input::new(&self.panes.author_input).small())
            })
            .child(Textarea::new(&self.panes.pin_input).small())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .text_color(t.text_faint)
                            .child(tr!("canvas.composer_hint")),
                    )
                    .child(
                        ui::button(t, "pin-send", send, Kind::Primary)
                            .flex_none()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.pin_submit(window, cx)),
                            ),
                    ),
            )
    }
}

/// The rounded pin marker with a square bottom-left corner, placed so that corner (the tip) sits at the screen point `(x, y)`, filled with `bg` and outlined with `ring`.
pub(super) fn pin_shape(t: &Tokens, x: f32, y: f32, bg: gpui::Rgba, ring: gpui::Rgba) -> gpui::Div {
    let r = px(PIN / 2.0);
    div()
        .absolute()
        .left(px(x))
        .top(px(y - PIN))
        .size(px(PIN))
        .flex()
        .items_center()
        .justify_center()
        .rounded_tl(r)
        .rounded_tr(r)
        .rounded_br(r)
        .rounded_bl(px(2.0))
        .bg(bg)
        .border_2()
        .border_color(ring)
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .shadow(vec![gpui::BoxShadow {
            color: t.shadow,
            offset: gpui::point(px(0.0), px(2.0)),
            blur_radius: px(6.0),
            spread_radius: px(0.0),
            inset: false,
        }])
}

/// The pin for a draft, showing the saved author's initials.
pub(super) fn draft_pin(t: &Tokens, author: &str, x: f32, y: f32) -> AnyElement {
    pin_shape(t, x, y, t.accent, t.accent_text)
        .text_color(t.on_accent)
        .child(SharedString::from(initials(author)))
        .into_any_element()
}

/// The positioned, shadowed container shared by every card, whose top-left is `(left, top)` in canvas pixels.
pub(super) fn card_frame(
    t: &Tokens,
    left: f32,
    top: f32,
    cx: &mut Context<Workspace>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id("pin-card")
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(CARD_W))
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .bg(t.raised)
        .border_1()
        .border_color(t.hairline)
        .shadow(card_shadow(t))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
            if ev.keystroke.key == "escape" {
                cx.stop_propagation();
                this.close_pins(cx);
                this.canvas_focus.focus(window, cx);
            }
        }))
}

/// One comment in a thread: avatar, author, time and text.
pub(super) fn entry(t: &Tokens, c: &Comment) -> impl IntoElement {
    let name = author_name(c);
    div()
        .flex()
        .gap(px(8.0))
        .child(avatar(t, &c.author, 22.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .text_size(px(11.5))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text)
                                .child(SharedString::from(name)),
                        )
                        .child(
                            div()
                                .text_color(t.text_faint)
                                .child(SharedString::from(when(&c.created))),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text)
                        .child(SharedString::from(c.text.clone())),
                ),
        )
}

/// Tallest the hover preview gets; a long first comment is cut.
const PREVIEW_H: f32 = 140.0;

/// The compact card shown while hovering a pin: the first comment and the number of replies.
pub(super) fn preview_card(
    t: &Tokens,
    c: &Comment,
    replies: usize,
    (x, y, w, h): (f32, f32, f32, f32),
) -> AnyElement {
    let (left, top) = card_origin(x, y, w, h, PREVIEW_H);
    let more = match replies {
        0 => String::new(),
        n => tr_n!("canvas.replies", n),
    };
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(CARD_W - 40.0))
        .max_h(px(PREVIEW_H))
        .overflow_hidden()
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .rounded(px(8.0))
        .bg(t.raised)
        .border_1()
        .border_color(t.hairline)
        .shadow(card_shadow(t))
        .child(entry(t, c))
        .when(!more.is_empty(), |d| {
            d.child(
                div()
                    .pl(px(30.0))
                    .text_size(px(11.5))
                    .text_color(t.accent_text)
                    .child(SharedString::from(more)),
            )
        })
        .into_any_element()
}
