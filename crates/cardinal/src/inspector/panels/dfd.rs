use super::*;
use cardinal_i18n::tr;

use cardinal_core::dfd::{is_process, part_of, renumber, set_notation, yourdon};
use cardinal_core::shapes::Dfd;
use cardinal_core::{Diagram, DiagramKind, Element};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// The number box of a data flow process or store, and a button exploding a process into the level below;
    /// empty for anything else.
    pub(super) fn section_dfd(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(k) = part_of(element) else {
            return Vec::new();
        };
        if k == Dfd::Entity {
            return Vec::new();
        }
        let mut out = vec![row(
            tokens,
            tr!("inspector.dfd_number"),
            self.input(Key::Number, tr!("inspector.dfd_number")),
        )];
        if is_process(element) {
            let id = element.id;
            out.push(
                ui::button(
                    tokens,
                    "dfd-explode",
                    tr!("inspector.dfd_explode"),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.drill_down(id, cx);
                }))
                .into_any_element(),
            );
        }
        out
    }

    /// The notation a data flow diagram is drawn in, and a button numbering its processes again in reading order.
    pub(super) fn section_dfd_notation(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if diagram.kind != DiagramKind::Dfd {
            return Vec::new();
        }
        let ent = cx.entity().downgrade();
        let labels = [tr!("core.dfd.gane_sarson"), tr!("core.dfd.yourdon")];
        let notation = row(
            tokens,
            tr!("inspector.notation"),
            ui::segmented(
                tokens,
                "dfd-notation",
                &labels,
                yourdon(diagram) as usize,
                move |i, _, cx| {
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            this.edit_doc(tr!("inspector.edit.notation"), cx, |diagram| {
                                set_notation(diagram, i == 1)
                            })
                        });
                    }
                },
            ),
        );
        let renumber_button = ui::button(
            tokens,
            "dfd-renumber",
            tr!("inspector.dfd_renumber"),
            ui::Kind::Quiet,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.edit_doc(tr!("inspector.dfd_renumber"), cx, renumber);
        }))
        .into_any_element();
        vec![notation, renumber_button]
    }
}
