//! Rendering of comment pins and their cards, in screen space above the canvas.
//!
//! [`Workspace::render_pins`] returns the pins first and the cards after them so a card is never covered by a
//! neighboring pin. A card is anchored next to its pin and kept inside the canvas by `card_origin`.

use super::*;
use crate::theme::tokens::{inset, optical, space};
use cardinal_core::project::Comment;
use cardinal_core::Point;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;
use gpui::{
    div, px, AnyElement, ClickEvent, Context, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, SharedString, StyleRefinement, Styled,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::hover_card::HoverCard;
use gpui_kit_assets::IconName;
use std::time::Duration;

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
    pub(crate) fn render_pins(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let bounds = self.canvas_bounds.get();
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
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
        for thread in threads {
            let at = dragged
                .filter(|(id, _)| *id == thread.id)
                .map(|(_, p)| p)
                .or_else(|| tip(doc, thread));
            let Some((x, y)) = at.map(screen) else {
                continue;
            };
            if x < -PIN || y < 0.0 || x > w + PIN || y > h + PIN {
                continue;
            }
            let replies: Vec<&Comment> = comments
                .iter()
                .filter(|r| r.reply_to == Some(thread.id))
                .collect();
            let open = self.pins.open == Some(thread.id);
            pins.push(self.pin(tokens, thread, x, y, open, replies.len(), cx));
            if open {
                cards.push(self.thread_card(tokens, doc, thread, &replies, (x, y, w, h), cx));
            }
        }
        if let Some(draft) = self.pins.draft {
            let (x, y) = screen(draft.tip);
            pins.push(draft_pin(tokens, &self.settings.author, x, y));
            cards.push(self.draft_card(tokens, doc, draft, (x, y, w, h), cx));
        }
        pins.extend(cards);
        pins
    }

    /// One pin: initials of the author, or a check once resolved. Pressing it starts a drag, which a release without movement turns into a click.
    pub(super) fn pin(
        &self,
        tokens: &Tokens,
        comment: &Comment,
        x: f32,
        y: f32,
        open: bool,
        replies: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = comment.id;
        let (bg, fg) = if comment.resolved {
            (tokens.raised, tokens.text_muted)
        } else {
            (tokens.accent, tokens.on_accent)
        };
        let ring = if open {
            tokens.accent_text
        } else {
            tokens.panel
        };
        let face = if comment.resolved {
            ui::icon_sized(IconName::Check, fg, ui::Region::Indicator).into_any_element()
        } else {
            div()
                .child(SharedString::from(initials(&comment.author)))
                .into_any_element()
        };
        let name = if comment.resolved {
            tr!("canvas.pin_resolved", name = author_name(comment))
        } else {
            tr!("canvas.pin_open", name = author_name(comment))
        };
        let button = Button::new(SharedString::from(format!("pin-{id}")))
            .ghost()
            .size(px(PIN))
            .p_0()
            .rounded(px(PIN / 2.0))
            .occlude()
            .accessibility_label(SharedString::from(name))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.grab_pin(id, ev.position, cx);
                }),
            )
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                if ev.is_keyboard() {
                    this.drop_pin(id, Point::new(0.0, 0.0), false, window, cx);
                }
            }))
            .child(pin_face(tokens, bg, ring).text_color(fg).child(face));
        let (tokens, comment) = (*tokens, comment.clone());
        HoverCard::new(SharedString::from(format!("pin-hover-{id}")))
            .open_delay(Duration::from_millis(250))
            .appearance(false)
            .trigger_style(
                StyleRefinement::default()
                    .absolute()
                    .left(px(x))
                    .top(px(y - PIN)),
            )
            .trigger(button)
            .content(move |_, window, cx| {
                let mut frame = crate::ui::motion::popover_arrival(
                    SharedString::from(format!("pin-preview-{id}")),
                    window,
                    cx,
                );
                // The hover card clips its content to its own box, so a lift would wipe the card in from an edge.
                frame.offset = 0.0;
                crate::ui::motion::popover(
                    preview_content(&tokens, &comment, replies),
                    frame,
                    ui::shadow(&tokens, ui::Elevation::Floating),
                )
            })
            .into_any_element()
    }

    /// The expanded card of a thread: the comment, its replies and the reply composer.
    pub(super) fn thread_card(
        &self,
        tokens: &Tokens,
        doc: &Document,
        comment: &Comment,
        replies: &[&Comment],
        (x, y, w, h): (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = comment.id;
        let resolved = comment.resolved;
        let place = comment
            .element
            .and_then(|e| element_label(doc, e))
            .map_or(tr!("canvas.comment").to_string(), |n| {
                tr!("canvas.on_element", name = n)
            });
        let tall = 34.0 + (60.0 * (1 + replies.len()) as f32).min(260.0) + 107.0;
        let (left, top) = card_origin(x, y, w, h, tall);
        let tool = |name: &str, icon: IconName, active: bool, tip: &'static str| {
            ui::icon_button(
                tokens,
                SharedString::from(format!("pin-{name}-{id}")),
                icon,
                active,
            )
            .size(px(24.0))
            .tooltip(tip)
        };
        let header = div()
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .pl(px(inset::PANEL))
            .pr(px(inset::PANEL - optical::GLYPH_INSET))
            .pt(px(inset::PANEL - optical::GLYPH_INSET))
            .pb(px(space::LABEL))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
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
            .px(px(inset::PANEL))
            .pb(px(inset::PANEL))
            .flex()
            .flex_col()
            .gap(px(space::ROWS))
            .child(entry(tokens, comment))
            .children(replies.iter().map(|r| entry(tokens, r)));
        card_frame(tokens, left, top, cx)
            .child(header)
            .child(list)
            .child(self.composer(tokens, tr!("canvas.reply"), false, cx))
            .into_any_element()
    }

    /// The card for a draft comment, with the composer for its first message.
    pub(super) fn draft_card(
        &self,
        tokens: &Tokens,
        doc: &Document,
        draft: Draft,
        (x, y, w, h): (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let place = draft
            .element
            .and_then(|e| element_label(doc, e))
            .map_or(tr!("canvas.new_comment").to_string(), |n| {
                tr!("canvas.comment_on", name = n)
            });
        let tall = [150.0, 184.0][self.settings.author.is_empty() as usize];
        let (left, top) = card_origin(x, y, w, h, tall);
        card_frame(tokens, left, top, cx)
            .child(
                div()
                    .px(px(inset::PANEL))
                    .pt(px(inset::PANEL))
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
                    .truncate()
                    .child(SharedString::from(place)),
            )
            .child(self.composer(
                tokens,
                tr!("canvas.post_comment"),
                self.settings.author.is_empty(),
                cx,
            ))
            .into_any_element()
    }

    /// Text box and send button. `send` is the button label and `ask_name` adds an author-name field above the text box.
    pub(super) fn composer(
        &self,
        tokens: &Tokens,
        send: &'static str,
        ask_name: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        crate::workspace::actions::shield_canvas_keys(div())
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .p(px(inset::PANEL))
            .border_t_1()
            .border_color(tokens.hairline)
            .when(ask_name, |d| {
                d.child(
                    ui::input(&self.panes.author_input).aria_label(tr!("side.author_placeholder")),
                )
            })
            .child(ui::textarea(&self.panes.pin_input, ui::Lines::Auto).aria_label(send))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::RELATED))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .line_height(ui::line_height(ui::TextRole::Chip))
                            .text_color(tokens.text_faint)
                            .child(tr!("canvas.composer_hint")),
                    )
                    .child(
                        ui::button(tokens, "pin-send", send, Kind::Primary)
                            .flex_none()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.pin_submit(window, cx)),
                            ),
                    ),
            )
    }
}

/// The rounded pin marker with a square bottom-left corner, filled with `bg` and outlined with `ring`.
fn pin_face(tokens: &Tokens, bg: gpui::Rgba, ring: gpui::Rgba) -> gpui::Div {
    let radius = px(PIN / 2.0);
    div()
        .size(px(PIN))
        .flex()
        .items_center()
        .justify_center()
        .rounded_tl(radius)
        .rounded_tr(radius)
        .rounded_br(radius)
        .rounded_bl(ui::radius(ui::Component::Chip))
        .bg(bg)
        .border_2()
        .border_color(ring)
        .text_size(ui::text_size(ui::TextRole::Chip))
        .font_weight(FontWeight::SEMIBOLD)
        .shadow(ui::shadow(tokens, ui::Elevation::Raised))
}

/// The pin for a draft, showing the saved author's initials.
pub(super) fn draft_pin(tokens: &Tokens, author: &str, x: f32, y: f32) -> AnyElement {
    pin_face(tokens, tokens.accent, tokens.accent_text)
        .absolute()
        .left(px(x))
        .top(px(y - PIN))
        .text_color(tokens.on_accent)
        .child(SharedString::from(initials(author)))
        .into_any_element()
}

/// The positioned, shadowed container shared by every card, whose top-left is `(left, top)` in canvas pixels.
pub(super) fn card_frame(
    tokens: &Tokens,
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
        .rounded(ui::radius(ui::Component::Control))
        .bg(tokens.raised)
        .border_1()
        .border_color(tokens.hairline)
        .shadow(ui::shadow(tokens, ui::Elevation::Floating))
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
pub(super) fn entry(tokens: &Tokens, comment: &Comment) -> impl IntoElement {
    let name = author_name(comment);
    div()
        .flex()
        .gap(px(space::RELATED))
        .child(avatar(tokens, &comment.author, 22.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(space::TIGHT))
                .child(
                    div()
                        .flex()
                        .gap(px(space::RELATED))
                        .text_size(ui::text_size(ui::TextRole::Label))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(tokens.text)
                                .child(SharedString::from(name)),
                        )
                        .child(
                            div()
                                .text_color(tokens.text_faint)
                                .child(SharedString::from(when(&comment.created))),
                        ),
                )
                .child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text)
                        .child(SharedString::from(comment.text.clone())),
                ),
        )
}

/// Tallest the hover preview gets; a long first comment is cut.
const PREVIEW_H: f32 = 140.0;

/// The compact card shown while hovering a pin: the first comment and the number of replies.
fn preview_content(tokens: &Tokens, comment: &Comment, replies: usize) -> gpui::Div {
    let more = match replies {
        0 => String::new(),
        n => tr_n!("canvas.replies", n),
    };
    div()
        .w(px(CARD_W - 40.0))
        .max_h(px(PREVIEW_H))
        .overflow_hidden()
        .p(px(inset::CONTROL))
        .flex()
        .flex_col()
        .gap(px(space::LABEL))
        .rounded(ui::radius(ui::Component::Control))
        .bg(tokens.raised)
        .border_1()
        .border_color(tokens.hairline)
        .child(entry(tokens, comment))
        .when(!more.is_empty(), |d| {
            d.child(
                div()
                    .pl(px(inset::PAGE))
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(more)),
            )
        })
}
