//! The normalization section of the Check panel and the actions behind its buttons.
use super::*;
use crate::theme::tokens::{SPACE_10, SPACE_6, SPACE_8};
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
        let mut buttons = div().pt(px(SPACE_6)).flex().gap(px(SPACE_6)).child(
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
            heading(tokens, tr!("check.normalization_heading")).into_any_element(),
            div()
                .pb(px(SPACE_6))
                .text_size(ui::text_size(ui::TextRole::Label))
                .text_color(tokens.text_muted)
                .child(tr!("check.fd_help"))
                .into_any_element(),
            div()
                .font_family(MONO_FONT)
                .child(Textarea::new(&self.panes.fd_input).small().h(px(110.0)))
                .into_any_element(),
            buttons.into_any_element(),
        ];
        let report = match &self.panes.fd_report {
            None => return out,
            Some(Ok(report)) => report,
            Some(Err(error)) => {
                out.push(
                    div()
                        .pt(px(SPACE_8))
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
                    .pt(px(SPACE_10))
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
        let table = self.panes.fd_table;
        if let (Some(id), Some(doc)) = (table, self.doc_mut()) {
            let changed = doc
                .diagram
                .get(id)
                .filter(|e| e.table().is_some())
                .is_some_and(|e| saved_fds(&e.extra) != Some(&text));
            if changed {
                doc.edit(tr!("check.edit_fds"), |diagram| {
                    if let Some(element) = diagram.get_mut(id) {
                        element.extra.insert(FDS_KEY.into(), text);
                    }
                });
            }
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
        let mut next = doc.diagram.clone();
        match cardinal_analysis::decompose::apply_decomposition(&mut next, id, &rels) {
            Ok(new) => {
                if let Some(element) = next.get_mut(id) {
                    element.extra.remove(FDS_KEY);
                }
                doc.edit(tr!("check.edit_normalize"), |d| *d = next);
                let mut sel = vec![id];
                sel.extend(new.iter().copied());
                doc.select(sel);
                self.panes.fd_report = None;
                self.say(tr!("check.decomposed", count = new.len() + 1), Tone::Ok);
                self.inspector.invalidate();
            }
            Err(error) => self.say(error, Tone::Error),
        }
        cx.notify();
    }
}
