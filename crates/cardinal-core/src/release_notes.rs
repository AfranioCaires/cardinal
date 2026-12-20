//! Release notes in a small Markdown dialect, one file per language.
//!
//! ```text
//! ## next
//! ### new
//! - Paste PlantUML to get the diagram.
//! ### fixed
//! - Tab close buttons sit next to the title.
//!
//! ## 0.1.18 · 2026-11-21
//! ### improved
//! - Faster start screen.
//! ```
//!
//! `##` opens a release: its version, then optionally ` · ` and the date as `YYYY-MM-DD`. The version
//! [`UNRELEASED`] stands for the build that carries the file, whose number is only known when it is stamped.
//! `###` opens a group (`new`, `improved` or `fixed`) and `- ` adds an item; an indented line continues the item
//! above it. A `#` title and `<!-- … -->` comment lines are skipped.

use std::fmt;

/// The version heading of the notes for the build that carries them.
pub const UNRELEASED: &str = "next";

/// What kind of change a group of notes lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    New,
    Improved,
    Fixed,
}

impl Group {
    fn from_heading(text: &str) -> Option<Self> {
        match text {
            "new" => Some(Self::New),
            "improved" => Some(Self::Improved),
            "fixed" => Some(Self::Fixed),
            _ => None,
        }
    }
}

/// The notes of one release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// Year, month and day it shipped, when the notes say.
    pub date: Option<(u32, u32, u32)>,
    /// Groups in the order the file lists them, each with at least one item.
    pub groups: Vec<(Group, Vec<String>)>,
}

impl Release {
    /// Whether this is the notes of the build that carries them.
    pub fn unreleased(&self) -> bool {
        self.version == UNRELEASED
    }

    /// Whether the release has nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.groups.iter().all(|(_, items)| items.is_empty())
    }
}

/// A line the notes could not read, counted from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotesError {
    pub line: usize,
    pub reason: &'static str,
}

impl fmt::Display for NotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.reason)
    }
}

impl std::error::Error for NotesError {}

/// Reads the releases in `text`, newest first as written.
pub fn parse(text: &str) -> Result<Vec<Release>, NotesError> {
    let mut releases: Vec<Release> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let fail = |reason| Err(NotesError { line, reason });
        let trimmed = raw.trim_end();
        if trimmed.trim().is_empty() || trimmed.starts_with("<!--") {
            continue;
        }
        if let Some(heading) = trimmed.strip_prefix("### ") {
            let Some(release) = releases.last_mut() else {
                return fail("group before any release");
            };
            let Some(group) = Group::from_heading(heading.trim()) else {
                return fail("unknown group; use new, improved or fixed");
            };
            release.groups.push((group, Vec::new()));
        } else if let Some(heading) = trimmed.strip_prefix("## ") {
            let (version, date) = match heading.split_once(" · ") {
                Some((version, date)) => match date_of(date.trim()) {
                    Some(date) => (version.trim(), Some(date)),
                    None => return fail("date is not YYYY-MM-DD"),
                },
                None => (heading.trim(), None),
            };
            if version.is_empty() {
                return fail("release without a version");
            }
            if releases.iter().any(|r| r.version == version) {
                return fail("release listed twice");
            }
            releases.push(Release {
                version: version.to_string(),
                date,
                groups: Vec::new(),
            });
        } else if trimmed.starts_with("# ") {
            if !releases.is_empty() {
                return fail("title after the first release");
            }
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| (trimmed == "-").then_some(""))
        {
            let Some((_, items)) = releases.last_mut().and_then(|r| r.groups.last_mut()) else {
                return fail("item outside a group");
            };
            if item.trim().is_empty() {
                return fail("empty item");
            }
            items.push(item.trim().to_string());
        } else if raw.starts_with("  ") {
            let Some(last) = releases
                .last_mut()
                .and_then(|r| r.groups.last_mut())
                .and_then(|(_, items)| items.last_mut())
            else {
                return fail("continuation outside an item");
            };
            last.push(' ');
            last.push_str(trimmed.trim());
        } else {
            return fail("line is not a heading, an item or a comment");
        }
    }
    for release in &mut releases {
        release.groups.retain(|(_, items)| !items.is_empty());
    }
    Ok(releases)
}

/// `english`'s releases, each one replaced by `localized`'s release of the same version when it has one, so a
/// language that lags behind shows the English notes for what it has not translated yet.
pub fn localize(english: Vec<Release>, localized: &[Release]) -> Vec<Release> {
    english
        .into_iter()
        .map(|release| {
            localized
                .iter()
                .find(|r| r.version == release.version)
                .cloned()
                .unwrap_or(release)
        })
        .collect()
}

fn date_of(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('-');
    let year = parts.next().filter(|p| p.len() == 4)?.parse().ok()?;
    let month = parts.next().filter(|p| p.len() == 2)?.parse().ok()?;
    let day = parts.next().filter(|p| p.len() == 2)?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Release notes\n<!-- Rename `next` to the version when it ships. -->\n\n## next\n### new\n- Paste PlantUML\n  to get the diagram.\n### fixed\n- Close buttons.\n\n## 0.1.18 · 2026-11-21\n### improved\n- Faster start.\n";

    #[test]
    fn releases_keep_their_order_groups_and_continued_items() {
        let releases = parse(SAMPLE).unwrap();
        assert_eq!(releases.len(), 2);
        assert!(releases[0].unreleased());
        assert_eq!(releases[0].date, None);
        assert_eq!(
            releases[0].groups,
            vec![
                (
                    Group::New,
                    vec!["Paste PlantUML to get the diagram.".to_string()]
                ),
                (Group::Fixed, vec!["Close buttons.".to_string()]),
            ]
        );
        assert_eq!(releases[1].version, "0.1.18");
        assert_eq!(releases[1].date, Some((2026, 11, 21)));
    }

    #[test]
    fn a_group_with_no_items_is_dropped_and_a_release_with_none_is_empty() {
        let releases = parse("## next\n### new\n### fixed\n").unwrap();
        assert!(releases[0].groups.is_empty());
        assert!(releases[0].is_empty());
    }

    #[test]
    fn malformed_lines_are_reported_with_their_number() {
        let cases = [
            ("### new\n", 1, "group before any release"),
            ("## next\n- item\n", 2, "item outside a group"),
            (
                "## next\n### shiny\n",
                2,
                "unknown group; use new, improved or fixed",
            ),
            ("## 1.0 · 21/11/2026\n", 1, "date is not YYYY-MM-DD"),
            ("## 1.0\n## 1.0\n", 2, "release listed twice"),
            ("## next\n### new\n-  \n", 3, "empty item"),
            (
                "## next\nloose text\n",
                2,
                "line is not a heading, an item or a comment",
            ),
            ("## next\n# Title\n", 2, "title after the first release"),
        ];
        for (text, line, reason) in cases {
            assert_eq!(parse(text), Err(NotesError { line, reason }), "{text:?}");
        }
    }

    #[test]
    fn a_language_without_a_release_falls_back_to_english_for_it() {
        let english = parse("## next\n### new\n- New\n## 0.1.18\n### fixed\n- Old\n").unwrap();
        let portuguese = parse("## next\n### new\n- Novo\n").unwrap();
        let notes = localize(english, &portuguese);
        assert_eq!(notes[0].groups[0].1, vec!["Novo".to_string()]);
        assert_eq!(notes[1].groups[0].1, vec!["Old".to_string()]);
    }
}
