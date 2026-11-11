use super::*;
use cardinal_i18n::tr;

use cardinal_core::extra::{STATUS, TREE_DIRECTION};
use cardinal_core::shapes::{self, Glyph, STATUSES};
use cardinal_core::{Diagram, Element, ElementKind};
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
        if !cardinal_layout::self_arranging(d.kind) {
            return Vec::new();
        }
        let down = d.extra.get(TREE_DIRECTION).is_some_and(|v| v == "down");
        let ent = cx.entity().downgrade();
        vec![row(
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
                            cardinal_layout::keep_arranged(d);
                        })
                    });
                },
            ),
        )
        .into_any_element()]
    }
}
