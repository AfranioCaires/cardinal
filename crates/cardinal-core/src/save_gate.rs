//! Which writes of one document's file may run: one at a time, the rest coalesced.
//!
//! A save is snapshotted at some revision of the document, written elsewhere, and finished later. [`SaveGate`] holds
//! the decisions around that: a request while a write runs is remembered instead of started, and a finished write
//! only makes the document clean when the document is still at the revision that was written.

/// What to do with a request to write the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Nothing was running: snapshot the document and start writing.
    Start,
    /// A write is running; one more runs when it finishes.
    Queued,
}

/// What a finished write means for the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    /// The write worked and the document has not changed since it was snapshotted, so it may be marked clean.
    pub clean: bool,
    /// A request arrived while the write ran: start another one now.
    pub rerun: bool,
}

/// The write of one document's file in flight, if any.
#[derive(Clone, Debug, Default)]
pub struct SaveGate {
    /// Revision of the document that the running write was snapshotted at.
    running: Option<u64>,
    pending: bool,
}

impl SaveGate {
    /// Whether no write is running.
    pub fn is_idle(&self) -> bool {
        self.running.is_none()
    }

    /// Asks to write the document, which is at revision `rev` now.
    pub fn request(&mut self, rev: u64) -> Request {
        if self.running.is_some() {
            self.pending = true;
            return Request::Queued;
        }
        self.running = Some(rev);
        Request::Start
    }

    /// The running write ended with `ok`, and the document is at revision `current_rev` now (`None` when it is
    /// gone).
    pub fn finish(&mut self, current_rev: Option<u64>, ok: bool) -> Finished {
        let snapshotted = self.running.take();
        Finished {
            clean: ok && snapshotted.is_some() && snapshotted == current_rev,
            rerun: std::mem::take(&mut self.pending),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_write_runs_and_the_rest_coalesce() {
        let mut gate = SaveGate::default();
        assert_eq!(gate.request(1), Request::Start);
        assert_eq!(gate.request(2), Request::Queued);
        assert_eq!(gate.request(3), Request::Queued);
        assert!(!gate.is_idle());
        let finished = gate.finish(Some(3), true);
        assert!(finished.rerun);
        assert!(gate.is_idle());
        assert_eq!(gate.request(3), Request::Start);
        assert!(!gate.finish(Some(3), true).rerun);
    }

    #[test]
    fn a_document_edited_during_the_write_stays_dirty() {
        let mut gate = SaveGate::default();
        gate.request(5);
        assert!(!gate.finish(Some(6), true).clean);
    }

    #[test]
    fn an_unchanged_document_becomes_clean() {
        let mut gate = SaveGate::default();
        gate.request(5);
        assert!(gate.finish(Some(5), true).clean);
    }

    #[test]
    fn a_failed_or_orphaned_write_never_cleans() {
        let mut gate = SaveGate::default();
        gate.request(5);
        assert!(!gate.finish(Some(5), false).clean);
        gate.request(5);
        assert!(!gate.finish(None, true).clean);
    }
}
