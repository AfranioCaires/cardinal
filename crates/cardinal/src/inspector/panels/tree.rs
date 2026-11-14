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
    pub(super) fn section_area(&self, t: &Tokens, e: &Element) -> Vec<AnyElement> {
        if e.glyph() != Some(Glyph::Person) {
            return Vec::new();
        }
        vec![row(t, tr!("inspector.area"), self.input(Key::Area))]
    }

    /// How far along a feature tree node is; empty for anything else.
    pub(super) fn section_status(
        &self,
        t: &Tokens,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if e.glyph() != Some(Glyph::Feature) {
            return Vec::new();
        }
        let current = Status::of(&e.extra);
        let at = Status::ALL.iter().position(|s| *s == current).unwrap_or(0);
        let names: Vec<&'static str> = Status::ALL.into_iter().map(status_name).collect();
        let ent = cx.entity().downgrade();
        vec![row(
            t,
            tr!("inspector.status"),
            ui::segmented(t, "feature-status", &names, at, move |i, _, cx| {
                let _ = ent.update(cx, |this, cx| {
                    this.edit_one(tr!("inspector.status"), cx, |d, id| {
                        if let Some(e) = d.get_mut(id) {
                            Status::ALL[i].store(&mut e.extra);
                        }
                    })
                });
            }),
        )
        .into_any_element()]
    }

    /// Whether an org chart or a tree grows left to right or top to bottom; empty for other kinds.
    pub(super) fn section_tree_direction(
        &self,
        t: &Tokens,
        d: &Diagram,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if d.kind == DiagramKind::MindMap {
            return self.section_mind_layout(t, d, cx);
        }
        if d.kind.spec().layout != cardinal_core::kinds::Layout::Itself {
            return Vec::new();
        }
        let down = extra::tree_down(&d.extra);
        let ent = cx.entity().downgrade();
        vec![
            row(
                t,
                tr!("inspector.tree_direction"),
                ui::segmented(
                    t,
                    "tree-direction",
                    &[tr!("inspector.tree_right"), tr!("inspector.tree_down")],
                    down as usize,
                    move |i, _, cx| {
                        let _ = ent.update(cx, |this, cx| {
                            this.edit_doc(tr!("inspector.tree_direction"), cx, |d| {
                                extra::set_tree_down(&mut d.extra, i == 1);
                                // Picking a direction lays the diagram out again, even after nodes were moved by hand.
                                extra::set_manual_layout(&mut d.extra, false);
                                cardinal_layout::keep_arranged(d);
                            })
                        });
                    },
                ),
            )
            .into_any_element(),
            self.layout_mode_row(t, d, cx),
        ]
    }

    /// Whether the diagram keeps laying itself out or keeps the positions the user gave its nodes by hand.
    fn layout_mode_row(&self, t: &Tokens, d: &Diagram, cx: &mut Context<Self>) -> AnyElement {
        let manual = !cardinal_layout::arranges_itself(d);
        let ent = cx.entity().downgrade();
        row(
            t,
            tr!("inspector.layout_mode"),
            ui::segmented(
                t,
                "layout-mode",
                &[tr!("inspector.layout_auto"), tr!("inspector.layout_manual")],
                manual as usize,
                move |i, _, cx| {
                    let _ = ent.update(cx, |this, cx| {
                        this.edit_doc(tr!("inspector.layout_mode"), cx, |d| {
                            extra::set_manual_layout(&mut d.extra, i == 1);
                            if i != 1 {
                                cardinal_layout::keep_arranged(d);
                            }
                        })
                    });
                },
            ),
        )
        .into_any_element()
    }

    /// Whether a mind map grows on both sides of its central topic or only to the right.
    fn section_mind_layout(
        &self,
        t: &Tokens,
        d: &Diagram,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let right = extra::mind_right(&d.extra);
        let ent = cx.entity().downgrade();
        vec![
            row(
                t,
                tr!("inspector.mind_layout"),
                ui::segmented(
                    t,
                    "mind-layout",
                    &[tr!("inspector.mind_both"), tr!("inspector.mind_right")],
                    right as usize,
                    move |i, _, cx| {
                        let _ = ent.update(cx, |this, cx| {
                            this.edit_doc(tr!("inspector.mind_layout"), cx, |d| {
                                extra::set_mind_right(&mut d.extra, i == 1);
                                // Picking a direction lays the diagram out again, even after nodes were moved by hand.
                                extra::set_manual_layout(&mut d.extra, false);
                                cardinal_layout::keep_arranged(d);
                            })
                        });
                    },
                ),
            )
            .into_any_element(),
            self.layout_mode_row(t, d, cx),
        ]
    }
}
