//! Switching, adding, duplicating and removing the models and papers of a project.
//!
//! A project holds several models (conceptual, logical, flowchart and so on) and papers while the document edits one
//! at a time (`Document::open_item`).
use cardinal_core::project::ModelId;
use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::{tr, tr_n};
use gpui::{Context, Window};

use crate::ui;
use crate::workspace::{Tone, Workspace};

impl Workspace {
    /// Makes `id` the active model, or opens it when it names a paper; does nothing if it is already shown or
    /// unknown.
    pub fn switch_model(&mut self, id: &ModelId, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        if self
            .doc()
            .is_some_and(|d| d.project_ref().paper(id).is_some())
        {
            self.slides_commit(cx);
            self.open_paper(id, cx);
            return;
        }
        if self
            .doc()
            .is_some_and(|d| d.project_ref().presentation(id).is_some())
        {
            self.open_presentation(id, cx);
            return;
        }
        self.paper_commit(cx);
        self.slides_commit(cx);
        if let Some(doc) = self.doc_mut() {
            if doc.switch_model(id) {
                self.after_switch(cx);
            }
        }
    }

    /// Adds an empty model of `kind`, named after its kind and a running number, and switches to it.
    pub fn add_model(&mut self, kind: DiagramKind, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        let Some(doc) = self.doc_mut() else { return };
        let number = doc.models().iter().filter(|m| m.1 == kind).count() + 1;
        doc.add_model(Diagram::new(kind, format!("{}_{number}", kind.label())));
        self.say(
            crate::workspace::said!(tr!("shell.model_added", kind = kind.label().to_lowercase())),
            Tone::Info,
        );
        self.after_switch(cx);
    }

    /// Asks for confirmation, then removes the active model.
    /// Refuses to remove the last model; the dialog warns when other models were derived from this one.
    pub fn remove_active_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.paper_is_open() {
            self.remove_open_paper(window, cx);
            return;
        }
        if self.slides_open() {
            self.remove_open_presentation(window, cx);
            return;
        }
        let Some(doc) = self.doc() else { return };
        if doc.models().len() < 2 {
            self.say(crate::workspace::said!(tr!("shell.model_last")), Tone::Info);
            cx.notify();
            return;
        }
        let id = doc.active_model.clone();
        let name = doc.diagram.name.clone();
        let derived = doc.project_ref().derived_from(&id).count();
        let mut detail = if derived > 0 {
            tr!("shell.model_remove_derived").to_string()
        } else {
            tr!("shell.model_remove_plain").to_string()
        };
        let uses = doc.refs().uses_of_model(&id).len();
        if uses > 0 {
            detail = format!("{detail} {}", tr_n!("shell.model_remove_uses", uses));
        }
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("shell.model_remove_title", name = name),
            detail,
            vec![
                (tr!("shell.remove"), ui::Kind::Danger),
                (tr!("shell.cancel"), ui::Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice != 0 {
                    return;
                }
                if let Some(doc) = this.doc_mut() {
                    doc.remove_model(&id);
                }
                this.say(
                    crate::workspace::said!(tr!("shell.model_removed", name = name)),
                    Tone::Ok,
                );
                this.after_switch(cx);
            },
        );
        self.ask(confirm, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use crate::shell::modal::tests::{settle, window};
    use gpui::TestAppContext;
    use std::sync::mpsc;
    use std::time::Duration;

    /// Ends the whole test process if `done` is not signalled in time, so a redraw loop fails the suite instead of hanging it.
    fn watchdog(name: &'static str) -> mpsc::Sender<()> {
        let (done, wait) = mpsc::channel();
        std::thread::spawn(move || {
            if let Err(mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(Duration::from_secs(60))
            {
                eprintln!("{name} did not finish in 60 s: the window keeps redrawing");
                std::process::exit(1);
            }
        });
        done
    }

    #[gpui::test]
    fn a_project_with_a_new_empty_model_settles_after_drawing_its_tabs(cx: &mut TestAppContext) {
        let done = watchdog("a_project_with_a_new_empty_model_settles_after_drawing_its_tabs");
        let (cx, workspace) = window(cx);
        workspace.update(cx, |this, cx| {
            this.open_blank(cardinal_core::DiagramKind::Logical, cx);
            this.add_model(cardinal_core::DiagramKind::Flowchart, cx);
        });
        settle(cx);
        let mut pending = usize::MAX;
        for _ in 0..8 {
            pending = cx.update(|window, cx| window.simulate_next_frame(cx));
            settle(cx);
            if pending == 0 {
                break;
            }
        }
        assert_eq!(pending, 0, "the window still asks for frames");
        assert!(!workspace.read_with(cx, |this, _| this.doc().unwrap().needs_fit));
        done.send(()).ok();
    }
}
