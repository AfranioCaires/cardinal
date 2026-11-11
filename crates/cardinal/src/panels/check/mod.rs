//! The Check panel: model validation, functional-dependency normalization and rule selection.
//!
//! - [`Workspace::render_check`] stacks three sections: findings from [`cardinal_analysis::validate`] (`rules.rs`), the normalization workbench (`fds.rs`) and the rule toggles.
//! - [`FdReport`] (`report.rs`) is the analysis result for the text typed into the dependency box; `view.rs` only draws it.
//! - Rule switches live in the project settings under `disabled_rules`, and a table's dependency text under the element's `functional_dependencies` extra, so both travel with the saved file.
//!   The Portuguese-era names `regras_desligadas` and `dependencias` are still read and are removed on the next write.
use crate::doc::Document;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};
use cardinal_analysis::normalize::{self, NormalForm};
use cardinal_analysis::{validate, Config, RuleId, Severity};
use cardinal_core::{Diagram, ElementKind};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_component::input::Textarea;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::Sizable;
use std::collections::BTreeSet;

/// The canvas badge counting the model's problems while it is drawn.
mod badge;
mod fds;
/// One-click repairs offered next to findings.
mod fixes;
mod report;
mod rules;
#[cfg(test)]
mod tests;
mod view;
pub(crate) use badge::LintCache;
pub use report::*;
use view::*;

const DISABLED_KEY: &str = "disabled_rules";
const LEGACY_DISABLED_KEY: &str = "regras_desligadas";

const FDS_KEY: &str = "functional_dependencies";
const LEGACY_FDS_KEY: &str = "dependencias";

fn saved_fds(extra: &std::collections::BTreeMap<String, String>) -> Option<&String> {
    extra.get(FDS_KEY).or_else(|| extra.get(LEGACY_FDS_KEY))
}

fn config_of(doc: &Document) -> Config {
    config_from(&doc.project_ref().settings)
}

fn config_from(settings: &std::collections::BTreeMap<String, serde_json::Value>) -> Config {
    let from_settings = settings
        .get(DISABLED_KEY)
        .or_else(|| settings.get(LEGACY_DISABLED_KEY))
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str());
    Config {
        disabled: from_settings.filter_map(RuleId::from_str_id).collect(),
    }
}

fn fds_of_table(d: &Diagram, id: cardinal_core::ElementId) -> Option<String> {
    let e = d.get(id)?;
    let ElementKind::Table(t) = &e.kind else {
        return None;
    };
    if let Some(saved) = saved_fds(&e.extra).filter(|s| !s.trim().is_empty()) {
        return Some(saved.clone());
    }
    let cols = || t.fields.iter().filter(|f| !f.separator);
    let names: Vec<&str> = cols().map(|f| f.name.as_str()).collect();
    let key: Vec<&str> = cols()
        .filter(|f| f.primary_key)
        .map(|f| f.name.as_str())
        .collect();
    let rest: Vec<&str> = cols()
        .filter(|f| !f.primary_key)
        .map(|f| f.name.as_str())
        .collect();
    let mut text = format!("{}({})\n", e.text, names.join(", "));
    if !key.is_empty() && !rest.is_empty() {
        text += &format!("{} -> {}\n", key.join(", "), rest.join(", "));
    }
    Some(text)
}

impl Workspace {
    /// Renders the whole panel, or an empty element when no document is open.
    pub fn render_check(&mut self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let mut body = div().flex().flex_col().px(px(14.0)).pb(px(16.0));
        body = body.children(self.findings_section(t, doc, cx));
        body = body.children(self.normalize_section(t, doc, cx));
        body = body.children(self.rules_section(t, doc, cx));
        div()
            .id("check-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scrollbar()
            .child(body)
            .into_any_element()
    }

    /// Loads the functional dependencies of the single selected table into the editor and makes it the target of Apply.
    /// Saved dependencies win; otherwise a starting text is derived from the table, with its primary key determining every other column.
    /// Reports an info message when the selection is not exactly one table.
    pub fn load_table_fds(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some((id, text)) = doc
            .selection
            .first()
            .filter(|_| doc.selection.len() == 1)
            .and_then(|id| fds_of_table(&doc.diagram, *id).map(|t| (*id, t)))
        else {
            self.say(tr!("check.select_table"), Tone::Info);
            cx.notify();
            return;
        };
        self.panes.fd_table = Some(id);
        self.panes.fd_report = None;
        self.panes
            .fd_input
            .update(cx, |s, cx| s.set_value(text, window, cx));
        cx.notify();
    }

    /// Replaces the selection with `ids` and refreshes the inspector.
    pub fn select_many(&mut self, ids: Vec<cardinal_core::ElementId>, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.select(ids);
        }
        self.inspector.invalidate();
        cx.notify();
    }
}
