//! Findings list and rule toggles of the Check panel.
//!
//! Findings come from the validation cached per revision, shared with the corner badge.
//! Toggling a rule is stored through `Document::edit_project`, so it is undoable and saved with the project.
use super::*;
use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_analysis::Finding;

impl Workspace {
    /// The heading of the findings and either the note that there are none or the count of each severity.
    /// The rules button shares the heading's row.
    pub(super) fn findings_header(
        &self,
        tokens: &Tokens,
        findings: &[Finding],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let open = self.panes.rules_open;
        let rules_button = ui::button(
            tokens,
            "rules-toggle",
            if open {
                tr!("check.hide_rules")
            } else {
                tr!("check.choose_rules")
            },
            Kind::Quiet,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.panes.rules_open = !this.panes.rules_open;
            cx.notify();
        }));
        let mut out = vec![div()
            .flex()
            .items_center()
            .justify_between()
            .pt(px(space::RELATED))
            .pb(px(space::LABEL))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.text_muted)
                    .child(tr!("check.review_heading")),
            )
            .child(rules_button)
            .into_any_element()];
        if findings.is_empty() {
            out.push(
                div()
                    .pb(px(space::RELATED))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child(tr!("check.no_findings"))
                    .into_any_element(),
            );
            return out;
        }
        let count = |wanted: Severity| findings.iter().filter(|f| f.severity == wanted).count();
        out.push(
            div()
                .pb(px(space::LABEL))
                .text_size(ui::text_size(ui::TextRole::Control))
                .child(SharedString::from(tr!(
                    "check.summary",
                    errors = count(Severity::Error),
                    warnings = count(Severity::Warning),
                    hints = count(Severity::Hint)
                )))
                .into_any_element(),
        );
        out
    }

    /// The title of a group of findings of one severity, with how many it holds.
    pub(super) fn findings_group(tokens: &Tokens, severity: Severity, count: usize) -> AnyElement {
        let title = match severity {
            Severity::Error => tr!("check.group_errors"),
            Severity::Warning => tr!("check.group_warnings"),
            Severity::Hint => tr!("check.group_hints"),
        };
        div()
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .pt(px(space::ROWS))
            .pb(px(space::LABEL))
            .text_size(ui::text_size(ui::TextRole::Control))
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                div()
                    .size(px(7.0))
                    .rounded_full()
                    .bg(severity_color(tokens, severity)),
            )
            .child(div().text_color(tokens.text).child(title))
            .child(
                div()
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(count.to_string())),
            )
            .into_any_element()
    }

    /// One finding as a button that selects what it is about, with its repairs under it. `index` numbers it among all.
    pub(super) fn finding_row(
        tokens: &Tokens,
        finding: &Finding,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ids = finding.elements.clone();
        let repair = finding.fix.zip(finding.elements.first().copied());
        div()
            .flex()
            .flex_col()
            .gap(px(space::TIGHT))
            .mb(px(space::RELATED))
            .mx(px(-inset::CONTROL))
            .child(
                ui::plain_button(SharedString::from(format!("finding-{index}")))
                    .w_full()
                    .justify_start()
                    .py(px(inset::CONTROL))
                    .px(px(inset::CONTROL))
                    .rounded(ui::radius(ui::Component::Chip))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_many(ids.clone(), cx)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(space::LABEL))
                            .text_left()
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_size(ui::text_size(ui::TextRole::Control))
                                    .child(SharedString::from(finding.message.clone())),
                            )
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_size(ui::text_size(ui::TextRole::Label))
                                    .text_color(tokens.text_muted)
                                    .child(SharedString::from(finding.why.clone())),
                            ),
                    ),
            )
            .when_some(repair, |d, (fix, target)| {
                d.child(
                    div()
                        .px(px(inset::CONTROL))
                        .child(Self::fix_buttons(tokens, index, target, fix, cx)),
                )
            })
            .into_any_element()
    }

    pub(super) fn rules_section(
        &self,
        tokens: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let disabled = config_of(doc).disabled;
        let open = self.panes.rules_open;
        let mut out = Vec::new();
        if !open {
            return out;
        }
        let kind = doc.diagram.kind;
        let rules = RuleId::all()
            .iter()
            .copied()
            .filter(|rule| rule.scope().applies_to(kind));
        for (i, rule_id) in rules.enumerate() {
            out.push(ui::toggle(
                tokens,
                SharedString::from(format!("rule-{i}")),
                rule_id.title(),
                !disabled.contains(&rule_id),
                true,
                cx.listener(move |this, _, _, cx| this.toggle_rule(rule_id, cx)),
            ));
        }
        out
    }

    pub(super) fn toggle_rule(&mut self, rule: RuleId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let mut off: BTreeSet<&str> = config_of(doc).disabled.iter().map(|r| r.as_str()).collect();
        if !off.remove(rule.as_str()) {
            off.insert(rule.as_str());
        }
        let list: Vec<serde_json::Value> = off.into_iter().map(Into::into).collect();
        doc.edit_project(|project| {
            project.settings.insert(DISABLED_KEY.into(), list.into());
        });
        cx.notify();
    }
}
