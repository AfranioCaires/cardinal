//! Writing documents to their files and to the autosave area off the UI thread.
//!
//! The UI thread only snapshots the document ([`io::SaveJob`], [`io::AutosaveJob`]); serializing and writing run in
//! `background_spawn`. Per document, one file write runs at a time ([`SaveGate`]): a request that arrives meanwhile
//! is coalesced into one more write after it. A finished write marks the document clean only if it was not edited
//! since the snapshot. Quitting waits for the writes in flight ([`Flight::wait`]) and applies their results.

use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cardinal_core::save_gate::{Request, SaveGate};
use cardinal_i18n::tr;
use gpui::Context;

use super::*;
use crate::io;

/// How long quitting waits for the writes in flight before giving up on them.
const QUIT_WAIT: Duration = Duration::from_secs(10);

/// Runs once a save succeeded and the document has not changed since.
pub(crate) type After = Box<dyn FnOnce(&mut Workspace, &mut Context<Workspace>)>;

/// The writes of one document's file.
#[derive(Default)]
pub(crate) struct SaveSlot {
    gate: SaveGate,
    /// Where the coalesced write goes, when it was asked for with another path than the document's own.
    pending_path: Option<PathBuf>,
    /// Waiting for the write that has not started.
    queued: Vec<After>,
    /// Waiting for the write that is running.
    running: Vec<After>,
}

impl SaveSlot {
    pub(crate) fn is_idle(&self) -> bool {
        self.gate.is_idle()
    }
}

enum Done {
    File(io::Saved),
    Autosave { id: u64 },
}

#[derive(Default)]
struct FlightState {
    count: usize,
    done: Vec<Done>,
}

/// The background writes in flight and the results nobody applied yet.
#[derive(Default)]
pub(crate) struct Flight {
    state: Mutex<FlightState>,
    idle: Condvar,
}

impl Flight {
    fn lock(&self) -> MutexGuard<'_, FlightState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self) {
        self.lock().count += 1;
    }

    fn finish(&self, done: Done) {
        let mut state = self.lock();
        state.done.push(done);
        state.count = state.count.saturating_sub(1);
        self.idle.notify_all();
    }

    fn take(&self) -> Vec<Done> {
        std::mem::take(&mut self.lock().done)
    }

    /// Blocks until no write is in flight, or [`QUIT_WAIT`] has passed.
    fn wait(&self) {
        let state = self.lock();
        drop(
            self.idle
                .wait_timeout_while(state, QUIT_WAIT, |state| state.count > 0)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

impl Workspace {
    /// Writes document `id` to `path`, then runs `after` if that worked and the document was not edited meanwhile.
    pub(crate) fn save_to(
        &mut self,
        id: u64,
        path: PathBuf,
        after: Option<After>,
        cx: &mut Context<Self>,
    ) {
        let Some(rev) = self.docs.iter().find(|d| d.id == id).map(|d| d.rev) else {
            return;
        };
        let slot = self.saving.entry(id).or_default();
        slot.queued.extend(after);
        match slot.gate.request(rev) {
            Request::Queued => slot.pending_path = Some(path),
            Request::Start => self.spawn_save(id, path, false, cx),
        }
    }

    /// Writes the edits of document `id` to its own file unless a write is already running.
    pub(super) fn write_back_in_background(
        &mut self,
        id: u64,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let Some(rev) = self.docs.iter().find(|d| d.id == id).map(|d| d.rev) else {
            return;
        };
        let slot = self.saving.entry(id).or_default();
        // While a write runs, the edits stay due and the next tick finds them again.
        if slot.is_idle() && slot.gate.request(rev) == Request::Start {
            self.spawn_save(id, path, true, cx);
        }
    }

    fn spawn_save(&mut self, id: u64, path: PathBuf, guarded: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.docs.iter().find(|d| d.id == id) else {
            self.saving.remove(&id);
            return;
        };
        let job = io::SaveJob::new(doc, &path, guarded);
        if let Some(slot) = self.saving.get_mut(&id) {
            slot.running = std::mem::take(&mut slot.queued);
        }
        let flight = self.flight.clone();
        flight.begin();
        let task = cx.background_spawn(async move {
            let saved = job.run();
            flight.finish(Done::File(saved));
        });
        cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.apply_finished(cx))
        })
        .detach_and_log_err(cx);
    }

    /// Autosaves every document modified since its last autosave, without blocking the UI thread.
    pub(super) fn autosave_in_background(&mut self, cx: &mut Context<Self>) -> bool {
        let mut any = false;
        for doc in &mut self.docs {
            if !doc.dirty || doc.rev == doc.autosaved_rev || !self.autosaving.insert(doc.id) {
                continue;
            }
            doc.autosaved_rev = doc.rev;
            any = true;
            let id = doc.id;
            crate::crash::keep(doc);
            let job = io::AutosaveJob::new(doc);
            let flight = self.flight.clone();
            flight.begin();
            let task = cx.background_spawn(async move {
                job.run();
                flight.finish(Done::Autosave { id });
            });
            cx.spawn(async move |this, cx| {
                task.await;
                this.update(cx, |this, cx| this.apply_finished(cx))
            })
            .detach_and_log_err(cx);
        }
        any
    }

    /// Applies the results of the writes that ended, and starts the writes that were waiting for them.
    fn apply_finished(&mut self, cx: &mut Context<Self>) {
        for done in self.flight.take() {
            match done {
                Done::Autosave { id } => self.autosave_finished(id),
                Done::File(saved) => self.save_finished(saved, cx),
            }
        }
        cx.notify();
    }

    fn autosave_finished(&mut self, id: u64) {
        self.autosaving.remove(&id);
        // A save or a close that ran meanwhile deleted the autosave, which this write would bring back.
        if !self.docs.iter().any(|doc| doc.id == id && doc.dirty) {
            io::clear_autosave(id);
        }
    }

    fn save_finished(&mut self, saved: io::Saved, cx: &mut Context<Self>) {
        let id = saved.id;
        let rev = saved.rev;
        let path = saved.path.clone();
        let guarded = saved.guarded;
        let error = saved.result.as_ref().err().map(|e| format!("{e:#}"));
        let left_out = saved.left_out();
        let skipped = matches!(saved.result, Ok(io::Replaced::Skipped));
        let current_rev = self.docs.iter().find(|d| d.id == id).map(|d| d.rev);
        let kind = self
            .docs
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.diagram.kind);
        let written = self
            .docs
            .iter_mut()
            .find(|d| d.id == id)
            .is_some_and(|doc| {
                if guarded && !skipped {
                    doc.write_back.attempted(rev);
                }
                saved.apply(doc)
            });
        let Some(slot) = self.saving.get_mut(&id) else {
            return;
        };
        let finished = slot.gate.finish(current_rev, written);
        let mut running = std::mem::take(&mut slot.running);
        let mut rerun = finished.rerun;
        let mut after_ready = Vec::new();
        if written && finished.clean {
            after_ready = running;
        } else if written && !running.is_empty() {
            // Edited since the snapshot: whoever waits for a saved document waits for the next write.
            slot.queued.append(&mut running);
            rerun = true;
        }
        let next_path = slot.pending_path.take();
        let idle = !rerun && slot.queued.is_empty();
        if idle {
            self.saving.remove(&id);
        }
        if let Some(error) = error {
            self.fail(
                crate::workspace::said!(tr!("workspace.save_failed", error = error)),
                Some(path.clone()),
            );
        } else if written && !guarded {
            if let Some(kind) = kind {
                self.settings.push_recent(&path, false, kind);
            }
            let written_to = path.clone();
            match left_out {
                Some(message) => self.say_written(written_to, message, Tone::Info),
                None => self.say_written(
                    written_to,
                    crate::workspace::said!(tr!("workspace.saved_to", path = path.display())),
                    Tone::Ok,
                ),
            }
        }
        for after in after_ready {
            after(self, cx);
        }
        if rerun {
            let path = next_path.or_else(|| {
                self.docs
                    .iter()
                    .find(|d| d.id == id)
                    .and_then(|d| d.path.clone())
            });
            match path {
                Some(path) => self.save_to(id, path, None, cx),
                None => {
                    self.saving.remove(&id);
                }
            }
        }
    }

    /// Waits for the writes in flight and records their results, so quitting neither loses nor repeats them.
    pub(crate) fn settle_saves(&mut self) {
        self.flight.wait();
        for done in self.flight.take() {
            match done {
                Done::Autosave { id } => self.autosave_finished(id),
                Done::File(saved) => {
                    if let Some(doc) = self.docs.iter_mut().find(|d| d.id == saved.id) {
                        saved.apply(doc);
                    }
                }
            }
        }
        self.saving.clear();
    }
}
