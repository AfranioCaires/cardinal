//! Opening, applying and focusing a review.
use super::*;

impl Workspace {
    /// Starts a review of the active conceptual diagram.
    /// Reports an info message and stays closed when there is no entity to convert; does nothing for other diagram kinds.
    /// When a logical model already derives from this one, the review starts in sync mode with the stored choices.
    pub fn open_review(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        if !doc.diagram.elements.iter().any(|e| e.kind.is_entity()) {
            self.say(
                crate::workspace::said!(tr!("review.no_entities")),
                Tone::Info,
            );
            cx.notify();
            return;
        }
        if doc.diagram.kind != DiagramKind::Conceptual {
            return;
        }
        let source = doc.diagram.clone();
        let model = doc.active_model.clone();
        let existing = doc
            .project_ref()
            .derived_from(&model)
            .find_map(|l| doc.model_diagram(&l.to).map(|d| (l.clone(), d.clone())));
        let (opts, sync_state) = match existing {
            Some((link, ours)) => {
                let opts = sync::options_of(&link);
                let plan = sync::plan(&source, &ours, &link);
                (
                    opts,
                    Some(SyncState {
                        target: link.to.clone(),
                        ours,
                        link,
                        plan,
                    }),
                )
            }
            None => (Options::default(), None),
        };
        let conv = laid_out(&source, &opts);
        self.review = Some(Review {
            doc_id: doc.id,
            model,
            sync: sync_state,
            source,
            opts,
            conv,
            focus: None,
            lview: Rc::new(Cell::new(None)),
            rview: Rc::new(Cell::new(None)),
        });
        cx.notify();
    }

    /// Closes the review and commits it to its document.
    /// Sync mode replaces the target model and updates the link; otherwise a new logical model is added and linked to its conceptual source.
    /// Does nothing when the document was closed in the meantime.
    pub fn apply_review(&mut self, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        let Some(review) = self.review.take() else {
            return;
        };
        let Some(i) = self.docs.iter().position(|d| d.id == review.doc_id) else {
            return;
        };
        self.active = Some(i);
        let doc = &mut self.docs[i];
        if let Some(st) = review.sync {
            let count = st.plan.changes.len();
            let conflicts = st.plan.conflicts();
            let mut link = st.plan.link.clone();
            link.choices = review.opts.choices.iter().map(|(k, v)| (*k, *v)).collect();
            doc.replace_model(&st.target, tr!("review.edit_sync"), st.plan.result);
            doc.edit_project(|project| {
                if let Some(model_link) = project.link_to_mut(&st.target) {
                    *model_link = link;
                }
            });
            doc.switch_model(&st.target);
            let msg = match (count, conflicts) {
                (0, _) => tr!("review.sync_up_to_date").to_string(),
                (count, 0) => tr!("review.synced", n = count),
                (count, c) => tr!("review.synced_conflicts", n = count, conflicts = c),
            };
            self.say(msg, Tone::Ok);
        } else {
            let tables = review
                .conv
                .logical
                .elements
                .iter()
                .filter(|e| e.table().is_some())
                .count();
            let mut logical = review.conv.logical.clone();
            logical.name = tr!("review.logical_name", name = review.source.name);
            let to = doc.add_model(logical);
            let link = sync::link_new(review.model.clone(), to, &review.conv, &review.opts);
            doc.edit_project(|p| p.links.push(link));
            self.say(
                crate::workspace::said!(tr!(
                    "review.created",
                    tables = tr_n!("review.tables", tables)
                )),
                Tone::Ok,
            );
        }
        self.after_switch(cx);
    }

    pub(super) fn hover_focus(&mut self, focus: Focus, hovered: bool, cx: &mut Context<Self>) {
        let holds = self.review.as_ref().is_some_and(|r| r.focus == Some(focus));
        if hovered {
            self.set_focus(Some(focus), cx);
            return;
        }
        if holds {
            self.set_focus(None, cx);
        }
    }

    pub(super) fn set_focus(&mut self, focus: Option<Focus>, cx: &mut Context<Self>) {
        if let Some(review) = &mut self.review {
            if review.focus != focus {
                review.focus = focus;
                cx.notify();
            }
        }
    }
}
