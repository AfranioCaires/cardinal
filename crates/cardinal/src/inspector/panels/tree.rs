use super::*;
use cardinal_i18n::tr;

use cardinal_core::extra::TREE_DIRECTION;
use cardinal_core::shapes::{self, Glyph};
use cardinal_core::{Diagram, DiagramKind, Element, ElementKind};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Whether `e` is an org chart person card.
fn is_person(e: &Element) -> bool {
    matches!(&e.kind, ElementKind::Shape { shape } if shapes::glyph(shape) == Glyph::Person)
}

impl Workspace {
    /// The area box of an org chart person, which picks the color of the avatar; empty for anything else.
    pub(super) fn section_area(&self, t: &Tokens, e: &Element) -> Vec<AnyElement> {
        if !is_person(e) {
            return Vec::new();
        }
        vec![row(t, tr!("inspector.area"), self.input(Key::Area))]
    }

    /// Whether an org chart grows left to right or top to bottom; empty for other kinds.
    pub(super) fn section_tree_direction(
        &self,
        t: &Tokens,
        d: &Diagram,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if d.kind != DiagramKind::OrgChart {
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
