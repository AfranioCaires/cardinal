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
}
