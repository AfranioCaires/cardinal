//! The sheet a long press on a shape opens: every action on it, in words.

use cardinal_core::edit;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, SharedString};
use gpui_kit_assets::IconName;

use super::board::{Board, Edited};
use super::home::touch_icon;
use super::sheet::{self, Drawer};
use crate::theme::tokens::{space, Control, Elevation, TextRole};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The open sheet of a held shape's actions.
pub(super) struct Held {
    pub(super) sheet: Drawer,
    /// The shape as it was when the finger rested on it, so the sheet keeps its title while it lowers after the
    /// shape was deleted.
    element: cardinal_core::Element,
    /// How many shapes the actions apply to.
    count: usize,
}

impl Board {
    /// Selects the shape a finger rests on and opens the sheet of its actions.
    pub(super) fn open_hold(&mut self, id: cardinal_core::ElementId, cx: &mut Context<Self>) {
        if !self.doc.selection.contains(&id) {
            self.doc.select(vec![id]);
        }
        let Some(element) = self.doc.diagram.get(id).cloned() else {
            return;
        };
        self.shapes_open = false;
        self.props = None;
        self.held = Some(Held {
            sheet: Drawer::opening(ui::motion::now(cx), cx.reduce_motion()),
            element,
            count: self.doc.selection.len(),
        });
        cx.notify();
    }

    /// Lowers the sheet, and drops it once it is down.
    fn close_hold(&mut self, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(held) = self.held.as_mut().filter(|held| !held.sheet.closing()) else {
            return;
        };
        let number = held.sheet.close(now, reduced);
        let duration = held.sheet.duration();
        Self::after_hold_closes(duration, number, cx);
    }

    fn after_hold_closes(duration: std::time::Duration, number: u64, cx: &mut Context<Self>) {
        sheet::after_close(
            duration,
            move |this: &Self| {
                this.held
                    .as_ref()
                    .is_some_and(|held| held.sheet.gone(number))
            },
            |this, cx| {
                this.held = None;
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    fn pull_hold(&mut self, phase: gpui::TouchPhase, y: f32, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(held) = &mut self.held else {
            return;
        };
        let closed = held.sheet.follow(phase, y, now, reduced);
        let duration = held.sheet.duration();
        match closed {
            Some(number) => Self::after_hold_closes(duration, number, cx),
            None => cx.notify(),
        }
    }

    /// Runs `change` on the selection as one undo step named `label`, and closes the sheet.
    fn arrange(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        change: fn(&mut cardinal_core::Diagram, &[cardinal_core::ElementId]),
    ) {
        let ids = self.doc.selection.clone();
        self.close_hold(cx);
        if ids.is_empty() {
            return;
        }
        self.doc.edit(label, |diagram| change(diagram, &ids));
        cx.emit(Edited);
        cx.notify();
    }

    /// Locks the selection in place and lets go of it: a locked shape can no longer be picked.
    fn lock_held(&mut self, cx: &mut Context<Self>) {
        self.arrange(tr!("workspace.edit.lock"), cx, |diagram, ids| {
            edit::set_locked(diagram, ids, true)
        });
        self.doc.select(Vec::new());
    }

    /// The sheet of a held shape's actions, over a dimmed canvas.
    pub(super) fn render_hold(
        &self,
        bottom: gpui::Pixels,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let held = self.held.as_ref()?;
        let element = &held.element;
        let tokens = self.tokens;
        let one = held.count == 1;
        let kind = element
            .shape_def()
            .map(|def| cardinal_i18n::get(def.label_key));
        let name = element
            .text
            .lines()
            .next()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .or_else(|| kind.map(str::to_string))
            .unwrap_or_default();
        let row = |id: &'static str, icon: IconName, label: &str, color: gpui::Rgba| {
            let label = SharedString::from(label.to_string());
            ui::control(id, ButtonVariant::Ghost, ButtonSize::Default)
                .w_full()
                .h(ui::height(Control::TouchRow))
                .accessibility_label(label.clone())
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(space::ROWS))
                        .child(ui::icon_sized(icon, color, ui::Region::Rail))
                        .child(
                            div()
                                .text_size(ui::text_size(TextRole::Body))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color)
                                .child(label),
                        ),
                )
        };
        let header = div()
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .pl(px(space::ROWS))
            .pr(px(space::INSIDE))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_baseline()
                    .gap(px(space::INSIDE))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(ui::text_size(TextRole::Title))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.text)
                            .child(SharedString::from(name)),
                    )
                    .when_some(
                        kind.filter(|kind| {
                            element.text.trim() != *kind && !element.text.trim().is_empty()
                        }),
                        |row, kind| {
                            row.child(
                                div()
                                    .flex_none()
                                    .text_size(ui::text_size(TextRole::Label))
                                    .text_color(tokens.text_muted)
                                    .child(format!("· {kind}")),
                            )
                        },
                    ),
            )
            .child(
                touch_icon(ui::control(
                    "phone-hold-close",
                    ButtonVariant::Icon,
                    ButtonSize::Default,
                ))
                .icon(IconName::X)
                .tooltip(tr!("phone.close"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_hold(cx))),
            );
        let line = element.kind.is_line();
        let actions = div()
            .flex()
            .flex_col()
            .px(px(space::INSIDE))
            .when(one, |list| {
                list.child(
                    row(
                        "phone-hold-text",
                        IconName::Pencil,
                        tr!("phone.edit_text"),
                        tokens.text,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            this.close_hold(cx);
                            this.start_writing(window, cx);
                        },
                    )),
                )
            })
            .when(one && !line, |list| {
                list.child(
                    row(
                        "phone-hold-link",
                        IconName::Link,
                        tr!("phone.link_to"),
                        tokens.text,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.close_hold(cx);
                        this.start_link(cx);
                    })),
                )
            })
            .child(
                row(
                    "phone-hold-duplicate",
                    IconName::Copy,
                    tr!("phone.duplicate"),
                    tokens.text,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.close_hold(cx);
                    this.duplicate_selection(cx);
                })),
            )
            .child(
                row(
                    "phone-hold-front",
                    IconName::BringToFront,
                    tr!("phone.to_front"),
                    tokens.text,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.arrange(tr!("phone.to_front"), cx, edit::bring_to_front)
                })),
            )
            .child(
                row(
                    "phone-hold-back",
                    IconName::SendToBack,
                    tr!("phone.to_back"),
                    tokens.text,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.arrange(tr!("phone.to_back"), cx, edit::send_to_back)
                })),
            )
            .child(
                row(
                    "phone-hold-lock",
                    IconName::Lock,
                    tr!("phone.lock"),
                    tokens.text,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.lock_held(cx))),
            )
            .child(div().my(px(space::INSIDE)).h(px(1.0)).bg(tokens.hairline))
            .child(
                row(
                    "phone-hold-delete",
                    IconName::Trash,
                    tr!("phone.delete"),
                    tokens.danger,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.close_hold(cx);
                    this.delete_selection(cx);
                })),
            );
        let closing = held.sheet.closing();
        let (offset, scrim) = sheet::sample(&held.sheet, window, cx);
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("phone-hold-scrim")
                        .absolute()
                        .inset_0()
                        .bg(gpui::black().opacity(scrim))
                        .when(!closing, |scrim| {
                            // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                            scrim.occlude().on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                                    this.close_hold(cx)
                                }),
                            )
                        }),
                )
                .child(
                    div()
                        .id("phone-hold")
                        .occlude()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(-offset))
                        .pt(px(space::LABEL))
                        .pb(bottom + px(space::RELATED))
                        .flex()
                        .flex_col()
                        .gap(px(space::INSIDE))
                        .bg(tokens.raised)
                        .rounded_t(ui::radius(ui::Component::Dialog))
                        .shadow(ui::shadow(&tokens, Elevation::Floating))
                        .child(held.sheet.measure())
                        .child(sheet::below(tokens.raised))
                        .when(tokens.dark, |sheet| {
                            sheet.border_t_1().border_color(tokens.hairline_strong)
                        })
                        .child(sheet::grip(
                            held.sheet.grasp(),
                            cx.entity(),
                            Self::pull_hold,
                        ))
                        .child(sheet::handle(tokens.hairline_strong))
                        .child(header)
                        .child(actions),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{ElementKind, Rect};
    use gpui::TestAppContext;

    #[gpui::test]
    fn a_held_shape_comes_to_the_front_in_one_undo_step_and_locking_drops_it(
        cx: &mut TestAppContext,
    ) {
        let (board, id) = super::super::board::tests::board(cx);
        board.update(cx, |board, cx| {
            let over = board.doc.diagram.add(
                ElementKind::Shape {
                    shape: "rect".into(),
                },
                Rect::new(20.0, 20.0, 100.0, 60.0),
                "",
            );
            board.open_hold(id, cx);
            assert!(board.held.is_some() && board.doc.selection == vec![id]);
            board.arrange(tr!("phone.to_front"), cx, edit::bring_to_front);
            let order: Vec<_> = board.doc.diagram.elements.iter().map(|e| e.id).collect();
            assert_eq!(order, vec![over, id]);
            assert!(board.held.as_ref().is_some_and(|held| held.sheet.closing()));
            assert!(board.doc.undo().is_some());
            assert_eq!(board.doc.diagram.elements.first().map(|e| e.id), Some(id));

            board.open_hold(id, cx);
            board.lock_held(cx);
            assert!(board.doc.diagram.get(id).is_some_and(|e| e.locked));
            assert!(board.doc.selection.is_empty());
        });
    }
}
