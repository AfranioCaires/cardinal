//! Tracking a file that another program may rewrite while it is open.
//!
//! The app polls the file's [`Stamp`] and feeds it to [`DiskWatch::poll`]. The watch separates its own writes from
//! foreign ones (it remembers the stamp of the last write or read), waits for the file to stay still before asking
//! for a read, and [`decide`] says what to do with a change given the state of the tab. Nothing here touches the
//! file system or a clock, so every rule is testable.

/// How long a file must keep the same [`Stamp`] before a change counts as finished, so a write that goes through
/// a temporary file and a rename, or in several chunks, is read once and whole.
pub const QUIET_MS: u64 = 200;

/// Size and modification time of a file, enough to tell that its content changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub len: u64,
    /// Nanoseconds since the Unix epoch; `None` when the platform cannot say.
    pub modified_ns: Option<u128>,
}

/// What a poll found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poll {
    /// Nothing to do.
    Idle,
    /// The file changed and then stayed still for [`QUIET_MS`]: it is time to read it.
    Settled(Stamp),
    /// The file disappeared. Reported once per disappearance.
    Deleted,
}

/// What to do with a change on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Leave it for later: the tab is not in front, or nothing is stale.
    Wait,
    /// Replace the diagram with the file's content.
    Reload,
    /// The user has unsaved changes: combine the file with them instead of overwriting them.
    Merge,
}

/// Decides what a stale file means for a tab. Unsaved work is never replaced: it is merged with the file.
pub fn decide(stale: bool, active: bool, dirty: bool) -> Action {
    match (stale, active, dirty) {
        (false, _, _) | (true, false, _) => Action::Wait,
        (true, true, false) => Action::Reload,
        (true, true, true) => Action::Merge,
    }
}

/// The relation between one open document and its file on disk.
#[derive(Clone, Debug, Default)]
pub struct DiskWatch {
    /// Stamp of the file as the app last wrote or read it.
    known: Option<Stamp>,
    /// A stamp that differs from `known`, and the time (ms) it was first seen.
    pending: Option<(Stamp, u64)>,
    missing: bool,
    stale: bool,
}

impl DiskWatch {
    /// Records that the app itself wrote or read the file with `stamp`; clears every pending change.
    pub fn synced(&mut self, stamp: Option<Stamp>) {
        self.known = stamp;
        self.pending = None;
        self.missing = false;
        self.stale = false;
    }

    /// Whether the file changed on disk and the document does not show it yet.
    pub fn stale(&self) -> bool {
        self.stale
    }

    /// Whether `seen`, the file's stamp now, is the one the app last wrote or read: nothing foreign is waiting to be absorbed.
    pub fn knows(&self, seen: Option<Stamp>) -> bool {
        self.known == seen
    }

    /// Marks the file as changed and remembers `stamp`, so the same content is not reported again.
    pub fn settled(&mut self, stamp: Stamp) {
        self.known = Some(stamp);
        self.pending = None;
        self.stale = true;
    }

    /// Drops the pending change without touching the document: the user keeps their version, or the content was unreadable.
    pub fn dismiss(&mut self) {
        self.stale = false;
    }

    /// Compares what is on disk now (`seen`, `None` when absent) with what the app knows, at time `now_ms`.
    pub fn poll(&mut self, seen: Option<Stamp>, now_ms: u64) -> Poll {
        let Some(stamp) = seen else {
            self.pending = None;
            if self.known.is_some() && !self.missing {
                self.missing = true;
                return Poll::Deleted;
            }
            return Poll::Idle;
        };
        let Some(known) = self.known else {
            self.known = Some(stamp);
            return Poll::Idle;
        };
        if known == stamp && !self.missing {
            self.pending = None;
            return Poll::Idle;
        }
        match self.pending {
            Some((first, since)) if first == stamp => {
                if now_ms.saturating_sub(since) >= QUIET_MS {
                    self.missing = false;
                    Poll::Settled(stamp)
                } else {
                    Poll::Idle
                }
            }
            _ => {
                self.pending = Some((stamp, now_ms));
                Poll::Idle
            }
        }
    }
}

/// How long a document must go without edits before they are written to its file.
pub const WRITE_BACK_MS: u64 = 800;

/// Debounce for writing a document's edits back to its file.
///
/// The caller asks [`WriteBack::due`] on every tick with the document's revision; a write is due once the revision
/// has stayed the same for [`WRITE_BACK_MS`], or at once when forced (the window lost focus).
#[derive(Clone, Debug, Default)]
pub struct WriteBack {
    /// The revision last seen and the time (ms) it was first seen.
    seen: Option<(u64, u64)>,
    /// The revision last handed to the writer, whether or not the write worked, so a failure is not retried in a loop.
    attempted: Option<u64>,
}

impl WriteBack {
    /// Whether the document at `rev` should be written now.
    pub fn due(&mut self, rev: u64, dirty: bool, now_ms: u64, force: bool) -> bool {
        if !dirty || self.attempted == Some(rev) {
            self.seen = None;
            return false;
        }
        let since = match self.seen {
            Some((seen, since)) if seen == rev => since,
            _ => {
                self.seen = Some((rev, now_ms));
                now_ms
            }
        };
        force || now_ms.saturating_sub(since) >= WRITE_BACK_MS
    }

    /// Records that revision `rev` was handed to the writer.
    pub fn attempted(&mut self, rev: u64) {
        self.attempted = Some(rev);
        self.seen = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(len: u64, ns: u128) -> Stamp {
        Stamp {
            len,
            modified_ns: Some(ns),
        }
    }

    fn synced(len: u64, ns: u128) -> DiskWatch {
        let mut watch = DiskWatch::default();
        watch.synced(Some(stamp(len, ns)));
        watch
    }

    #[test]
    fn own_write_is_ignored() {
        let mut watch = synced(10, 1);
        watch.synced(Some(stamp(20, 2)));
        assert_eq!(watch.poll(Some(stamp(20, 2)), 0), Poll::Idle);
        assert_eq!(watch.poll(Some(stamp(20, 2)), 1000), Poll::Idle);
        assert!(!watch.stale());
    }

    #[test]
    fn foreign_write_settles_after_quiet_interval() {
        let mut watch = synced(10, 1);
        let changed = Some(stamp(12, 5));
        assert_eq!(watch.poll(changed, 1000), Poll::Idle);
        assert_eq!(watch.poll(changed, 1000 + QUIET_MS - 1), Poll::Idle);
        assert_eq!(
            watch.poll(changed, 1000 + QUIET_MS),
            Poll::Settled(stamp(12, 5))
        );
    }

    #[test]
    fn a_file_still_changing_restarts_the_wait() {
        let mut watch = synced(10, 1);
        assert_eq!(watch.poll(Some(stamp(11, 2)), 0), Poll::Idle);
        assert_eq!(watch.poll(Some(stamp(15, 3)), 150), Poll::Idle);
        assert_eq!(watch.poll(Some(stamp(15, 3)), 300), Poll::Idle);
        assert_eq!(
            watch.poll(Some(stamp(15, 3)), 350),
            Poll::Settled(stamp(15, 3))
        );
    }

    #[test]
    fn settled_change_is_reported_once() {
        let mut watch = synced(10, 1);
        let changed = Some(stamp(12, 5));
        watch.poll(changed, 0);
        let Poll::Settled(found) = watch.poll(changed, QUIET_MS) else {
            panic!("expected a settled change");
        };
        watch.settled(found);
        assert!(watch.stale());
        assert_eq!(watch.poll(changed, 5 * QUIET_MS), Poll::Idle);
    }

    #[test]
    fn atomic_replace_through_a_missing_gap_is_a_change() {
        let mut watch = synced(10, 1);
        assert_eq!(watch.poll(None, 0), Poll::Deleted);
        assert_eq!(watch.poll(None, 50), Poll::Idle);
        assert_eq!(watch.poll(Some(stamp(30, 9)), 100), Poll::Idle);
        assert_eq!(
            watch.poll(Some(stamp(30, 9)), 100 + QUIET_MS),
            Poll::Settled(stamp(30, 9))
        );
    }

    #[test]
    fn deletion_is_reported_once_and_recovery_with_same_stamp_reloads() {
        let mut watch = synced(10, 1);
        assert_eq!(watch.poll(None, 0), Poll::Deleted);
        assert_eq!(watch.poll(None, 300), Poll::Idle);
        assert_eq!(watch.poll(Some(stamp(10, 1)), 400), Poll::Idle);
        assert_eq!(
            watch.poll(Some(stamp(10, 1)), 400 + QUIET_MS),
            Poll::Settled(stamp(10, 1))
        );
    }

    #[test]
    fn saving_again_after_deletion_clears_it() {
        let mut watch = synced(10, 1);
        watch.poll(None, 0);
        watch.synced(Some(stamp(10, 2)));
        assert_eq!(watch.poll(Some(stamp(10, 2)), 500), Poll::Idle);
        assert_eq!(watch.poll(None, 600), Poll::Deleted);
    }

    #[test]
    fn unknown_file_adopts_the_first_stamp() {
        let mut watch = DiskWatch::default();
        assert_eq!(watch.poll(Some(stamp(1, 1)), 0), Poll::Idle);
        assert_eq!(watch.poll(Some(stamp(1, 1)), 1000), Poll::Idle);
        assert_eq!(watch.poll(None, 1100), Poll::Deleted);
    }

    #[test]
    fn dismiss_clears_staleness_until_the_next_change() {
        let mut watch = synced(10, 1);
        watch.settled(stamp(12, 5));
        watch.dismiss();
        assert!(!watch.stale());
        assert_eq!(watch.poll(Some(stamp(12, 5)), 10_000), Poll::Idle);
        watch.poll(Some(stamp(13, 6)), 10_100);
        assert_eq!(
            watch.poll(Some(stamp(13, 6)), 10_100 + QUIET_MS),
            Poll::Settled(stamp(13, 6))
        );
    }

    #[test]
    fn decision_table() {
        assert_eq!(decide(false, true, false), Action::Wait);
        assert_eq!(decide(false, true, true), Action::Wait);
        assert_eq!(decide(true, false, false), Action::Wait);
        assert_eq!(decide(true, false, true), Action::Wait);
        assert_eq!(decide(true, true, false), Action::Reload);
        assert_eq!(decide(true, true, true), Action::Merge);
    }

    #[test]
    fn write_back_waits_for_a_quiet_interval() {
        let mut write = WriteBack::default();
        assert!(!write.due(1, true, 0, false));
        assert!(!write.due(1, true, WRITE_BACK_MS - 1, false));
        assert!(write.due(1, true, WRITE_BACK_MS, false));
    }

    #[test]
    fn write_back_restarts_on_every_edit() {
        let mut write = WriteBack::default();
        assert!(!write.due(1, true, 0, false));
        assert!(!write.due(2, true, 500, false));
        assert!(!write.due(2, true, 500 + WRITE_BACK_MS - 1, false));
        assert!(write.due(2, true, 500 + WRITE_BACK_MS, false));
    }

    #[test]
    fn write_back_is_immediate_when_forced() {
        let mut write = WriteBack::default();
        assert!(write.due(1, true, 0, true));
    }

    #[test]
    fn write_back_skips_a_clean_document() {
        let mut write = WriteBack::default();
        assert!(!write.due(1, false, 0, true));
        assert!(!write.due(1, false, WRITE_BACK_MS, false));
    }

    #[test]
    fn write_back_does_not_retry_a_revision_it_already_tried() {
        let mut write = WriteBack::default();
        assert!(write.due(3, true, 0, true));
        write.attempted(3);
        assert!(!write.due(3, true, 10 * WRITE_BACK_MS, true));
        assert!(write.due(4, true, 10 * WRITE_BACK_MS, true));
    }

    #[test]
    fn a_foreign_write_is_not_known_until_absorbed() {
        let mut watch = synced(10, 1);
        assert!(watch.knows(Some(stamp(10, 1))));
        assert!(!watch.knows(Some(stamp(12, 5))));
        watch.synced(Some(stamp(12, 5)));
        assert!(watch.knows(Some(stamp(12, 5))));
    }
}
