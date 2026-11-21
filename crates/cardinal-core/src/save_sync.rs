//! The save protocol between the embedded editor and its host page, without the browser.
//!
//! The editor keeps one [`SaveSync`] per open file. It records which revision of the file the document is based on,
//! the one save that may be in flight, and whether the host refused a save. The decisions the web build makes on every
//! message and tick live here so they are testable natively; the glue only carries the payload (`T`, the project
//! that was sent) and acts on the answers.
//!
//! Rules of the protocol, which the host relies on:
//! - At most one `save` is in flight. The next waits for `saved` or `save-rejected`.
//! - `external-change` for the revision the document is already based on is an echo (the host's report of the
//!   editor's own save, or a repeat) and changes nothing.
//! - An `external-change` whose content cannot be merged is reported with an `error` and the editor stops saving
//!   until the next `external-change`; the document is not replaced.
//! - A `save-rejected` that names the revision the document is already based on is stale: the change it complains
//!   about was absorbed meanwhile, so the save is simply sent again.
//! - `load` replaces the document; edits not yet saved are lost, and the editor says so with an `error`.

/// What to do with an `external-change` message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum External {
    /// The document is already based on this revision: do nothing.
    Ignore,
    /// Merge or reload the file's content into the document.
    Apply,
}

/// The save in flight, with the data the caller needs when the host answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InFlight<T> {
    /// Revision of the document when the save was sent, to tell whether it was edited since.
    pub doc_rev: u64,
    pub payload: T,
}

/// Where the save conversation with the host stands.
#[derive(Clone, Debug)]
pub struct SaveSync<T> {
    base_rev: String,
    in_flight: Option<InFlight<T>>,
    /// The host refused a save: nothing is sent until the `external-change` that explains it arrives.
    rejected: bool,
    /// The revision the document was based on before the last `external-change` was applied.
    previous_rev: String,
}

impl<T> Default for SaveSync<T> {
    fn default() -> Self {
        Self::new(String::new())
    }
}

impl<T> SaveSync<T> {
    /// A fresh conversation for a file the host just loaded at `rev`.
    pub fn new(rev: String) -> Self {
        Self {
            base_rev: rev,
            in_flight: None,
            rejected: false,
            previous_rev: String::new(),
        }
    }

    /// Revision of the file the document is based on, as the host named it; goes in every `save`.
    pub fn base_rev(&self) -> &str {
        &self.base_rev
    }

    /// Whether a save may go out now: none is in flight, none was refused, and the document has been still long
    /// enough (`wanted`).
    pub fn may_send(&self, wanted: bool) -> bool {
        wanted && self.in_flight.is_none() && !self.rejected
    }

    /// Records that a save of the document at `doc_rev` went out carrying `payload`.
    pub fn sent(&mut self, doc_rev: u64, payload: T) {
        self.in_flight = Some(InFlight { doc_rev, payload });
    }

    /// The host wrote the save: the file is now at `rev`. Returns the save that was in flight, or `None` when the
    /// answer has no save to belong to.
    pub fn saved(&mut self, rev: String) -> Option<InFlight<T>> {
        let saved = self.in_flight.take()?;
        self.base_rev = rev;
        Some(saved)
    }

    /// The host refused the save because the file is no longer at the revision sent. `current_rev` is where the file
    /// stands. Returns whether the refusal is stale and the save can go out again.
    pub fn save_rejected(&mut self, current_rev: &str) -> bool {
        self.in_flight = None;
        let stale = current_rev == self.base_rev;
        self.rejected = !stale;
        stale
    }

    /// Another writer changed the file, which is now at `rev`.
    ///
    /// A save in flight stays: the host still answers it. A refusal is lifted because the change that caused it is
    /// being absorbed.
    pub fn external_change(&mut self, rev: String) -> External {
        if rev == self.base_rev {
            return External::Ignore;
        }
        self.previous_rev = std::mem::replace(&mut self.base_rev, rev);
        self.rejected = false;
        External::Apply
    }

    /// The content of the last `external-change` could not be merged into the document, so the document is still
    /// based on the revision before it. Saving over the file would lose that change: nothing is sent until the
    /// host reports another change, which is applied again even if it names the same revision.
    pub fn external_change_failed(&mut self) {
        self.base_rev = std::mem::take(&mut self.previous_rev);
        self.rejected = true;
    }

    /// The host loads another file over this one. Returns whether a save was in flight and is now abandoned.
    pub fn abandons_save(&self) -> bool {
        self.in_flight.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sync() -> SaveSync<&'static str> {
        SaveSync::new("r1".into())
    }

    #[test]
    fn only_one_save_is_in_flight() {
        let mut sync = sync();
        assert!(sync.may_send(true));
        sync.sent(3, "p");
        assert!(!sync.may_send(true));
        assert!(sync.saved("r2".into()).is_some());
        assert!(sync.may_send(true));
    }

    #[test]
    fn a_save_waits_for_the_document_to_be_still() {
        assert!(!sync().may_send(false));
    }

    #[test]
    fn saved_moves_the_base_and_returns_the_payload() {
        let mut sync = sync();
        sync.sent(3, "p");
        let saved = sync.saved("r2".into()).unwrap();
        assert_eq!(
            saved,
            InFlight {
                doc_rev: 3,
                payload: "p"
            }
        );
        assert_eq!(sync.base_rev(), "r2");
    }

    #[test]
    fn a_saved_without_a_save_changes_nothing() {
        let mut sync = sync();
        assert!(sync.saved("r2".into()).is_none());
        assert_eq!(sync.base_rev(), "r1");
    }

    #[test]
    fn a_refused_save_blocks_sending_until_the_change_arrives() {
        let mut sync = sync();
        sync.sent(3, "p");
        assert!(!sync.save_rejected("r2"));
        assert!(!sync.may_send(true));
        assert_eq!(sync.external_change("r2".into()), External::Apply);
        assert!(sync.may_send(true));
        assert_eq!(sync.base_rev(), "r2");
    }

    #[test]
    fn a_change_that_could_not_be_merged_blocks_saving_and_is_applied_again() {
        let mut sync = sync();
        assert_eq!(sync.external_change("r2".into()), External::Apply);
        sync.external_change_failed();
        assert_eq!(sync.base_rev(), "r1");
        assert!(!sync.may_send(true));
        assert_eq!(sync.external_change("r2".into()), External::Apply);
        assert!(sync.may_send(true));
        assert_eq!(sync.base_rev(), "r2");
    }

    #[test]
    fn a_refusal_for_the_revision_already_absorbed_sends_again() {
        let mut sync = sync();
        sync.sent(3, "p");
        assert_eq!(sync.external_change("r2".into()), External::Apply);
        assert!(sync.save_rejected("r2"));
        assert!(sync.may_send(true));
    }

    #[test]
    fn an_external_change_does_not_drop_the_save_in_flight() {
        let mut sync = sync();
        sync.sent(3, "p");
        assert_eq!(sync.external_change("r2".into()), External::Apply);
        assert!(!sync.may_send(true));
        let saved = sync.saved("r3".into());
        assert_eq!(saved.map(|s| s.payload), Some("p"));
        assert_eq!(sync.base_rev(), "r3");
    }

    #[test]
    fn an_echo_of_the_current_revision_is_ignored() {
        let mut sync = sync();
        sync.sent(3, "p");
        sync.saved("r2".into());
        assert_eq!(sync.external_change("r2".into()), External::Ignore);
        assert_eq!(sync.base_rev(), "r2");
    }

    #[test]
    fn an_ignored_echo_does_not_lift_a_refusal() {
        let mut sync = sync();
        sync.sent(3, "p");
        sync.save_rejected("r9");
        assert_eq!(sync.external_change("r1".into()), External::Ignore);
        assert!(!sync.may_send(true));
    }

    #[test]
    fn loading_abandons_only_a_save_in_flight() {
        let mut sync = sync();
        assert!(!sync.abandons_save());
        sync.sent(3, "p");
        assert!(sync.abandons_save());
    }
}
