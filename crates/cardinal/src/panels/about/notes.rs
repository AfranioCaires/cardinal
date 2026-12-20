//! "What changed": the release notes bundled with the build, a quiet notice in the status bar after an update, the
//! popover it opens, and the history on the About page of the settings.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use cardinal_core::release_notes::{self, Group, Release};
use cardinal_i18n::tr;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, AnyElement, Context, FontWeight,
    IntoElement, SharedString, Window,
};
use gpui_kit_assets::IconName;
use serde::{Deserialize, Serialize};

use crate::theme::tokens::{inset, space};
use crate::theme::{Tokens, MONO_FONT, STATUS_H};
use crate::ui::motion::{self, Presence};
use crate::ui::{self, Face as _, Kind, TextRole, TextRoleExt as _};
use crate::workspace::Workspace;

/// The notes of each language, by catalog code; English is the fallback for what a language has not translated.
const FILES: [(&str, &str); 4] = [
    ("en", include_str!("../../../notes/en.md")),
    ("pt-BR", include_str!("../../../notes/pt-BR.md")),
    ("es", include_str!("../../../notes/es.md")),
    ("it", include_str!("../../../notes/it.md")),
];

/// How long after an update the status bar keeps offering its notes.
const NOTICE_LIFE: Duration = Duration::from_secs(3 * 24 * 60 * 60);
/// Width of the popover the notice opens.
const POPOVER_W: f32 = 380.0;
/// Share of the window's height the popover's list may take before it scrolls.
const POPOVER_MAX: f32 = 0.6;
/// Side of the accent dot of the notice.
const DOT: f32 = 6.0;

/// The release notes offered last: for which version, since when, and whether they were opened.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub version: String,
    /// Seconds since the Unix epoch when this version first ran.
    pub since: u64,
    pub opened: bool,
}

/// What to remember on a launch of `version` at `now`, given what was remembered before. A first run has nothing to
/// announce; a build from before the notes existed, known by a finished setup, counts as an update.
pub fn arrive(seen: Option<&Seen>, onboarded: bool, version: &str, now: u64) -> Seen {
    match seen {
        Some(seen) if seen.version == version => seen.clone(),
        None if !onboarded => Seen {
            version: version.to_string(),
            since: now,
            opened: true,
        },
        _ => Seen {
            version: version.to_string(),
            since: now,
            opened: false,
        },
    }
}

/// Whether the notes of `seen` are still offered at `now`.
pub fn offered(seen: &Seen, now: u64) -> bool {
    !seen.opened && now.saturating_sub(seen.since) < NOTICE_LIFE.as_secs()
}

/// Seconds since the Unix epoch.
pub fn unix_now() -> u64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

thread_local! {
    static CACHE: RefCell<Option<(&'static str, Rc<Vec<Release>>)>> = const { RefCell::new(None) };
}

fn read(text: &str) -> Vec<Release> {
    // The bundled files are checked by `every_bundled_language_reads`, so a failure here cannot ship.
    release_notes::parse(text).unwrap_or_default()
}

/// The bundled releases in the active language, newest first, without the ones that have nothing to tell.
pub fn releases() -> Rc<Vec<Release>> {
    let language = cardinal_i18n::language();
    CACHE.with(|cache| {
        if let Some((code, releases)) = cache.borrow().as_ref() {
            if *code == language {
                return releases.clone();
            }
        }
        let text = |code: &str| FILES.iter().find(|(c, _)| *c == code).map(|(_, t)| *t);
        let english = read(text("en").unwrap_or_default());
        let localized = text(language).map(read).unwrap_or_default();
        let releases: Rc<Vec<Release>> = Rc::new(
            release_notes::localize(english, &localized)
                .into_iter()
                .filter(|r| !r.is_empty())
                .collect(),
        );
        *cache.borrow_mut() = Some((language, releases.clone()));
        releases
    })
}

/// The notes of this build: the unreleased ones, or the release of its own version.
fn current() -> Option<Release> {
    releases()
        .iter()
        .find(|r| r.unreleased() || r.version == super::VERSION)
        .cloned()
}

/// The version a release is shown under: this build's own for the unreleased notes.
fn version_of(release: &Release) -> &str {
    if release.unreleased() {
        super::VERSION
    } else {
        &release.version
    }
}

/// `0.1.43 · 20 dez 2026`, or the version alone when the notes give no date.
fn stamp(release: &Release) -> String {
    let version = version_of(release);
    let Some((year, month, day)) = release.date else {
        return version.to_string();
    };
    let months = tr!("about.notes.months");
    let name = months
        .split_whitespace()
        .nth(month.saturating_sub(1) as usize)
        .unwrap_or_default();
    let date = tr!("about.notes.date", day = day, month = name, year = year);
    format!("{version} · {date}")
}

fn group_label(group: Group) -> &'static str {
    match group {
        Group::New => tr!("about.notes.new"),
        Group::Improved => tr!("about.notes.improved"),
        Group::Fixed => tr!("about.notes.fixed"),
    }
}

/// The open popover of the notes.
#[derive(Default)]
pub struct NotesView {
    pub popover: Option<Presence>,
    /// Older releases opened on the About page, by version.
    pub expanded: Vec<String>,
}

impl Workspace {
    /// Settles what the notes remember for this launch, and saves it when it changed.
    pub(crate) fn arrive_notes(&mut self) {
        let seen = arrive(
            self.settings.notes_seen.as_ref(),
            self.settings.onboarded,
            super::VERSION,
            unix_now(),
        );
        if self.settings.notes_seen.as_ref() != Some(&seen) {
            self.settings.notes_seen = Some(seen);
            self.settings.save();
        }
    }

    /// Whether the status bar offers this build's notes.
    pub(crate) fn notes_offered(&self) -> bool {
        self.settings
            .notes_seen
            .as_ref()
            .is_some_and(|seen| offered(seen, unix_now()))
            && current().is_some()
    }

    pub(crate) fn open_notes(&mut self, cx: &mut Context<Self>) {
        self.notes.popover = Some(Presence::new(motion::now(cx)));
        if let Some(seen) = self.settings.notes_seen.as_mut() {
            seen.opened = true;
        }
        self.settings.save();
        cx.notify();
    }

    pub(crate) fn close_notes(&mut self, cx: &mut Context<Self>) {
        let Some(presence) = self.notes.popover.as_mut() else {
            return;
        };
        if presence.closing() {
            return;
        }
        let motion = motion::tokens(cx);
        presence.close(motion::now(cx), motion.normal, &motion);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion.fast).await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                if this.notes.popover.is_some_and(|p| p.closing()) {
                    this.notes.popover = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The notice in the status bar: an accent dot and the version, opening the notes.
    pub(crate) fn render_notes_notice(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        ui::control(
            "notes-notice",
            ui::ButtonVariant::Ghost,
            ui::ButtonSize::Small,
        )
        .text_color(tokens.text)
        .child(
            div()
                .size(px(DOT))
                .flex_none()
                .rounded_full()
                .bg(tokens.accent),
        )
        .small_caption(tr!("about.notes.notice", version = super::VERSION))
        .on_click(cx.listener(|this, _, _, cx| this.open_notes(cx)))
    }

    /// The popover of this build's notes, over the right end of the status bar, while it is open or leaving.
    pub(crate) fn render_notes_popover(
        &self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let presence = self.notes.popover?;
        let release = current()?;
        let motion = motion::tokens(cx);
        let frame = motion::popover_frame(&presence, motion::now(cx), &motion);
        frame.request(window);
        let viewport = window.viewport_size();
        let panel = div()
            .id("notes-popover")
            .w(px(POPOVER_W))
            .relative()
            .top(px(frame.offset))
            .opacity(frame.shown)
            .shadow(motion::fade_shadows(
                ui::shadow(tokens, ui::Elevation::Floating),
                frame.shown,
            ))
            .rounded(ui::radius(ui::Component::Menu))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .when(!presence.closing(), |panel| panel.occlude())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_notes(cx)))
            .flex()
            .flex_col()
            .child(
                div()
                    .pl(px(inset::CARD))
                    .pr(px(inset::OVERLAY))
                    .pt(px(inset::OVERLAY))
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(self.notes_heading(tokens, &release))
                    .child(div().flex_1())
                    .child(
                        ui::icon_button(tokens, "notes-close", IconName::X, false)
                            .tooltip(tr!("about.notes.close"))
                            .on_click(cx.listener(|this, _, _, cx| this.close_notes(cx))),
                    ),
            )
            .child(
                div()
                    .id("notes-scroll")
                    .max_h(viewport.height * POPOVER_MAX)
                    .overflow_y_scroll()
                    .px(px(inset::CARD))
                    .pt(px(space::ROWS))
                    .child(notes_body(tokens, &release)),
            )
            .child(
                div()
                    .px(px(inset::OVERLAY))
                    .pt(px(space::ROWS))
                    .pb(px(inset::OVERLAY))
                    .child(
                        ui::button(tokens, "notes-all", tr!("about.notes.all"), Kind::Quiet)
                            .child(ui::glyph(IconName::ChevronRight, ui::Region::Indicator))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_notes(cx);
                                this.open_about(window, cx);
                            })),
                    ),
            );
        Some(
            deferred(
                anchored()
                    .anchor(Anchor::BottomRight)
                    .position(point(
                        viewport.width - px(inset::PANEL),
                        viewport.height - px(STATUS_H) - px(space::TIGHT),
                    ))
                    .snap_to_window_with_margin(px(inset::OVERLAY))
                    .child(panel),
            )
            .with_priority(gpui_base::POPUP_PRIORITY)
            .into_any_element(),
        )
    }

    /// The title and the version stamp of a release.
    fn notes_heading(&self, tokens: &Tokens, release: &Release) -> impl IntoElement {
        div()
            .flex()
            .items_baseline()
            .gap(px(space::RELATED))
            .child(
                div()
                    .text_role(TextRole::Title)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("about.notes.title")),
            )
            .child(
                div()
                    .font_family(MONO_FONT)
                    .text_size(ui::text_size(TextRole::Chip))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(stamp(release))),
            )
    }

    /// The release history on the About page: this build's notes open, the older ones folded under their version.
    pub(crate) fn about_notes(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let releases = releases();
        let (first, older) = releases.split_first()?;
        let mut history = div()
            .flex()
            .flex_col()
            .child(self.notes_heading(tokens, first))
            .child(div().pt(px(space::ROWS)).child(notes_body(tokens, first)));
        if !older.is_empty() {
            history = history.child(div().h(px(space::ROWS)));
        }
        for release in older {
            let open = self.notes.expanded.contains(&release.version);
            let version = release.version.clone();
            history = history.child(
                div()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(tokens.hairline)
                    .child(
                        ui::plain_button(SharedString::from(format!("notes-{}", release.version)))
                            .h(ui::height(ui::Control::ListRow))
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_start()
                            .gap(px(space::INSIDE))
                            .toggled(open)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                match this.notes.expanded.iter().position(|v| *v == version) {
                                    Some(at) => {
                                        this.notes.expanded.remove(at);
                                    }
                                    None => this.notes.expanded.push(version.clone()),
                                }
                                cx.notify();
                            }))
                            .child(ui::icon_sized(
                                if open {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                },
                                tokens.text_muted,
                                ui::Region::Indicator,
                            ))
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_size(ui::text_size(TextRole::Chip))
                                    .text_color(tokens.text)
                                    .child(SharedString::from(stamp(release))),
                            ),
                    )
                    .when(open, |row| {
                        row.child(div().pb(px(space::ROWS)).child(notes_body(tokens, release)))
                    }),
            );
        }
        Some(
            div()
                .pt(px(space::ROWS))
                .border_t_1()
                .border_color(tokens.hairline)
                .child(history),
        )
    }
}

/// A release's groups, each a muted label over its items.
fn notes_body(tokens: &Tokens, release: &Release) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(space::ROWS))
        .children(release.groups.iter().map(|(group, items)| {
            div()
                .flex()
                .flex_col()
                .gap(px(space::TIGHT))
                .child(
                    div()
                        .text_role(TextRole::Label)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tokens.text_muted)
                        .child(group_label(*group)),
                )
                .children(items.iter().map(|item| {
                    div()
                        .flex()
                        .gap(px(space::RELATED))
                        .text_role(TextRole::Body)
                        .child(div().flex_none().text_color(tokens.text_muted).child("•"))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(SharedString::from(item.clone())),
                        )
                }))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_language_reads() {
        let english = release_notes::parse(FILES[0].1).unwrap();
        for (code, text) in FILES {
            let releases = release_notes::parse(text).unwrap_or_else(|e| panic!("{code}: {e}"));
            for release in &releases {
                assert!(
                    english.iter().any(|r| r.version == release.version),
                    "{code} has notes for {} that English lacks",
                    release.version
                );
            }
        }
    }

    #[test]
    fn every_language_has_a_catalog() {
        for (code, _) in FILES {
            assert!(cardinal_i18n::languages().contains(&code), "{code}");
        }
    }

    #[test]
    fn a_first_run_announces_nothing_and_an_update_announces_once() {
        let fresh = arrive(None, false, "0.1.43", 100);
        assert!(!offered(&fresh, 100));
        let upgraded = arrive(None, true, "0.1.43", 100);
        assert!(offered(&upgraded, 100));
        let next = arrive(Some(&fresh), true, "0.1.44", 200);
        assert!(offered(&next, 200));
        let opened = Seen {
            opened: true,
            ..next
        };
        assert_eq!(arrive(Some(&opened), true, "0.1.44", 300), opened);
        assert!(!offered(&opened, 300));
    }

    #[test]
    fn the_notice_goes_away_after_three_days() {
        let seen = arrive(Some(&Seen::default()), true, "0.1.43", 0);
        assert!(offered(&seen, NOTICE_LIFE.as_secs() - 1));
        assert!(!offered(&seen, NOTICE_LIFE.as_secs()));
    }
}
