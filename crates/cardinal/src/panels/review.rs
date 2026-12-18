//! The conceptual-to-logical review screen.
//!
//! [`Workspace::open_review`] runs the conversion without touching the project and shows source and result side by side, with a list of decisions and steps in the middle (`list.rs`).
//! Hovering a row sets a [`Focus`] that highlights the matching elements in both panes through `Review::highlights`.
//! [`Workspace::apply_review`] commits either a new logical model or, when the conceptual model was converted before, a sync plan that merges the changes into the existing one.
//! The pieces are `header.rs` (options and apply bar), `list.rs`, `pane.rs` (one read-only canvas), `model.rs` (state) and `actions.rs`.
use crate::render::paint::{self, View};
use crate::render::scene::{self, Paint};
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::Kind;
use crate::workspace::{Tone, Workspace};
use cardinal_core::convert::{self, Conversion, Options};
use cardinal_core::project::{ModelId, ModelLink};
use cardinal_core::sync::{self, ChangeKind, SyncPlan};
use cardinal_core::{layout, Diagram, DiagramKind, ElementId};
use cardinal_i18n::{tr, tr_n};
use gpui::{
    canvas, div, prelude::*, px, Context, FontWeight, IntoElement, MouseMoveEvent, ParentElement,
    SharedString, Styled, Window,
};
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

mod actions;
mod header;
mod list;
mod model;
mod pane;
pub use model::*;

impl Workspace {
    /// Renders the review screen, or an empty element when no review is open.
    pub fn render_review(
        &mut self,
        tokens: &Tokens,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(review) = &self.review else {
            return div().into_any_element();
        };
        let (hl, hr) = review.highlights();
        let dim = review.focus.is_some();
        let lprims = scene::build(
            &review.source,
            &Paint {
                tokens,
                highlight: &hl,
                dim_others: dim,
                keep_ink: false,
                ..Paint::plain(tokens)
            },
        );
        let syncing = review.sync.is_some();
        let no_hl = HashSet::new();
        let rprims = scene::build(
            review.result(),
            &Paint {
                tokens,
                highlight: if syncing { &no_hl } else { &hr },
                dim_others: dim && !syncing,
                keep_ink: false,
                ..Paint::plain(tokens)
            },
        );
        let tables = review
            .result()
            .elements
            .iter()
            .filter(|e| e.table().is_some())
            .count();

        let left = Self::review_pane(
            tokens,
            true,
            lprims,
            review.source.clone(),
            review.lview.clone(),
            tr!("review.pane_conceptual", name = review.source.name),
            cx,
        );
        let right_label = if syncing {
            tr!(
                "review.pane_synced",
                tables = tr_n!("review.tables", tables)
            )
        } else {
            tr!(
                "review.pane_preview",
                tables = tr_n!("review.tables", tables)
            )
        };
        let right = Self::review_pane(
            tokens,
            false,
            rprims,
            review.result().clone(),
            review.rview.clone(),
            right_label,
            cx,
        );

        let list = self.review_list(review, cx);
        let top = Self::review_header(tokens, review, tables, cx);

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(top)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .child(left)
                    .child(
                        div()
                            .id("rv-list")
                            .w(px(360.0))
                            .flex_none()
                            .h_full()
                            .bg(tokens.panel)
                            .border_l_1()
                            .border_r_1()
                            .border_color(tokens.hairline)
                            .child(list),
                    )
                    .child(right),
            )
            .into_any_element()
    }
}
