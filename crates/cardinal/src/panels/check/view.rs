//! Drawing helpers for the Check panel: severity colors, section headings and the [`FdReport`] view.
use super::*;

pub(super) fn severity_color(t: &Tokens, s: Severity) -> gpui::Rgba {
    match s {
        Severity::Error => t.danger,
        Severity::Warning => t.warning,
        Severity::Hint => t.text_muted,
    }
}

pub(super) fn heading(t: &Tokens, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .pt(px(14.0))
        .pb(px(6.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_muted)
        .child(text.into())
}

pub(super) fn fd_report_view(t: &Tokens, r: &FdReport) -> Vec<AnyElement> {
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
            .text_color(t.text_muted)
            .child(text)
    };
    let mut out = Vec::new();
    let keys = r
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
                    .bg(t.accent_wash)
                    .text_color(t.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .child(SharedString::from(r.form.label())),
            )
            .child(small(tr!("check.key_line", keys = keys), t.text_muted))
            .into_any_element(),
    );
    if r.problems.is_empty() {
        out.push(
            small(tr!("check.no_violations").into(), t.success)
                .pt(px(8.0))
                .into_any_element(),
        );
        return out;
    }
    out.push(sub_heading(tr!("check.problems")).into_any_element());
    for p in &r.problems {
        out.push(
            div()
                .mb(px(8.0))
                .pl(px(10.0))
                .border_l_2()
                .border_color(t.warning)
                .child(mono(p.chain.clone(), t.text))
                .child(small(p.kind.to_string(), t.warning))
                .child(small(p.hint.clone(), t.text_muted))
                .into_any_element(),
        );
    }
    let Some(rels) = &r.rels else { return out };
    out.push(sub_heading(tr!("check.proposal_3nf")).into_any_element());
    for rel in rels {
        let key = r.ordered(&rel.key);
        let rest: Vec<String> = r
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
                .text_color(t.text_muted)
                .child("(")
                .child(
                    div()
                        .text_color(t.accent_text)
                        .font_weight(FontWeight::SEMIBOLD)
                        .underline()
                        .child(SharedString::from(key.join(", "))),
                )
                .when(!rest.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(t.text)
                            .child(SharedString::from(format!(", {}", rest.join(", ")))),
                    )
                })
                .child(")")
                .into_any_element(),
        );
    }
    out.push(
        small(tr!("check.underlined_key").into(), t.text_faint)
            .pt(px(2.0))
            .into_any_element(),
    );
    out
}
