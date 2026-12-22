//! Timestamp helpers for comments, which are stored as UTC RFC 3339 strings.
use super::*;
use cardinal_core::codec::civil_from_days;

/// Formats Unix seconds as `YYYY-MM-DDTHH:MM:SSZ`, valid for every date from 1970 on.
pub(crate) fn rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Current Unix time in seconds, or `0` when the clock is before the epoch.
pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(super) fn parse_secs(text: &str) -> Option<u64> {
    let num = |a: usize, b: usize| text.get(a..b)?.parse::<i64>().ok();
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    // Howard Hinnant, days_from_civil: https://howardhinnant.github.io/date_algorithms.html#days_from_civil
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

pub(crate) fn when(created: &str) -> String {
    let Some(secs) = parse_secs(created) else {
        return created.to_string();
    };
    let ago = now_secs().saturating_sub(secs);
    match ago {
        0..60 => tr!("comments.now").into(),
        60..3600 => tr!("comments.min_ago", n = ago / 60),
        3600..86_400 => tr!("comments.hours_ago", n = ago / 3600),
        86_400..172_800 => tr!("comments.yesterday").into(),
        172_800..604_800 => tr!("comments.days_ago", n = ago / 86_400),
        _ => format!("{}/{}/{}", &created[8..10], &created[5..7], &created[0..4]),
    }
}
