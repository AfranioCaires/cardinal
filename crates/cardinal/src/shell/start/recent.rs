use std::path::Path;
use std::time::{Duration, SystemTime};

use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};

use crate::io::Recent;
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Most recent files listed on the start screen.
const LIMIT: usize = 8;

/// Width of the tag column; longer kind names are cut with an ellipsis.
const TAG_W: f32 = 132.0;

/// The tag shown before a recent file: its format when it is not a Cardinal file, its diagram kind otherwise.
fn tag(r: &Recent) -> String {
    let ext = r
        .path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "drawio" => "draw.io".into(),
        "asta" | "jude" | "axmz" => "Astah".into(),
        "mdj" => "StarUML".into(),
        "uxf" => "UMLet".into(),
        "zargo" => "ArgoUML".into(),
        "vpp" => "Visual Paradigm".into(),
        "eap" | "eapx" | "qea" | "qeax" => "Enterprise Architect".into(),
        "puml" | "plantuml" | "pu" | "iuml" | "wsd" => "PlantUML".into(),
        "xmi" | "uml" => "XMI".into(),
        "brm3" => tr!("start.legacy").into(),
        "mmd" | "mermaid" => "Mermaid".into(),
        "sql" => "SQL".into(),
        _ if r.legacy => tr!("start.legacy").into(),
        _ => r.kind.clone(),
    }
}

/// How long ago `path` was modified, such as `2 h ago`, or an empty string when it cannot be read.
fn modified(path: &Path, now: SystemTime) -> String {
    let Some(at) = std::fs::metadata(path).and_then(|m| m.modified()).ok() else {
        return String::new();
    };
    ago(now.duration_since(at).unwrap_or_default(), at)
}

/// A short relative time for `age`, falling back to the date of `at` after a week.
fn ago(age: Duration, at: SystemTime) -> String {
    let mins = age.as_secs() / 60;
    match (mins, mins / 60, mins / 1440) {
        (0, _, _) => tr!("start.ago.now").into(),
        (m, 0, _) => tr!("start.ago.minutes", n = m),
        (_, h, 0) => tr!("start.ago.hours", n = h),
        (_, _, d) if d < 7 => tr!("start.ago.days", n = d),
        _ => date(at),
    }
}

/// `at` as a day-month-year date in UTC.
fn date(at: SystemTime) -> String {
    let days = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    let (y, m, d) = civil(days);
    format!("{d:02}/{m:02}/{y}")
}

/// Gregorian year, month and day of a day count since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

impl Workspace {
    /// The recent files table, or `None` when there are none.
    pub(super) fn render_recent(
        &self,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if self.settings.recent.is_empty() {
            return None;
        }
        let now = SystemTime::now();
        let hov = t.hover;
        let count = self.settings.recent.len().min(LIMIT);
        let mut table = div()
            .flex()
            .flex_col()
            .rounded(px(6.0))
            .border_1()
            .border_color(t.hairline)
            .overflow_hidden();
        for (i, r) in self.settings.recent.iter().take(LIMIT).enumerate() {
            let path = r.path.clone();
            let menu_path = r.path.clone();
            let name = r
                .path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default();
            let dir = r
                .path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let foreign = r.legacy || r.path.extension().is_some_and(|e| e != "cardinal");
            table = table.child(
                div()
                    .id(SharedString::from(format!("recent-{i}")))
                    .h(px(34.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .when(i + 1 < count, |d| d.border_b_1().border_color(t.hairline))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_path(&path, cx)))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                            this.open_recent_menu(menu_path.clone(), ev.position, window, cx)
                        }),
                    )
                    .child(
                        div()
                            .w(px(TAG_W))
                            .flex_none()
                            .flex()
                            .overflow_hidden()
                            .child(
                                div()
                                    .max_w(px(TAG_W))
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .px(px(6.0))
                                    .h(px(17.0))
                                    .flex()
                                    .items_center()
                                    .rounded(px(3.0))
                                    .bg(if foreign { t.accent_wash } else { t.raised })
                                    .text_color(if foreign { t.accent_text } else { t.text_muted })
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .whitespace_nowrap()
                                    .child(SharedString::from(tag(r))),
                            ),
                    )
                    .child(
                        div()
                            .min_w(px(0.0))
                            .max_w(px(320.0))
                            .text_size(px(13.0))
                            .truncate()
                            .child(SharedString::from(name)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_size(px(11.5))
                            .text_color(t.text_muted)
                            .child(SharedString::from(dir)),
                    )
                    .child(
                        div()
                            .w(px(84.0))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .text_size(px(11.5))
                            .text_color(t.text_muted)
                            .child(SharedString::from(modified(&r.path, now))),
                    ),
            );
        }
        Some(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_767), (2026, 11, 10));
    }
}
