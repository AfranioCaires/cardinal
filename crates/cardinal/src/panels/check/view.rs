//! Drawing helpers for the Check panel: severity colors, section headings and the [`FdReport`] view.
use super::*;

pub(super) fn severity_color(tokens: &Tokens, severity: Severity) -> gpui::Rgba {
    match severity {
        Severity::Error => tokens.danger,
        Severity::Warning => tokens.warning,
        Severity::Hint => tokens.text_muted,
    }
}

pub(super) fn heading(tokens: &Tokens, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .pt(px(14.0))
        .pb(px(6.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens.text_muted)
        .child(text.into())
}

pub(super) fn fd_report_view(tokens: &Tokens, fd_report: &FdReport) -> Vec<AnyElement> {
    let small = |text: String, color| {
        div()
            .text_size(px(11.5))
            .line_height(px(17.0))
            .text_color(color)
            .child(SharedString::from(text))
    };
    let mono = |text: String, color| {
        div()
            .font_family(MONO_FONT)
            .text_size(px(12.0))
            .line_height(px(18.0))
            .text_color(color)
            .child(SharedString::from(text))
    };
    let sub_heading = |text: &'static str| {
        div()
            .pt(px(12.0))
            .pb(px(4.0))
            .text_size(px(11.0))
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
            .pt(px(10.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .px(px(7.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .bg(tokens.accent_wash)
                    .text_color(tokens.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .child(SharedString::from(fd_report.form.label())),
            )
            .child(small(tr!("check.key_line", keys = keys), tokens.text_muted))
            .into_any_element(),
    );
    if fd_report.problems.is_empty() {
        out.push(
            small(tr!("check.no_violations").into(), tokens.success)
                .pt(px(8.0))
                .into_any_element(),
        );
        return out;
    }
    out.push(sub_heading(tr!("check.problems")).into_any_element());
    for problem in &fd_report.problems {
        out.push(
            div()
                .mb(px(8.0))
                .p(px(8.0))
                .rounded(px(5.0))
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
                .text_size(px(12.0))
                .line_height(px(20.0))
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
            .pt(px(2.0))
            .into_any_element(),
    );
    out
}
