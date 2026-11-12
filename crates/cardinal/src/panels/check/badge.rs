use cardinal_core::DiagramKind;

use std::rc::Rc;

use cardinal_analysis::Finding;

use super::*;
use crate::panels::side::Side;

/// The last validation: the document, its revision and the rules in force, then what they found.
pub(crate) type LintCache = Option<(u64, u64, Config, Rc<Vec<Finding>>)>;

impl Workspace {
    /// Findings in the active data model, validated again only when the model or the rule choice changed.
    pub(super) fn findings(&self, doc: &Document) -> Rc<Vec<Finding>> {
        let cfg = config_of(doc);
        let mut cache = self.lint_cache.borrow_mut();
        if let Some((id, rev, c, found)) = cache.as_ref() {
            if *id == doc.id && *rev == doc.rev && *c == cfg {
                return found.clone();
            }
        }
        let found = Rc::new(validate(&doc.diagram, &cfg));
        *cache = Some((doc.id, doc.rev, cfg, found.clone()));
        found
    }

    /// Errors and warnings in the active data model.
    fn lint_counts(&self, doc: &Document) -> (usize, usize) {
        let findings = self.findings(doc);
        let count = |s: Severity| findings.iter().filter(|f| f.severity == s).count();
        (count(Severity::Error), count(Severity::Warning))
    }

    /// The corner badge counting the model's errors and warnings while it is drawn; a click opens the Check panel.
    /// Nothing for other diagram kinds, for a clean model, or while the Check panel is already showing.
    pub(crate) fn render_lint_badge(
        &self,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let doc = self.doc()?;
        let data = matches!(
            doc.diagram.kind,
            DiagramKind::Conceptual | DiagramKind::Logical
        );
        let checking = self.side == Side::Check && !self.settings.side_hidden;
        if !data || checking {
            return None;
        }
        let (errors, warnings) = self.lint_counts(doc);
        if errors + warnings == 0 {
            return None;
        }
        let tone = if errors > 0 { t.danger } else { t.warning };
        let hov = t.hover;
        let badge = div()
            .id("lint-badge")
            .absolute()
            .left(px(12.0))
            .bottom(px(12.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(6.0))
            .bg(t.panel)
            .border_1()
            .border_color(t.hairline)
            .text_size(px(12.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hov))
            .on_click(cx.listener(|this, _, _, cx| {
                this.side = Side::Check;
                this.settings.side_hidden = false;
                cx.notify();
            }))
            .child(
                div()
                    .size(px(16.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(tone)
                    .text_color(t.panel)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::BOLD)
                    .child("!"),
            )
            .child(SharedString::from(tr!(
                "check.badge",
                count = errors + warnings
            )));
        Some(badge.into_any_element())
    }
}
