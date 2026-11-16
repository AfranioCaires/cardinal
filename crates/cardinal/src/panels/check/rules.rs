//! Findings list and rule toggles of the Check panel.
//!
//! Findings come from the validation cached per revision, shared with the corner badge.
//! Toggling a rule is stored through `Document::edit_project`, so it is undoable and saved with the project.
use super::*;

impl Workspace {
    pub(super) fn findings_section(
        &self,
        tokens: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let findings = self.findings(doc);
        let count = |s: Severity| findings.iter().filter(|f| f.severity == s).count();
        let summary = match findings.len() {
            0 => tr!("check.no_findings").to_string(),
            _ => tr!(
                "check.summary",
                errors = count(Severity::Error),
                warnings = count(Severity::Warning),
                hints = count(Severity::Hint)
            ),
        };
        let mut out = vec![
            heading(tokens, tr!("check.review_heading")).into_any_element(),
            div()
                .pb(px(6.0))
                .text_size(px(12.5))
                .child(SharedString::from(summary))
                .into_any_element(),
        ];
        let hov = tokens.hover;
        for (i, finding) in findings.iter().cloned().enumerate() {
            let ids = finding.elements.clone();
            let repair = finding.fix.zip(finding.elements.first().copied());
            out.push(
                div()
                    .id(SharedString::from(format!("finding-{i}")))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .py(px(6.0))
                    .px(px(6.0))
                    .mx(px(-6.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_many(ids.clone(), cx)))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .child(
                                div()
                                    .text_color(severity_color(tokens, finding.severity))
                                    .child(SharedString::from(finding.severity.label())),
                            )
                            .child(SharedString::from(finding.message)),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(finding.why)),
                    )
                    .when_some(repair, |d, (fix, target)| {
                        d.child(Self::fix_buttons(tokens, i, target, fix, cx))
                    })
                    .into_any_element(),
            );
        }
        out
    }

    pub(super) fn rules_section(
        &self,
        tokens: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let disabled = config_of(doc).disabled;
        let open = self.panes.rules_open;
        let mut out = vec![div()
            .pt(px(10.0))
            .child(
                ui::button(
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
                })),
            )
            .into_any_element()];
        if !open {
            return out;
        }
        for (i, rule_id) in RuleId::all().iter().copied().enumerate() {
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
