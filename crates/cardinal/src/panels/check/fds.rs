//! The normalization section of the Check panel and the actions behind its buttons.
use super::*;
use crate::theme::tokens::space;
use crate::ui;

impl Workspace {
    pub(super) fn normalize_section(
        &self,
        tokens: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let table = doc
            .selection
            .first()
            .filter(|_| doc.selection.len() == 1)
            .and_then(|id| fds_of_table(&doc.diagram, *id));
        let mut buttons = div()
            .pt(px(space::LABEL))
            .flex()
            .gap(px(space::RELATED))
            .child(
                ui::button(tokens, "fd-run", tr!("check.analyze"), Kind::Primary)
                    .on_click(cx.listener(|this, _, _, cx| this.run_fds(cx))),
            );
        if table.is_some() {
            buttons = buttons.child(
                ui::button(tokens, "fd-fill", tr!("check.use_selected"), Kind::Quiet)
                    .on_click(cx.listener(|this, _, window, cx| this.load_table_fds(window, cx))),
            );
        }
        let mut out = vec![
            ui::section_label(tokens, tr!("check.normalization_heading")).into_any_element(),
            div()
                .font_family(MONO_FONT)
                .child(ui::textarea(&self.panes.fd_input, ui::Lines::Regular))
                .into_any_element(),
            buttons.into_any_element(),
        ];
        let report = match &self.panes.fd_report {
            None => return out,
            Some(Ok(report)) => report,
            Some(Err(error)) => {
                out.push(
                    div()
                        .pt(px(space::RELATED))
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.danger)
                        .child(SharedString::from(error.clone()))
                        .into_any_element(),
                );
                return out;
            }
        };
        out.extend(fd_report_view(tokens, report));
        let target = self
            .panes
            .fd_table
            .and_then(|id| doc.diagram.get(id))
            .filter(|e| e.table().is_some());
        if let (Some(rels), Some(element)) = (&report.rels, target) {
            let label = tr!("check.apply_to", name = element.text, count = rels.len());
            out.push(
                div()
                    .pt(px(space::ROWS))
                    .child(
                        ui::button(tokens, "fd-apply", SharedString::from(label), Kind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| this.apply_fds(cx))),
                    )
                    .into_any_element(),
            );
        }
        out
    }

    pub(super) fn run_fds(&mut self, cx: &mut Context<Self>) {
        let text = self.panes.fd_input.read(cx).value().to_string();
        self.panes.fd_report = Some(analyse_fds(&text));
        if let (Some(id), Some(doc)) = (self.panes.fd_table, self.doc_mut()) {
            cardinal_editor::normalize::save(doc, id, &text);
        }
        cx.notify();
    }

    pub(super) fn apply_fds(&mut self, cx: &mut Context<Self>) {
        let rels = match &self.panes.fd_report {
            Some(Ok(report)) => report.rels.clone(),
            _ => None,
        };
        let (Some(id), Some(rels)) = (self.panes.fd_table, rels) else {
            return;
        };
        let Some(doc) = self.doc_mut() else { return };
        match cardinal_editor::normalize::apply(doc, id, &rels) {
            Ok(count) => {
                self.panes.fd_report = None;
                self.say(
                    crate::workspace::said!(tr!("check.decomposed", count = count)),
                    Tone::Ok,
                );
                self.inspector.invalidate();
            }
            Err(error) => self.say(error, Tone::Error),
        }
        cx.notify();
    }
}
