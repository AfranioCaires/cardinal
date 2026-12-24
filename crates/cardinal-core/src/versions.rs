//! Earlier versions of a user's file, kept on disk before each overwrite so a save can be undone later.
//!
//! Each file has its own folder, named by [`crate::atomic::backup_name`], holding one copy per kept version named by
//! the UTC time it was replaced (`20261224T031502Z.cardinal`), so the names sort by age. The web build never calls
//! these: it has no file system.

use std::io;
use std::path::{Path, PathBuf};

use crate::atomic;

/// How many versions of one file are kept; older ones are deleted.
pub const KEEP: usize = 50;

/// How long after the newest kept version an automatic write keeps another, in seconds.
pub const AUTOMATIC_GAP: u64 = 10 * 60;

/// One kept version of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub path: PathBuf,
    /// When the version was replaced, in seconds since the Unix epoch.
    pub saved: u64,
}

/// The folder in `root` that holds the versions of `target`.
pub fn folder(root: &Path, target: &Path) -> PathBuf {
    root.join(atomic::backup_name(target))
}

/// The versions kept in `folder`, newest first. A missing folder has none, and files not named by a stamp are
/// ignored.
pub fn list(folder: &Path) -> Vec<Version> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut versions: Vec<Version> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let saved = parse_stamp(path.file_stem()?.to_str()?)?;
            path.is_file().then_some(Version { path, saved })
        })
        .collect();
    versions.sort_by_key(|version| std::cmp::Reverse(version.saved));
    versions
}

/// Keeps the file at `target` as a version in its folder under `root` before it is overwritten at `now` (seconds
/// since the Unix epoch). See [`keep`] for when a version is kept.
///
/// # Errors
///
/// The error of reading `target` or of writing or pruning the versions.
pub fn keep_file(
    root: &Path,
    target: &Path,
    now: u64,
    explicit: bool,
) -> io::Result<Option<PathBuf>> {
    if !target.is_file() {
        return Ok(None);
    }
    let current = std::fs::read(target)?;
    let extension = target
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned())
        .unwrap_or_default();
    keep(
        &folder(root, target),
        &current,
        &extension,
        now,
        explicit,
        KEEP,
    )
}

/// Keeps `current`, a file's content about to be overwritten at `now`, as a version in `folder`, then deletes all but
/// the newest `limit` versions.
///
/// Nothing is kept when `current` equals the newest version, nor on an automatic write (`explicit` false) less than
/// [`AUTOMATIC_GAP`] after it. Returns the new version's path.
///
/// # Errors
///
/// The error of reading the newest version or of writing or deleting a version.
pub fn keep(
    folder: &Path,
    current: &[u8],
    extension: &str,
    now: u64,
    explicit: bool,
    limit: usize,
) -> io::Result<Option<PathBuf>> {
    let versions = list(folder);
    if let Some(newest) = versions.first() {
        if !explicit && now.saturating_sub(newest.saved) < AUTOMATIC_GAP {
            return Ok(None);
        }
        if std::fs::read(&newest.path)? == current {
            return Ok(None);
        }
    }
    std::fs::create_dir_all(folder)?;
    let name = match extension {
        "" => stamp(now),
        ext => format!("{}.{ext}", stamp(now)),
    };
    let path = folder.join(name);
    atomic::write_atomic(&path, current)?;
    for old in list(folder).iter().skip(limit) {
        std::fs::remove_file(&old.path)?;
    }
    Ok(Some(path))
}

/// `seconds` since the Unix epoch as a UTC stamp that sorts by time: `20261224T031502Z`.
pub fn stamp(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The seconds since the Unix epoch of a [`stamp`], or `None` when `text` is not one.
pub fn parse_stamp(text: &str) -> Option<u64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    if date.len() != 8
        || time.len() != 6
        || !(date.chars().chain(time.chars())).all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let number = |part: &str, from: usize, to: usize| part.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (
        number(date, 0, 4)?,
        number(date, 4, 6)?,
        number(date, 6, 8)?,
    );
    let (hour, minute, second) = (
        number(time, 0, 2)?,
        number(time, 2, 4)?,
        number(time, 4, 6)?,
    );
    if year < 1970
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

// Howard Hinnant's `civil_from_days` and `days_from_civil` (https://howardhinnant.github.io/date_algorithms.html),
// restricted to dates from 1970 on, so every value stays unsigned.
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

fn days_from_civil(year: u64, month: u64, day: u64) -> u64 {
    let year = year - u64::from(month <= 2);
    let era = year / 400;
    let year_of_era = year - era * 400;
    let march_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * march_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    (era * 146_097 + day_of_era).saturating_sub(719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cardinal-versions-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const NOON: u64 = 1_798_113_600;

    #[test]
    fn a_stamp_reads_back_as_the_same_time_and_sorts_by_it() {
        assert_eq!(stamp(0), "19700101T000000Z");
        assert_eq!(stamp(NOON), "20261224T120000Z");
        assert_eq!(parse_stamp(&stamp(NOON + 3725)), Some(NOON + 3725));
        assert_eq!(parse_stamp("20240229T235959Z"), Some(1_709_251_199));
        assert!(stamp(NOON) < stamp(NOON + 1));
        assert_eq!(parse_stamp("model.cardinal"), None);
        assert_eq!(parse_stamp("20261324T120000Z"), None);
    }

    #[test]
    fn a_content_equal_to_the_newest_version_is_not_kept_again() {
        let dir = folder("equal");
        assert!(keep(&dir, b"one", "cardinal", NOON, true, KEEP)
            .unwrap()
            .is_some());
        assert_eq!(
            keep(&dir, b"one", "cardinal", NOON + 60, true, KEEP).unwrap(),
            None
        );
        assert_eq!(list(&dir).len(), 1);
    }

    #[test]
    fn an_automatic_write_keeps_a_version_only_ten_minutes_after_the_newest() {
        let dir = folder("throttle");
        assert!(keep(&dir, b"one", "cardinal", NOON, false, KEEP)
            .unwrap()
            .is_some());
        let soon = NOON + AUTOMATIC_GAP - 1;
        assert_eq!(
            keep(&dir, b"two", "cardinal", soon, false, KEEP).unwrap(),
            None
        );
        let later = NOON + AUTOMATIC_GAP;
        assert!(keep(&dir, b"two", "cardinal", later, false, KEEP)
            .unwrap()
            .is_some());
        assert_eq!(list(&dir).len(), 2);
    }

    #[test]
    fn an_explicit_save_always_keeps_a_changed_version() {
        let dir = folder("explicit");
        keep(&dir, b"one", "cardinal", NOON, false, KEEP).unwrap();
        let kept = keep(&dir, b"two", "cardinal", NOON + 5, true, KEEP)
            .unwrap()
            .unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"two");
        assert_eq!(kept.file_name().unwrap(), "20261224T120005Z.cardinal");
    }

    #[test]
    fn only_the_newest_versions_up_to_the_limit_are_kept() {
        let dir = folder("prune");
        for (i, text) in ["a", "b", "c", "d", "e"].iter().enumerate() {
            keep(&dir, text.as_bytes(), "cardinal", NOON + i as u64, true, 3).unwrap();
        }
        let kept: Vec<Vec<u8>> = list(&dir)
            .iter()
            .map(|v| std::fs::read(&v.path).unwrap())
            .collect();
        assert_eq!(kept, [b"e".to_vec(), b"d".to_vec(), b"c".to_vec()]);
    }

    #[test]
    fn versions_are_listed_newest_first_and_other_files_are_ignored() {
        let dir = folder("list");
        keep(&dir, b"old", "cardinal", NOON, true, KEEP).unwrap();
        keep(&dir, b"new", "cardinal", NOON + 3600, true, KEEP).unwrap();
        std::fs::write(dir.join("notes.txt"), "not a version").unwrap();
        let saved: Vec<u64> = list(&dir).iter().map(|v| v.saved).collect();
        assert_eq!(saved, [NOON + 3600, NOON]);
        assert!(list(&dir.join("missing")).is_empty());
    }

    #[test]
    fn a_file_that_does_not_exist_yet_has_no_version_to_keep() {
        let dir = folder("missing-file");
        let target = dir.join("model.cardinal");
        assert_eq!(keep_file(&dir, &target, NOON, true).unwrap(), None);
        std::fs::write(&target, "saved").unwrap();
        let kept = keep_file(&dir, &target, NOON, true).unwrap().unwrap();
        assert_eq!(kept.parent(), Some(super::folder(&dir, &target).as_path()));
    }
}
