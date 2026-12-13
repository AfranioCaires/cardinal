//! Drawing helpers for the Check panel: severity colors, section headings and the [`FdReport`] view.
use super::*;
use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use crate::ui;

pub(super) fn severity_color(tokens: &Tokens, severity: Severity) -> gpui::Rgba {
    match severity {
        Severity::Error => tokens.danger,
        Severity::Warning => tokens.warning,
        Severity::Hint => tokens.text_muted,
    }
}

pub(super) fn heading(tokens: &Tokens, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .pt(px(SPACE_12))
        .pb(px(SPACE_6))
        .text_size(ui::text_size(ui::TextRole::Label))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens.text_muted)
        .child(text.into())
}

pub(super) fn fd_report_view(tokens: &Tokens, fd_report: &FdReport) -> Vec<AnyElement> {
    let small = |text: String, color| {
        div()
            .text_size(ui::text_size(ui::TextRole::Label))
            .line_height(ui::line_height(ui::TextRole::Control))
            .text_color(color)
            .child(SharedString::from(text))
    };
    let mono = |text: String, color| {
        div()
            .font_family(MONO_FONT)
            .text_size(ui::text_size(ui::TextRole::Control))
            .line_height(ui::line_height(ui::TextRole::Code))
            .text_color(color)
            .child(SharedString::from(text))
    };
    let sub_heading = |text: &'static str| {
        div()
            .pt(px(SPACE_12))
            .pb(px(SPACE_4))
            .text_size(ui::text_size(ui::TextRole::Chip))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens.text_muted)
            .child(text)
    };
    let mut out = Vec::new();
    let keys = fd_report
        .keys
        .iter()
        .map(|k| k.join(", "))
        .collect::<Vec<_>>()
        .join(tr!("check.or_sep"));
    out.push(
        div()
            .pt(px(SPACE_10))
            .flex()
            .items_center()
            .gap(px(SPACE_8))
            .child(
                div()
                    .px(px(SPACE_6))
                    .py(px(SPACE_2))
                    .rounded(ui::radius(ui::Component::Chip))
                    .bg(tokens.recessed)
                    .text_color(tokens.text_muted)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child(SharedString::from(fd_report.form.label())),
            )
            .child(small(tr!("check.key_line", keys = keys), tokens.text_muted))
            .into_any_element(),
    );
    if fd_report.problems.is_empty() {
        out.push(
            small(tr!("check.no_violations").into(), tokens.success)
                .pt(px(SPACE_8))
                .into_any_element(),
        );
        return out;
    }
    out.push(sub_heading(tr!("check.problems")).into_any_element());
    for problem in &fd_report.problems {
        out.push(
            div()
                .mb(px(SPACE_8))
                .p(px(SPACE_8))
                .rounded(ui::radius(ui::Component::ListRow))
                .border_1()
                .border_color(tokens.hairline)
                .child(mono(problem.chain.clone(), tokens.text))
                .child(small(problem.kind.to_string(), tokens.warning))
                .child(small(problem.hint.clone(), tokens.text_muted))
                .into_any_element(),
        );
    }
    let Some(rels) = &fd_report.rels else {
        return out;
    };
    out.push(sub_heading(tr!("check.proposal_3nf")).into_any_element());
    for rel in rels {
        let key = fd_report.ordered(&rel.key);
        let rest: Vec<String> = fd_report
            .ordered(&rel.attrs)
            .into_iter()
            .filter(|a| !rel.key.contains(a))
            .collect();
        out.push(
            div()
                .flex()
                .flex_wrap()
                .font_family(MONO_FONT)
                .text_size(ui::text_size(ui::TextRole::Control))
                .line_height(ui::line_height(ui::TextRole::Body))
                .text_color(tokens.text_muted)
                .child("(")
                .child(
                    div()
                        .text_color(tokens.accent_text)
                        .font_weight(FontWeight::SEMIBOLD)
                        .underline()
                        .child(SharedString::from(key.join(", "))),
                )
                .when(!rest.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(tokens.text)
                            .child(SharedString::from(format!(", {}", rest.join(", ")))),
                    )
                })
                .child(")")
                .into_any_element(),
        );
    }
    out.push(
        small(tr!("check.underlined_key").into(), tokens.text_faint)
            .pt(px(SPACE_2))
            .into_any_element(),
    );
    out
}
