//! The Check panel: model validation, functional-dependency normalization and rule selection.
//!
//! - [`Workspace::render_check`] stacks three sections: findings from [`cardinal_analysis::validate`] (`rules.rs`), the normalization workbench (`fds.rs`) and the rule toggles.
//! - [`FdReport`] (`report.rs`) is the analysis result for the text typed into the dependency box; `view.rs` only draws it.
//! - Rule switches live in the project settings under `disabled_rules`, and a table's dependency text under the element's `functional_dependencies` extra, so both travel with the saved file.
use crate::doc::Document;
use crate::theme::tokens::inset;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};
use cardinal_analysis::normalize::{self, NormalForm};
use cardinal_analysis::{validate, Config, RuleId, Severity};
use cardinal_core::{Diagram, ElementKind};
use cardinal_i18n::tr;
use gpui::{
    div, list, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_component::scroll::Scrollbar;
use std::collections::BTreeSet;
use std::rc::Rc;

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

pub(crate) const DISABLED_KEY: &str = cardinal_paper::DISABLED_RULES_SETTING;

const FDS_KEY: &str = cardinal_core::extra::FUNCTIONAL_DEPENDENCIES;

fn saved_fds(extra: &std::collections::BTreeMap<String, String>) -> Option<&String> {
    extra.get(FDS_KEY)
}

fn config_of(doc: &Document) -> Config {
    config_from(&doc.project_ref().settings)
}

fn config_from(settings: &std::collections::BTreeMap<String, serde_json::Value>) -> Config {
    let from_settings = settings
        .get(DISABLED_KEY)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str());
    Config {
        disabled: from_settings.filter_map(RuleId::from_str_id).collect(),
    }
}

fn fds_of_table(diagram: &Diagram, id: cardinal_core::ElementId) -> Option<String> {
    let element = diagram.get(id)?;
    let ElementKind::Table(table) = &element.kind else {
        return None;
    };
    if let Some(saved) = saved_fds(&element.extra).filter(|s| !s.trim().is_empty()) {
        return Some(saved.clone());
    }
    let cols = || table.fields.iter().filter(|f| !f.separator);
    let names: Vec<&str> = cols().map(|f| f.name.as_str()).collect();
    let key: Vec<&str> = cols()
        .filter(|f| f.primary_key)
        .map(|f| f.name.as_str())
        .collect();
    let rest: Vec<&str> = cols()
        .filter(|f| !f.primary_key)
        .map(|f| f.name.as_str())
        .collect();
    let mut text = format!("{}({})\n", element.text, names.join(", "));
    if !key.is_empty() && !rest.is_empty() {
        text += &format!("{} -> {}\n", key.join(", "), rest.join(", "));
    }
    Some(text)
}

/// A row of the Check panel's list, which builds only the rows in view.
#[derive(Clone, Copy)]
pub(crate) enum CheckRow {
    Findings,
    Group(Severity, usize),
    Finding { at: usize, number: usize },
    Normalize,
    Rules,
}

/// What the Check panel's list holds for one model state, and the state it was made for.
pub(crate) struct CheckRows {
    rows: Rc<Vec<CheckRow>>,
    findings: Rc<Vec<cardinal_analysis::Finding>>,
}

impl CheckRows {
    pub(crate) fn new() -> Self {
        Self {
            rows: Rc::new(Vec::new()),
            findings: Rc::new(Vec::new()),
        }
    }
}

/// How tall an unmeasured row is assumed to be, so the scrollbar is sized before every row has been seen.
const ROW_HINT_H: f32 = 64.0;

impl Workspace {
    /// Renders the whole panel, or an empty element when no document is open.
    pub fn render_check(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let findings = self.findings(doc);
        let mut rows = vec![CheckRow::Findings];
        let mut number = 0;
        for severity in [Severity::Error, Severity::Warning, Severity::Hint] {
            let group: Vec<usize> = findings
                .iter()
                .enumerate()
                .filter(|(_, finding)| finding.severity == severity)
                .map(|(at, _)| at)
                .collect();
            if group.is_empty() {
                continue;
            }
            rows.push(CheckRow::Group(severity, group.len()));
            for at in group {
                rows.push(CheckRow::Finding { at, number });
                number += 1;
            }
        }
        if doc.diagram.kind.is_relational() {
            rows.push(CheckRow::Normalize);
        }
        rows.push(CheckRow::Rules);
        let state = self.panes.check_list.clone();
        let old = state.item_count();
        if old == 0 {
            state.reset_with_uniform_height(rows.len(), px(ROW_HINT_H));
        } else if old != rows.len() {
            state.splice(0..old, rows.len());
        }
        let count = rows.len();
        state.remeasure_items(count.saturating_sub(2)..count);
        self.panes.check_rows = CheckRows {
            rows: Rc::new(rows),
            findings,
        };
        let rows = self.panes.check_rows.rows.clone();
        let workspace = cx.entity();
        let tokens = *tokens;
        div()
            .id("check-scroll")
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .child(
                list(state.clone(), move |ix, _, cx| {
                    let Some(row) = rows.get(ix).copied() else {
                        return div().into_any_element();
                    };
                    ui::list_row(workspace.update(cx, |this, cx| this.check_row(row, &tokens, cx)))
                })
                .size_full(),
            )
            .child(Scrollbar::new(&state))
            .into_any_element()
    }

    /// Draws one row of the list, which the list asks for only while it is in view.
    fn check_row(&mut self, row: CheckRow, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let findings = self.panes.check_rows.findings.clone();
        let body = div().flex().flex_col().px(px(inset::PANEL));
        match row {
            CheckRow::Findings => body.children(self.findings_header(tokens, &findings, cx)),
            CheckRow::Group(severity, count) => {
                body.child(Self::findings_group(tokens, severity, count))
            }
            CheckRow::Finding { at, number } => match findings.get(at) {
                Some(finding) => body.child(Self::finding_row(tokens, finding, number, cx)),
                None => body,
            },
            CheckRow::Normalize => body.children(self.normalize_section(tokens, doc, cx)),
            CheckRow::Rules => body
                .pb(px(inset::PANEL))
                .children(self.rules_section(tokens, doc, cx)),
        }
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
            self.say(
                crate::workspace::said!(tr!("check.select_table")),
                Tone::Info,
            );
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
