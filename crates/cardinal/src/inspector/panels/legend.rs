use super::*;
use cardinal_i18n::tr;

use cardinal_core::edit::{arrange_legend, refresh_legend};
use cardinal_core::extra::{legend_anchor, legend_row, set_legend_anchor, set_legend_row, Corner};
use cardinal_core::{Element, ElementId, ElementKind};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// Updates legend `id` with `change`, then lays it out again, as one undo step.
    fn change_legend(
        &mut self,
        id: ElementId,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Element),
    ) {
        self.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
            if let Some(element) = diagram.get_mut(id) {
                change(element);
            }
            arrange_legend(diagram, id);
        });
    }

    /// Refreshing a legend from the diagram, keeping it in a corner and choosing how its entries are arranged;
    /// empty for anything that is not a legend.
    pub(super) fn section_legend(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !matches!(element.kind, ElementKind::Legend { .. }) {
            return Vec::new();
        }
        let id = element.id;
        let anchored = legend_anchor(&element.extra);
        let rows = legend_row(&element.extra);
        let me = cx.entity().downgrade();
        let refresh = ui::button(
            tokens,
            "legend-refresh",
            tr!("inspector.legend_refresh"),
            ui::Kind::Quiet,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
                refresh_legend(diagram, id)
            });
        }))
        .into_any_element();
        let layout = {
            let me = me.clone();
            ui::segmented(
                tokens,
                "legend-layout",
                &[tr!("inspector.legend_column"), tr!("inspector.legend_row")],
                rows as usize,
                move |i, _, cx| {
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| {
                            this.change_legend(id, cx, |e| set_legend_row(&mut e.extra, i == 1));
                        });
                    }
                },
            )
        };
        let anchor = {
            let me = me.clone();
            ui::toggle(
                tokens,
                "legend-anchor",
                tr!("inspector.legend_anchor"),
                anchored.is_some(),
                true,
                move |on, _, cx| {
                    let corner = on.then_some(Corner::BottomLeft);
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| {
                            this.change_legend(id, cx, |e| set_legend_anchor(&mut e.extra, corner));
                        });
                    }
                },
            )
        };
        let corners = anchored.map(|current| {
            let me = me.clone();
            ui::segmented(
                tokens,
                "legend-corner",
                &["↖", "↗", "↙", "↘"],
                Corner::ALL
                    .iter()
                    .position(|c| *c == current)
                    .unwrap_or_default(),
                move |i, _, cx| {
                    let corner = Corner::ALL.get(i).copied();
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| {
                            this.change_legend(id, cx, |e| set_legend_anchor(&mut e.extra, corner));
                        });
                    }
                },
            )
        });
        let mut out = vec![
            div().pb(px(8.0)).child(refresh).into_any_element(),
            row(tokens, tr!("inspector.legend_layout"), layout),
            anchor,
        ];
        out.extend(corners.map(|corners| div().pb(px(8.0)).child(corners).into_any_element()));
        out
    }
}
