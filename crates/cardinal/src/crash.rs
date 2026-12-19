//! Crash reports. On the desktop a panic hook writes what happened to `crashes/` in the data folder and marks the
//! report as pending; the next launch takes it and the first window shows it.
//!
//! Unsaved work needs nothing here: the autosaves a crash leaves behind are what the start screen offers to recover.

#[cfg(not(target_family = "wasm"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;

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

/// Installs the panic hook and takes the report the previous run left, if any. Call once, before any window.
#[cfg(not(target_family = "wasm"))]
pub fn start() {
    let dir = crate::store::data_dir().join(DIR);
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

#[cfg(test)]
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
