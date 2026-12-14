//! The SQL panel: generated DDL, migration scripts and Prisma schemas for the active model.
//!
//! The target ([`Target`]) and its options are stored in the project settings, so each project remembers its dialect.
//! `target::script` produces the text: a full script, a migration against the last marked version when migration mode is on, or a Prisma schema.
//! `toolbar.rs` holds the controls, `problems.rs` the generator warnings with one-click fixes, `code.rs` the highlighted view and `actions.rs` the edits and saving.
use crate::doc::Document;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::Kind;
use crate::workspace::{Tone, Workspace};
use cardinal_core::project::Snapshot;
use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::{tr, tr_n};
use cardinal_sql::Dialect;
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, IntoElement, ParentElement, SharedString, Styled,
    StyledText,
};
use gpui_component::scroll::{ScrollableElement as _, Scrollbar, ScrollbarMode};
use std::borrow::Cow;

mod actions;
mod code;
mod problems;
mod target;
mod toolbar;
pub use target::*;

impl Workspace {
    /// Renders the toolbar, the problem list and the code view, or an empty element without a document.
    pub fn render_sql(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let target = target_of(doc);
        let snapshot = last_snapshot(doc)
            .map(|s| s.label.clone())
            .filter(|_| target != Target::Prisma);
        let migration = self.sql_migration && snapshot.is_some();
        let ddl = cached_script(doc, migration);
        let fixable = doc.diagram.kind == DiagramKind::Logical;

        let toolbar = self.sql_toolbar(tokens, doc, &ddl, target, snapshot, migration, cx);
        let problems = self.sql_problems(tokens, &ddl, fixable, cx);
        let code = code::code_view(tokens, &ddl.text, target);

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(toolbar)
            .children(problems)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.0))
                    .bg(tokens.raised)
                    .child(
                        div()
                            .id("sql-code")
                            .size_full()
                            .overflow_scroll()
                            .track_scroll(&self.panes.sql_scroll)
                            .child(code),
                    )
                    .child(Scrollbar::new(&self.panes.sql_scroll).mode(ScrollbarMode::Always)),
            )
            .into_any_element()
    }
}
