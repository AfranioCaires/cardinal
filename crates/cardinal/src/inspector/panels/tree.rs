use super::*;
use cardinal_i18n::tr;

use cardinal_core::extra::{MANUAL_LAYOUT, MIND_LAYOUT, STATUS, TREE_DIRECTION};
use cardinal_core::shapes::{self, Glyph, STATUSES};
use cardinal_core::{Diagram, DiagramKind, Element, ElementKind};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Whether `e` is a shape drawn with glyph `g`.
fn drawn_as(e: &Element, g: Glyph) -> bool {
    matches!(&e.kind, ElementKind::Shape { shape } if shapes::glyph(shape) == g)
}

/// The name of feature status `status`.
fn status_name(status: &str) -> &'static str {
    match status {
        "doing" => tr!("inspector.status_doing"),
        "done" => tr!("inspector.status_done"),
        _ => tr!("inspector.status_planned"),
    }
}

impl Workspace {
    /// The area box of an org chart person, which picks the color of the avatar; empty for anything else.
    pub(super) fn section_area(&self, t: &Tokens, e: &Element) -> Vec<AnyElement> {
        if !drawn_as(e, Glyph::Person) {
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
        if !drawn_as(e, Glyph::Feature) {
            return Vec::new();
        }
        let current = e.extra.get(STATUS).map_or(STATUSES[0], String::as_str);
        let at = STATUSES.iter().position(|s| *s == current).unwrap_or(0);
        let names: Vec<&'static str> = STATUSES.iter().map(|s| status_name(s)).collect();
        let ent = cx.entity().downgrade();
        vec![row(
            t,
            tr!("inspector.status"),
            ui::segmented(t, "feature-status", &names, at, move |i, _, cx| {
                let _ = ent.update(cx, |this, cx| {
                    this.edit_one(tr!("inspector.status"), cx, |d, id| {
                        if let Some(e) = d.get_mut(id) {
                            e.extra.insert(STATUS.into(), STATUSES[i].into());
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
        if !cardinal_layout::self_arranging(d.kind) {
            return Vec::new();
        }
        let down = d.extra.get(TREE_DIRECTION).is_some_and(|v| v == "down");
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
                                if i == 1 {
                                    d.extra.insert(TREE_DIRECTION.into(), "down".into());
                                } else {
                                    d.extra.remove(TREE_DIRECTION);
                                }
                                // Picking a direction lays the diagram out again, even after nodes were moved by hand.
                                d.extra.remove(MANUAL_LAYOUT);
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
                            if i == 1 {
                                d.extra.insert(MANUAL_LAYOUT.into(), "true".into());
                            } else {
                                d.extra.remove(MANUAL_LAYOUT);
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
        let right = d.extra.get(MIND_LAYOUT).is_some_and(|v| v == "right");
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
                                if i == 1 {
                                    d.extra.insert(MIND_LAYOUT.into(), "right".into());
                                } else {
                                    d.extra.remove(MIND_LAYOUT);
                                }
                                // Picking a direction lays the diagram out again, even after nodes were moved by hand.
                                d.extra.remove(MANUAL_LAYOUT);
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
