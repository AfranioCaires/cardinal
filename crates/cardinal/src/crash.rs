//! Crash reports. On the desktop a panic hook writes what happened to `crashes/` in the data folder and marks the
//! report as pending; the next launch takes it and the first window shows it.
//!
//! The hook also saves unsaved work: it writes every open document with unsaved changes as an autosave, which the
//! start screen offers to recover. It cannot reach the windows, so it writes from copies kept here as the documents
//! change, at most [`SNAPSHOT_EVERY`] old. It only tries their lock, since the panic may have happened under it.

#[cfg(not(target_family = "wasm"))]
use std::collections::BTreeMap;
#[cfg(not(target_family = "wasm"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
#[cfg(not(target_family = "wasm"))]
use std::sync::{PoisonError, TryLockError};
#[cfg(not(target_family = "wasm"))]
use std::time::{Duration, Instant};

#[cfg(not(target_family = "wasm"))]
use crate::doc::Document;
#[cfg(not(target_family = "wasm"))]
use crate::io::AutosaveJob;

/// A crash the previous run left behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The report's file.
    pub path: PathBuf,
    /// The panic message and where it happened.
    pub summary: String,
    /// The whole report, as copied.
    pub details: String,
}

/// The folder of the reports, under the data folder.
#[cfg(not(target_family = "wasm"))]
const DIR: &str = "crashes";
/// The file in [`DIR`] that names the report the next launch shows.
#[cfg(not(target_family = "wasm"))]
const PENDING: &str = "pending";

/// The report taken at launch, waiting for the first window.
static WAITING: Mutex<Option<Report>> = Mutex::new(None);

/// How often at most an edited document is copied again, which clones its whole project.
#[cfg(not(target_family = "wasm"))]
pub const SNAPSHOT_EVERY: Duration = Duration::from_secs(1);

#[cfg(not(target_family = "wasm"))]
struct Snapshot {
    rev: u64,
    taken: Instant,
    job: AutosaveJob,
}

/// The copies of the documents with unsaved changes, by document id.
#[cfg(not(target_family = "wasm"))]
struct Snapshots(Mutex<BTreeMap<u64, Snapshot>>);

#[cfg(not(target_family = "wasm"))]
static SNAPSHOTS: Snapshots = Snapshots::new();

#[cfg(not(target_family = "wasm"))]
impl Snapshots {
    const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<u64, Snapshot>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether revision `rev` of document `id` should be copied at `now`.
    fn due(&self, id: u64, rev: u64, now: Instant) -> bool {
        self.lock().get(&id).is_none_or(|kept| {
            kept.rev != rev && now.saturating_duration_since(kept.taken) >= SNAPSHOT_EVERY
        })
    }

    /// Copies `doc` now, unless the copy kept is already of its revision.
    fn keep(&self, doc: &Document) {
        if self
            .lock()
            .get(&doc.id)
            .is_some_and(|kept| kept.rev == doc.rev)
        {
            return;
        }
        let snapshot = Snapshot {
            rev: doc.rev,
            taken: Instant::now(),
            job: AutosaveJob::new(doc),
        };
        self.lock().insert(doc.id, snapshot);
    }

    fn forget(&self, id: u64) {
        self.lock().remove(&id);
    }

    /// Writes every copy as an autosave under `data_dir`, or nothing when the lock is taken.
    fn write_under(&self, data_dir: &Path) {
        let kept = match self.0.try_lock() {
            Ok(kept) => kept,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        for snapshot in kept.values() {
            // Nothing can be told to the user from inside a panic, and the other documents are still worth writing.
            snapshot.job.write_under(data_dir).ok();
        }
    }
}

/// Copies `doc` for the panic hook if it has unsaved changes the last copy lacks, and drops the copy if it has none.
#[cfg(not(target_family = "wasm"))]
pub fn snapshot(doc: &Document) {
    if !doc.dirty {
        SNAPSHOTS.forget(doc.id);
    } else if SNAPSHOTS.due(doc.id, doc.rev, Instant::now()) {
        SNAPSHOTS.keep(doc);
    }
}

/// Copies `doc` whatever the age of its last copy, for an autosave: the panic hook must not write an older one over it.
#[cfg(not(target_family = "wasm"))]
pub fn keep(doc: &Document) {
    SNAPSHOTS.keep(doc);
}

/// Drops the copy of document `id`, whose autosave is deleted.
#[cfg(not(target_family = "wasm"))]
pub fn forget(id: u64) {
    SNAPSHOTS.forget(id);
}

/// Installs the panic hook and takes the report the previous run left, if any. Call once, before any window.
#[cfg(not(target_family = "wasm"))]
pub fn start() {
    let data_dir = crate::store::data_dir();
    let dir = data_dir.join(DIR);
    if let Some(report) = take_pending(&dir) {
        hold(report);
    }
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info.payload_as_str().unwrap_or("panic");
        let location = info
            .location()
            .map(|at| format!("{}:{}:{}", at.file(), at.line(), at.column()));
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let text = report_text(message, location.as_deref(), &thread, &backtrace);
        // A report that cannot be written is lost, and nothing can be done about it inside a panic; the default
        // hook below still prints the panic.
        write_report(&dir, &file_name(std::time::SystemTime::now()), &text).ok();
        SNAPSHOTS.write_under(&data_dir);
        default(info);
    }));
}

/// Keeps `report` for the first window to show.
#[cfg(not(target_family = "wasm"))]
pub fn hold(report: Report) {
    if let Ok(mut waiting) = WAITING.lock() {
        *waiting = Some(report);
    }
}

/// The report waiting to be shown, once: the first window to ask gets it.
pub fn claim() -> Option<Report> {
    WAITING.lock().ok()?.take()
}

#[cfg(not(target_family = "wasm"))]
/// The report's name, from the time of the crash so reports sort in order.
fn file_name(at: std::time::SystemTime) -> String {
    let millis = at
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    format!("crash-{millis}.txt")
}

#[cfg(not(target_family = "wasm"))]
/// The text of a report: the message and its place first, as the summary, then the build and the backtrace.
pub fn report_text(message: &str, location: Option<&str>, thread: &str, backtrace: &str) -> String {
    let mut text = message.trim().to_string();
    if let Some(location) = location {
        text.push_str("\nat ");
        text.push_str(location);
    }
    text.push_str("\n\n");
    text.push_str(&crate::panels::about::version_line());
    text.push_str(&format!(" · {}\nthread {thread}\n\n", std::env::consts::OS));
    text.push_str(backtrace.trim_end());
    text.push('\n');
    text
}

#[cfg(not(target_family = "wasm"))]
/// Writes `text` as `name` in `dir` and marks it as the report to show next.
pub fn write_report(dir: &Path, name: &str, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(name);
    std::fs::write(&path, text)?;
    std::fs::write(dir.join(PENDING), name)?;
    Ok(path)
}

#[cfg(not(target_family = "wasm"))]
/// The report marked as pending in `dir`, which stops being pending. The report itself stays on disk.
pub fn take_pending(dir: &Path) -> Option<Report> {
    let marker = dir.join(PENDING);
    let name = std::fs::read_to_string(&marker).ok()?;
    // A marker that cannot be removed would show the same report on every launch; it is shown once anyway, and the
    // next crash overwrites it.
    std::fs::remove_file(&marker).ok();
    let name = name.trim();
    // The marker only ever holds a file name the hook wrote; anything else is not ours to open.
    if name.is_empty() || Path::new(name).components().count() != 1 {
        return None;
    }
    let path = dir.join(name);
    let details = std::fs::read_to_string(&path).ok()?;
    let summary = details
        .split("\n\n")
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    Some(Report {
        path,
        summary,
        details,
    })
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cardinal-crash-{name}-{}", std::process::id()));
        // A folder left by an earlier run would hold its marker.
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    #[test]
    fn a_report_starts_with_the_message_and_its_place() {
        let text = report_text("boom", Some("src/a.rs:3:9"), "main", "0: frame\n");
        assert!(text.starts_with("boom\nat src/a.rs:3:9\n\n"));
        assert!(text.contains("thread main"));
        assert!(text.ends_with("0: frame\n"));
    }

    #[test]
    fn the_next_launch_takes_the_pending_report_once() {
        let dir = temp("pending");
        let text = report_text("index out of bounds", Some("src/b.rs:1:1"), "main", "bt");
        let path = write_report(&dir, "crash-1.txt", &text).expect("written");
        let report = take_pending(&dir).expect("pending");
        assert_eq!(report.path, path);
        assert_eq!(report.summary, "index out of bounds\nat src/b.rs:1:1");
        assert_eq!(report.details, text);
        assert_eq!(take_pending(&dir), None);
        assert!(path.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn nothing_is_pending_without_a_crash() {
        let dir = temp("none");
        assert_eq!(take_pending(&dir), None);
    }

    #[test]
    fn a_marker_pointing_outside_the_folder_is_ignored() {
        let dir = temp("outside");
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join(PENDING), "../settings.json").expect("marker");
        assert_eq!(take_pending(&dir), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    fn edited_document(id: u64) -> Document {
        let diagram =
            cardinal_core::Diagram::new(cardinal_core::DiagramKind::Logical, "m".to_string());
        let mut doc = Document::new(id, diagram);
        doc.touch();
        doc
    }

    #[test]
    fn the_hook_writes_the_copies_as_autosaves_the_next_launch_recovers() {
        let dir = temp("recover");
        crate::store::use_test_dir(dir.clone());
        let snapshots = Snapshots::new();
        let mut doc = edited_document(7);
        crate::io::autosave(&doc);
        doc.diagram.name = "latest".into();
        doc.touch();
        snapshots.keep(&doc);
        snapshots.write_under(&dir);
        let recovered = crate::io::recover(&mut 0);
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].diagram.name, "latest");
        assert!(recovered[0].dirty);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_forgotten_copy_is_not_written() {
        let dir = temp("forgotten");
        let snapshots = Snapshots::new();
        snapshots.keep(&edited_document(8));
        snapshots.forget(8);
        snapshots.write_under(&dir);
        assert!(!dir.exists());
    }

    #[test]
    fn the_hook_does_not_wait_for_a_lock_held_by_the_panicking_thread() {
        let dir = temp("locked");
        let snapshots = Snapshots::new();
        snapshots.keep(&edited_document(9));
        let held = snapshots.lock();
        snapshots.write_under(&dir);
        drop(held);
        assert!(!dir.exists());
    }

    #[test]
    fn a_document_is_copied_again_only_after_it_changed_and_a_while_passed() {
        let snapshots = Snapshots::new();
        let doc = edited_document(10);
        assert!(snapshots.due(doc.id, doc.rev, Instant::now()));
        snapshots.keep(&doc);
        let later = Instant::now() + SNAPSHOT_EVERY;
        assert!(!snapshots.due(doc.id, doc.rev, later));
        assert!(!snapshots.due(doc.id, doc.rev + 1, Instant::now()));
        assert!(snapshots.due(doc.id, doc.rev + 1, later));
    }

    #[test]
    fn a_held_report_is_claimed_once() {
        let report = Report {
            path: PathBuf::from("crash-2.txt"),
            summary: "x".into(),
            details: "x".into(),
        };
        hold(report.clone());
        assert_eq!(claim(), Some(report));
        assert_eq!(claim(), None);
    }
}
