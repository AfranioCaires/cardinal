//! Timestamp helpers for comments, which are stored as UTC RFC 3339 strings.
use super::*;

pub(crate) use cardinal_editor::comments::rfc3339;

/// Current Unix time in seconds, or `0` when the clock is before the epoch.
pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
pub(super) use cardinal_editor::comments::parse_secs;

pub(crate) fn when(created: &str) -> String {
    cardinal_editor::comments::when(created, now_secs())
}
