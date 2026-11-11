//! Findings list and rule toggles of the Check panel.
//!
//! Findings are recomputed on every render, because validation is cheap next to a repaint.
//! Toggling a rule is stored through `Document::edit_project`, so it is undoable and saved with the project.
use super::*;

impl Workspace {
    pub(super) fn findings_section(
        &self,
        t: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let findings = validate(&doc.diagram, &config_of(doc));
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
            heading(t, tr!("check.review_heading")).into_any_element(),
            div()
                .pb(px(6.0))
                .text_size(px(12.5))
                .child(SharedString::from(summary))
                .into_any_element(),
        ];
        let hov = t.hover;
        for (i, f) in findings.into_iter().enumerate() {
            let ids = f.elements.clone();
            let repair = f.fix.zip(f.elements.first().copied());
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
                                    .text_color(severity_color(t, f.severity))
                                    .child(SharedString::from(f.severity.label())),
                            )
                            .child(SharedString::from(f.message)),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(t.text_muted)
                            .child(SharedString::from(f.why)),
                    )
                    .when_some(repair, |d, (fix, target)| {
                        d.child(Self::fix_buttons(t, i, target, fix, cx))
                    })
                    .into_any_element(),
            );
        }
        out
    }

    pub(super) fn rules_section(
        &self,
        t: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let disabled = config_of(doc).disabled;
        let open = self.panes.rules_open;
        let mut out = vec![div()
            .pt(px(10.0))
            .child(
                ui::button(
                    t,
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
        for (i, r) in RuleId::all().iter().copied().enumerate() {
            out.push(ui::toggle(
                t,
                SharedString::from(format!("rule-{i}")),
                r.title(),
                !disabled.contains(&r),
                true,
                cx.listener(move |this, _, _, cx| this.toggle_rule(r, cx)),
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
        doc.edit_project(|p| {
            p.settings.insert(DISABLED_KEY.into(), list.into());
            p.settings.remove(LEGACY_DISABLED_KEY);
        });
        cx.notify();
    }
}
