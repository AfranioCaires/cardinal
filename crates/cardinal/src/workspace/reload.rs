//! Keeping open tabs in step with their files when another program rewrites them.
//!
//! A timer calls [`Workspace::watch_tick`], which stats the file of every tab and feeds the result to the document's
//! [`DiskWatch`](cardinal_core::disk::DiskWatch). The active tab without unsaved changes reloads on its own, a tab in
//! the background is only marked and reloads when it comes to the front, and a tab with unsaved changes merges the
//! file into them element by element ([`cardinal_core::merge`]); what both sides changed differently stays as the
//! user's and is offered through the banner in the status bar. Polling a handful of files every 250 ms costs a few `stat` calls and needs
//! no dependency or platform backend.
use super::*;
use cardinal_core::disk::{decide, Action, Poll};
use cardinal_i18n::tr;
use std::sync::OnceLock;

use crate::io;

/// How often the files of the open tabs are checked.
pub(super) const TICK: Duration = Duration::from_millis(250);

fn now_ms() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

impl Workspace {
    /// Checks every tab's file once and reacts to what changed. Does nothing mid-gesture.
    pub(super) fn watch_tick(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.drag, Drag::None) {
            return;
        }
        let now = now_ms();
        let active_id = self.doc().map(|d| d.id);
        let mut deleted = Vec::new();
        let mut settled = Vec::new();
        for doc in &mut self.docs {
            let Some(path) = doc.path.clone() else {
                continue;
            };
            // Our own write is replacing the file: its new stamp is not a foreign change.
            if self.saving.get(&doc.id).is_some_and(|slot| !slot.is_idle()) {
                continue;
            }
            match doc.disk.poll(io::stamp(&path), now) {
                Poll::Idle => {}
                Poll::Deleted => deleted.push(doc.title()),
                Poll::Settled(stamp) => {
                    doc.disk.settled(stamp);
                    settled.push(doc.id);
                }
            }
        }
        if let Some(name) = deleted.into_iter().next() {
            self.say(
                crate::workspace::said!(tr!("workspace.file_deleted", name = name)),
                Tone::Error,
            );
            cx.notify();
        }
        if settled.iter().any(|id| Some(*id) == active_id) {
            self.react_to_stale(true, cx);
        }
        self.write_back_tick(false, cx);
    }

    /// Writes the edits of every `.cardinal` tab to its file once they have settled, or at once when `force`.
    ///
    /// The write is the app's own: [`io::write_back`] records the new stamp, so the next poll sees nothing foreign and no
    /// reload follows. A file that another program changed and the tab has not absorbed yet is left alone.
    pub(super) fn write_back_tick(&mut self, force: bool, cx: &mut Context<Self>) {
        for (id, path) in self.due_write_backs(force) {
            self.write_back_in_background(id, path, cx);
        }
    }

    /// The `.cardinal` tabs whose edits are due to be written to their file, as document id and path.
    fn due_write_backs(&mut self, force: bool) -> Vec<(u64, std::path::PathBuf)> {
        if self.settings.write_back_off {
            return Vec::new();
        }
        let now = now_ms();
        let mut due = Vec::new();
        for doc in &mut self.docs {
            let Some(path) = doc.path.clone() else {
                continue;
            };
            let is_cardinal = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case(cardinal_core::format::EXTENSION));
            if !is_cardinal || doc.conflicts.is_some() || doc.disk.stale() {
                continue;
            }
            if self.saving.get(&doc.id).is_some_and(|slot| !slot.is_idle()) {
                continue;
            }
            if !doc.write_back.due(doc.rev, doc.dirty, now, force) {
                continue;
            }
            if !doc.disk.knows(io::stamp(&path)) {
                continue;
            }
            due.push((doc.id, path));
        }
        due
    }

    /// Writes the due edits at once, on this thread, and returns the first error, translated. For quitting, when
    /// nothing is left to run a background write.
    pub(super) fn write_back_docs(&mut self, force: bool) -> Option<String> {
        let mut failure = None;
        for (id, path) in self.due_write_backs(force) {
            let Some(doc) = self.docs.iter_mut().find(|doc| doc.id == id) else {
                continue;
            };
            let rev = doc.rev;
            match io::write_back(doc, &path) {
                Ok(true) => doc.write_back.attempted(rev),
                // A foreign change landed during the write; the poll merges it and the edits are retried.
                Ok(false) => {}
                Err(error) => {
                    doc.write_back.attempted(rev);
                    failure.get_or_insert_with(|| format!("{error:#}"));
                }
            }
        }
        failure
    }

    /// Acts on the active tab's stale file: reloads it when it is clean, and otherwise merges it with the unsaved edits.
    ///
    /// `quiet` keeps an unreadable file silent, which is how a write still in progress looks; the next change retries.
    pub(crate) fn react_to_stale(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        match decide(doc.disk.stale(), true, doc.dirty) {
            Action::Wait => {}
            Action::Reload => self.reload_from_disk(quiet, cx),
            Action::Merge => self.merge_from_disk(quiet, cx),
        }
    }

    /// Replaces the active document with its file's content as one undo step. Shows the error unless `quiet`.
    pub(crate) fn reload_from_disk(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(path) = doc.path.clone() else { return };
        let stamp = io::stamp(&path);
        match io::read_project(&path) {
            Ok(project) => {
                let name = doc.title();
                let mut changed = false;
                if let Some(doc) = self.doc_mut() {
                    changed = doc.dirty || doc.project() != project;
                    if changed {
                        doc.reload(tr!("workspace.reload_step"), project);
                    }
                    doc.disk.synced(stamp);
                }
                if changed {
                    self.inspector.invalidate();
                    self.say(
                        crate::workspace::said!(tr!("workspace.reloaded", name = name)),
                        Tone::Info,
                    );
                }
            }
            Err(error) => {
                if let Some(doc) = self.doc_mut() {
                    doc.disk.dismiss();
                }
                if !quiet {
                    self.say(format!("{error:#}"), Tone::Error);
                }
            }
        }
        cx.notify();
    }

    /// Merges the active document's file into its unsaved edits as one undo step. Shows the error unless `quiet`.
    ///
    /// Without conflicts a short notice says so; with them the status bar banner takes over.
    pub(crate) fn merge_from_disk(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(path) = doc.path.clone() else { return };
        let stamp = io::stamp(&path);
        match io::read_project(&path) {
            Ok(project) => {
                let mut outcome = None;
                let mut failure = None;
                if let Some(doc) = self.doc_mut() {
                    if doc.project_ref() != &project || doc.dirty {
                        match doc.merge_disk(tr!("workspace.merge_step"), project) {
                            Ok(()) => {
                                outcome = Some(doc.conflicts.as_ref().map_or(0, |c| c.count));
                            }
                            Err(error) => failure = Some(error),
                        }
                    }
                    if failure.is_none() {
                        doc.disk.synced(stamp);
                    }
                }
                if let Some(error) = failure {
                    self.say(
                        crate::workspace::said!(tr!("workspace.merge_failed", error = error)),
                        Tone::Error,
                    );
                }
                if let Some(count) = outcome {
                    self.inspector.invalidate();
                    if count == 0 {
                        self.say(crate::workspace::said!(tr!("workspace.merged")), Tone::Info);
                    }
                }
            }
            Err(error) => {
                if let Some(doc) = self.doc_mut() {
                    doc.disk.dismiss();
                }
                if !quiet {
                    self.say(format!("{error:#}"), Tone::Error);
                }
            }
        }
        cx.notify();
    }

    /// Takes the file's values in the conflicts of the last merge, as one undo step.
    pub(crate) fn use_disk_side(&mut self, cx: &mut Context<Self>) {
        let failure = self
            .doc_mut()
            .and_then(|doc| doc.take_disk_side(tr!("workspace.use_disk_step")).err());
        if let Some(error) = failure {
            self.say(
                crate::workspace::said!(tr!("workspace.merge_failed", error = error)),
                Tone::Error,
            );
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Selects the elements in conflict with the file.
    pub(crate) fn show_conflicts(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.select_conflicts();
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Keeps the user's values in the conflicts and closes the banner.
    pub(crate) fn keep_mine(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.conflicts = None;
        }
        cx.notify();
    }
}
