use super::*;
use cardinal_i18n::tr;

use cardinal_core::extra;
use cardinal_core::extra::Status;
use cardinal_core::shapes::Glyph;
use cardinal_core::{Diagram, DiagramKind, Element};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// The name of feature status `status`.
fn status_name(status: Status) -> &'static str {
    match status {
        Status::Planned => tr!("inspector.status_planned"),
        Status::Doing => tr!("inspector.status_doing"),
        Status::Done => tr!("inspector.status_done"),
    }
}

impl Workspace {
    /// The area box of an org chart person, which picks the color of the avatar; empty for anything else.
    pub(super) fn section_area(&self, tokens: &Tokens, element: &Element) -> Vec<AnyElement> {
        if element.glyph() != Some(Glyph::Person) {
            return Vec::new();
        }
        vec![row(
            tokens,
            tr!("inspector.area"),
            self.input(Key::Area, tr!("inspector.area")),
        )]
    }

    /// How far along a feature tree node is; empty for anything else.
    pub(super) fn section_status(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if element.glyph() != Some(Glyph::Feature) {
            return Vec::new();
        }
        let current = Status::of(&element.extra);
        let at = Status::ALL.iter().position(|s| *s == current).unwrap_or(0);
        let names: Vec<&'static str> = Status::ALL.into_iter().map(status_name).collect();
        let ent = cx.entity().downgrade();
        vec![row(
            tokens,
            tr!("inspector.status"),
            ui::segmented(tokens, "feature-status", &names, at, move |i, _, cx| {
                if let Some(ent) = ent.upgrade() {
                    ent.update(cx, |this, cx| {
                        this.edit_one(tr!("inspector.status"), cx, |diagram, id| {
                            if let Some(element) = diagram.get_mut(id) {
                                Status::ALL[i].store(&mut element.extra);
                            }
                        })
                    });
                }
            }),
        )
        .into_any_element()]
    }

    /// Whether an org chart or a tree grows left to right or top to bottom; empty for other kinds.
    pub(super) fn section_tree_direction(
        &self,
        tokens: &Tokens,
        current: &Diagram,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if current.kind == DiagramKind::MindMap {
            return self.section_mind_layout(tokens, current, cx);
        }
        if current.kind.spec().layout != cardinal_core::kinds::Layout::Itself {
            return Vec::new();
        }
        let down = extra::tree_down(&current.extra);
        let ent = cx.entity().downgrade();
        vec![
            row(
                tokens,
                tr!("inspector.tree_direction"),
                ui::segmented(
                    tokens,
                    "tree-direction",
                    &[tr!("inspector.tree_right"), tr!("inspector.tree_down")],
                    down as usize,
                    move |i, _, cx| {
                        if let Some(ent) = ent.upgrade() {
                            ent.update(cx, |this, cx| {
                                this.edit_doc(tr!("inspector.tree_direction"), cx, |diagram| {
                                    extra::set_tree_down(&mut diagram.extra, i == 1);
                                    // Picking a direction lays the diagram out again, even after nodes were moved by hand.
                                    extra::set_manual_layout(&mut diagram.extra, false);
                                    cardinal_layout::keep_arranged(diagram);
                                })
                            });
                        }
                    },
                ),
            )
            .into_any_element(),
            self.layout_mode_row(tokens, current, cx),
        ]
    }

    /// Whether the diagram keeps laying itself out or keeps the positions the user gave its nodes by hand.
    fn layout_mode_row(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let manual = !cardinal_layout::arranges_itself(diagram);
        let ent = cx.entity().downgrade();
        row(
            tokens,
            tr!("inspector.layout_mode"),
            ui::segmented(
                tokens,
                "layout-mode",
                &[tr!("inspector.layout_auto"), tr!("inspector.layout_manual")],
                manual as usize,
                move |i, _, cx| {
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            this.edit_doc(tr!("inspector.layout_mode"), cx, |diagram| {
                                extra::set_manual_layout(&mut diagram.extra, i == 1);
                                if i != 1 {
                                    cardinal_layout::keep_arranged(diagram);
                                }
                            })
                        });
                    }
                },
            ),
        )
        .into_any_element()
    }

    /// Whether a mind map grows on both sides of its central topic or only to the right.
    fn section_mind_layout(
        &self,
        tokens: &Tokens,
        current: &Diagram,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let right = extra::mind_right(&current.extra);
        let ent = cx.entity().downgrade();
        vec![
            row(
                tokens,
                tr!("inspector.mind_layout"),
                ui::segmented(
                    tokens,
                    "mind-layout",
                    &[tr!("inspector.mind_both"), tr!("inspector.mind_right")],
                    right as usize,
                    move |i, _, cx| {
                        if let Some(ent) = ent.upgrade() {
                            ent.update(cx, |this, cx| {
                                this.edit_doc(tr!("inspector.mind_layout"), cx, |diagram| {
                                    extra::set_mind_right(&mut diagram.extra, i == 1);
                                    // Picking a direction lays the diagram out again, even after nodes were moved by hand.
                                    extra::set_manual_layout(&mut diagram.extra, false);
                                    cardinal_layout::keep_arranged(diagram);
                                })
                            });
                        }
                    },
                ),
            )
            .into_any_element(),
            self.layout_mode_row(tokens, current, cx),
        ]
    }
}
