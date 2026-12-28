//! The sheet a long press on a shape opens: every action on it, in words.

use cardinal_core::edit;
use cardinal_i18n::{tr, tr_n};
use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context};
use gpui_kit_assets::IconName;

use super::board::{Board, Edited};
use super::look;
use super::sheet::{self, Drawer};
use crate::theme::tokens::space;
use crate::ui;

/// The open sheet of a held shape's actions.
pub(super) struct Held {
    pub(super) sheet: Drawer,
    /// The shape as it was when the finger rested on it, so the sheet keeps its title while it lowers after the
    /// shape was deleted.
    element: cardinal_core::Element,
    /// How many shapes the actions apply to.
    count: usize,
    /// Whether the shape is locked, when all there is to do is to unlock it.
    locked: bool,
}

impl Board {
    /// Selects the shape a finger rests on and opens the sheet of its actions.
    pub(super) fn open_hold(&mut self, id: cardinal_core::ElementId, cx: &mut Context<Self>) {
        if !self.doc.selection.contains(&id) {
            self.gathering = false;
            self.doc.select(vec![id]);
        }
        let Some(element) = self.doc.diagram.get(id).cloned() else {
            return;
        };
        self.close_shapes(cx);
        self.props = None;
        self.held = Some(Held {
            sheet: Drawer::opening(ui::motion::now(cx), cx.reduce_motion()),
            locked: element.locked,
            element,
            count: self.doc.selection.len(),
        });
        cx.notify();
    }

    /// Lowers the sheet, and drops it once it is down.
    pub(super) fn close_hold(&mut self, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(held) = self.held.as_mut().filter(|held| !held.sheet.closing()) else {
            return;
        };
        let number = held.sheet.close(now, reduced);
        let duration = held.sheet.duration();
        self.drop_locked();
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
            Some(number) => {
                self.drop_locked();
                Self::after_hold_closes(duration, number, cx);
            }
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

    /// Lets go of a shape that is locked: it was selected only for its sheet.
    pub(super) fn drop_locked(&mut self) {
        let diagram = &self.doc.diagram;
        self.doc
            .selection
            .retain(|id| diagram.get(*id).is_some_and(|e| !e.locked));
    }

    /// Lets the held shape be picked and moved again, and keeps it selected.
    fn unlock_held(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.held.as_ref().map(|held| held.element.id) else {
            return;
        };
        self.doc.edit(tr!("workspace.edit.unlock"), |diagram| {
            edit::set_locked(diagram, &[id], false)
        });
        self.close_hold(cx);
        cx.emit(Edited);
        cx.notify();
    }

    /// Lets every following tap add a shape to the selection or take it out.
    fn gather(&mut self, cx: &mut Context<Self>) {
        self.close_hold(cx);
        self.gathering = true;
        cx.notify();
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
        let kind = super::board::kind_name(element).filter(|_| one);
        let several = (!one).then(|| tr_n!("inspector.elements_n", held.count));
        let name = element
            .text
            .lines()
            .next()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .or_else(|| kind.map(str::to_string));
        let name = several.or(name).unwrap_or_default();
        let row = |id: &'static str, path: gpui::SharedString, label: &'static str| {
            look::canvas::row(
                id,
                path,
                label,
                (tokens.text_muted, tokens.text),
                look::canvas::ROW,
                look::canvas::ROW_GAP,
            )
            .rounded_none()
            .px(px(look::canvas::ROW_INSET))
        };
        let header = look::canvas::sheet_header(
            &tokens,
            name,
            kind.filter(|kind| element.text.trim() != *kind && !element.text.trim().is_empty()),
            "phone-hold-close",
            Self::close_hold,
            cx,
        );
        let line = element.kind.is_line();
        let attached = super::board::attached(element);
        let unlock = div().child(
            row(
                "phone-hold-unlock",
                look::canvas::own("unlock"),
                tr!("phone.unlock"),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.unlock_held(cx))),
        );
        let actions = div()
            .flex()
            .flex_col()
            .when(one && self.writable(), |list| {
                list.child(
                    row(
                        "phone-hold-text",
                        IconName::Pencil.path(),
                        tr!("phone.edit_text"),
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
                        look::canvas::own("link"),
                        tr!("phone.link_to"),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.close_hold(cx);
                        this.toggle_link(cx);
                    })),
                )
            })
            .child(
                row(
                    "phone-hold-more",
                    look::canvas::own("select"),
                    tr!("phone.select_more"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.gather(cx))),
            )
            .when(!attached, |list| {
                list.child(
                    row(
                        "phone-hold-duplicate",
                        IconName::Copy.path(),
                        tr!("phone.duplicate"),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.close_hold(cx);
                        this.duplicate_selection(cx);
                    })),
                )
            })
            .child(
                row(
                    "phone-hold-front",
                    look::canvas::own("to-front"),
                    tr!("phone.to_front"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.arrange(tr!("phone.to_front"), cx, edit::bring_to_front)
                })),
            )
            .child(
                row(
                    "phone-hold-back",
                    look::canvas::own("to-back"),
                    tr!("phone.to_back"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.arrange(tr!("phone.to_back"), cx, edit::send_to_back)
                })),
            )
            .when(!attached, |list| {
                list.child(
                    row(
                        "phone-hold-lock",
                        look::canvas::own("lock"),
                        tr!("phone.lock"),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.lock_held(cx))),
                )
            })
            .child(
                div()
                    .mx(px(space::GROUPS))
                    .my(px(space::INSIDE))
                    .h(px(1.0))
                    .bg(tokens.hairline),
            )
            .child(
                look::canvas::row(
                    "phone-hold-delete",
                    IconName::Trash.path(),
                    tr!("phone.delete"),
                    (tokens.danger, tokens.danger),
                    look::canvas::ROW,
                    look::canvas::ROW_GAP,
                )
                .rounded_none()
                .px(px(look::canvas::ROW_INSET))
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
                        .bg(gpui::black()
                            .opacity(scrim * look::canvas::scrim(&tokens) / sheet::SCRIM))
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
                        .pb(bottom + px(space::RELATED))
                        .flex()
                        .flex_col()
                        .bg(tokens.raised)
                        .rounded_t(px(look::canvas::DOCK_RADIUS))
                        .shadow(look::canvas::sheet_shadow(&tokens))
                        .child(held.sheet.measure())
                        .child(sheet::below(tokens.raised))
                        .child(sheet::grip(
                            held.sheet.grasp(),
                            cx.entity(),
                            Self::pull_hold,
                        ))
                        .child(look::canvas::grab_bar(&tokens))
                        .child(header)
                        .child(if held.locked { unlock } else { actions }),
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

            board.open_hold(id, cx);
            board.close_hold(cx);
            assert!(board.doc.selection.is_empty());
            board.open_hold(id, cx);
            board.unlock_held(cx);
            assert!(board.doc.diagram.get(id).is_some_and(|e| !e.locked));
            assert_eq!(board.doc.selection, vec![id]);
            board.undo(cx);
            assert!(board.doc.diagram.get(id).is_some_and(|e| e.locked));
            assert!(board.doc.selection.is_empty());
        });
    }
}
