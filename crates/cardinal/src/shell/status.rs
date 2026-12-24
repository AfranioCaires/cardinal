//! The status bar on the kit's `StatusBar`: diagram kind, imported-file notice, backup age, zoom (click to fit) and the transient message set by `Workspace::say`, which a `LiveRegion` announces to screen readers.
use crate::theme::tokens::{inset, space};
use crate::ui;
use crate::ui::Face as _;
use crate::workspace::*;
use cardinal_i18n::{tr, tr_n};

use gpui::{
    div, prelude::*, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled,
    WeakEntity,
};
use gpui_component::live_region::LiveRegion;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::popover::Popover;
use gpui_component::status_bar::StatusBar;
use gpui_component::Sizable;
use gpui_kit_assets::IconName;

use crate::theme::{self, Tokens, STATUS_H};
use std::path::Path;

/// Widest the failure's text grows in the bar before it is cut short.
const FAILURE_W: f32 = 360.0;
/// Width of the failure popover.
const CARD_W: f32 = 380.0;
/// Tallest the failure's text is before it scrolls.
const CARD_TEXT_H: f32 = 240.0;

impl Workspace {
    /// Renders the bar. A status message disappears after [`STATUS_TTL`], an error after [`STATUS_ERROR_TTL`].
    pub(crate) fn render_status(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let doc = self.doc();
        let paper = doc.and_then(|d| d.paper());
        let presentation = doc.and_then(|d| d.presentation());
        let mut left = div()
            .flex()
            .items_center()
            .gap(px(space::GROUPS))
            .min_w(px(0.0))
            .overflow_hidden();
        if let Some(doc) = doc {
            left = left.child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(match (paper, presentation) {
                        (Some(_), _) => tr!("paper.kind").to_string(),
                        (_, Some(_)) => tr!("slides.kind").to_string(),
                        _ => doc.diagram.kind.label().to_string(),
                    })),
            );
            if let Some(import_origin) = &doc.imported {
                left = left.child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .px(px(inset::CONTROL))
                        .rounded(ui::radius(ui::Component::Chip))
                        .bg(tokens.recessed)
                        .text_color(tokens.text_muted)
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .child(SharedString::from(import_origin.label.clone())),
                );
            }
            let count = doc.selection.len();
            let one = match doc.selection[..] {
                [id] => doc.diagram.get(id),
                _ => None,
            };
            let label = match one {
                Some(element) => {
                    let name = element.text.trim().lines().next().unwrap_or("").trim();
                    let owner = doc
                        .diagram
                        .attribute_owner(element.id)
                        .and_then(|o| doc.diagram.get(o))
                        .map(|o| tr!("shell.owner_suffix", name = o.text.trim()))
                        .unwrap_or_default();
                    let what = element.kind.label();
                    if name.is_empty() || name.eq_ignore_ascii_case(what) {
                        Some(format!("{what}{owner}"))
                    } else {
                        Some(format!("{what} {name}{owner}"))
                    }
                }
                None if count > 1 => Some(tr!("shell.selected_n", n = count)),
                None => None,
            };
            let label = match (paper, presentation) {
                (Some(paper), _) => self.paper_selection_label(paper),
                (_, Some(_)) => self
                    .slide_index()
                    .map(|index| tr!("slides.slide_selected", n = index + 1)),
                _ => label,
            };
            if let Some(label) = label {
                left = left.child(
                    div()
                        .min_w(px(0.0))
                        .text_color(tokens.text_muted)
                        .truncate()
                        .child(SharedString::from(label)),
                );
            }
        }
        let (message, tone) = self.status_shown().unwrap_or((String::new(), Tone::Info));
        let tone_color = match tone {
            Tone::Error => tokens.danger,
            Tone::Ok => tokens.success,
            Tone::Info => tokens.text,
        };
        let mark = match tone {
            Tone::Ok => Some(IconName::Check),
            Tone::Error => Some(IconName::TriangleAlert),
            Tone::Info => None,
        };
        let announcement = LiveRegion::new("status-message", message.clone())
            .min_w(px(0.0))
            .text_color(tone_color)
            .truncate()
            .when(message.is_empty(), |region| region.absolute());
        let announcement = if tone == Tone::Error {
            announcement.assertive()
        } else {
            announcement
        };
        if let Some(failure) = self.render_failure(tokens, cx) {
            left = left.child(failure);
        }
        #[cfg(not(target_family = "wasm"))]
        let written = self.status_path.clone().filter(|_| !message.is_empty());
        left = left.child(
            div()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap(px(space::INSIDE))
                .children(
                    mark.filter(|_| !message.is_empty())
                        .map(|mark| ui::icon_sized(mark, tone_color, ui::Region::StatusBar)),
                )
                .child(announcement),
        );
        #[cfg(not(target_family = "wasm"))]
        if let Some(path) = written {
            left = left.child(
                ui::control(
                    "status-reveal",
                    ui::ButtonVariant::Ghost,
                    ui::ButtonSize::Small,
                )
                .flex_none()
                .text_color(tokens.text_muted)
                .small_caption(tr!("start.show_in_folder").to_string())
                .on_click(move |_, _, cx| reveal(&path, cx)),
            );
        }
        if tone == Tone::Error && !message.is_empty() {
            let details = message;
            left = left.child(
                ui::control(
                    "status-copy",
                    ui::ButtonVariant::Ghost,
                    ui::ButtonSize::Small,
                )
                .text_color(tokens.text_muted)
                .small_caption(tr!("shell.copy_details").to_string())
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(details.clone()));
                    this.say(said!(tr!("shell.details_copied")), Tone::Ok);
                    cx.notify();
                })),
            );
        }
        #[cfg(not(target_family = "wasm"))]
        if let Some(count) = doc.and_then(|d| d.conflicts.as_ref()).map(|c| c.count) {
            let action = |id: &'static str, label: String| {
                ui::control(id, ui::ButtonVariant::Ghost, ui::ButtonSize::Small)
                    .text_color(tokens.accent_text)
                    .small_caption(label)
            };
            left = left
                .child(
                    ui::control(
                        "disk-conflicts",
                        ui::ButtonVariant::Ghost,
                        ui::ButtonSize::Small,
                    )
                    .text_color(tokens.warning)
                    .small_caption(tr_n!("workspace.disk_conflicts", count))
                    .on_click(cx.listener(|this, _, _, cx| this.show_conflicts(cx))),
                )
                .child(
                    action("disk-reload", tr!("workspace.use_disk").to_string())
                        .on_click(cx.listener(|this, _, _, cx| this.use_disk_side(cx))),
                )
                .child(
                    action("disk-keep", tr!("workspace.keep_mine").to_string())
                        .on_click(cx.listener(|this, _, _, cx| this.keep_mine(cx))),
                );
        }
        let mut right = div()
            .flex()
            .items_center()
            .gap(px(space::GROUPS))
            .flex_none();
        if self.notes_offered() {
            right = right.child(self.render_notes_notice(tokens, cx));
        }
        if let Some(presentation) = presentation {
            let minutes =
                cardinal_core::presentation::navigate::total_seconds(presentation).div_ceil(60);
            right = right
                .child(if doc.is_some_and(|d| d.dirty) {
                    tr!("paper.unsaved")
                } else {
                    tr!("paper.saved")
                })
                .child(
                    div()
                        .text_color(tokens.text_muted)
                        .child(SharedString::from(format!(
                            "{} · {}",
                            tr_n!("slides.count", presentation.slides.len()),
                            tr!("slides.minutes", n = minutes)
                        ))),
                )
                .child(
                    div()
                        .font_family(theme::MONO_FONT)
                        .child(SharedString::from(format!(
                            "{:.0}%",
                            self.stage_zoom() * 100.0
                        ))),
                );
        } else if let Some(paper) = paper {
            let pages = self.current_layout().map_or(0, |l| l.pages.len());
            let page = (self.paper_current_page() + 1).min(pages.max(1));
            let zoom = self.paper.zoom;
            let workspace = cx.entity().downgrade();
            right = right
                .child(if self.paper_laying_out() {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::INSIDE))
                        .child(
                            gpui_component::spinner::Spinner::new()
                                .xsmall()
                                .color(tokens.text_muted.into()),
                        )
                        .child(tr!("paper.laying_out"))
                        .into_any_element()
                } else {
                    div()
                        .child(if doc.is_some_and(|d| d.dirty) {
                            tr!("paper.unsaved")
                        } else {
                            tr!("paper.saved")
                        })
                        .into_any_element()
                })
                .when(pages > 0, |row| {
                    row.child(SharedString::from(tr!(
                        "paper.page_of",
                        page = page,
                        pages = pages
                    )))
                })
                .child(SharedString::from(tr_n!("paper.words", paper.word_count())))
                .child(
                    ui::control(
                        "paper-zoom",
                        ui::ButtonVariant::Ghost,
                        ui::ButtonSize::Small,
                    )
                    .font_family(theme::MONO_FONT)
                    .text_color(tokens.text)
                    .small_caption(format!("{:.0}%", zoom * 100.0))
                    .accessibility_label(tr!("paper.zoom"))
                    .dropdown_menu(move |menu, _, _| {
                        crate::paper::ZOOM_LEVELS
                            .into_iter()
                            .fold(menu, |menu, level| {
                                let workspace = workspace.clone();
                                menu.item(
                                    gpui_component::menu::PopupMenuItem::new(format!(
                                        "{:.0}%",
                                        level * 100.0
                                    ))
                                    .checked((level - zoom).abs() < 0.01)
                                    .on_click(
                                        move |_, _, cx| {
                                            if let Some(workspace) = workspace.upgrade() {
                                                workspace.update(cx, |this, cx| {
                                                    this.set_paper_zoom(level, cx)
                                                });
                                            }
                                        },
                                    ),
                                )
                            })
                    }),
                );
        } else if let Some(doc) = doc {
            if let Some(at) = self.last_autosave.filter(|_| doc.dirty) {
                let secs = at.elapsed().as_secs();
                right = right.child(
                    div()
                        .text_color(tokens.text_muted)
                        .child(SharedString::from(if secs < 60 {
                            tr!("shell.backup_now").to_string()
                        } else {
                            tr!("shell.backup_ago", n = secs / 60)
                        })),
                );
            }
            let count = doc
                .diagram
                .elements
                .iter()
                .filter(|e| !e.kind.is_connector())
                .count();
            right = right.child(
                div()
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(tr_n!("shell.elements", count))),
            );
            let snap_on = !self.settings.snap_off;
            right = right
                .child(
                    ui::control("snap", ui::ButtonVariant::Ghost, ui::ButtonSize::Small)
                        .text_color(if snap_on {
                            tokens.text
                        } else {
                            tokens.text_muted
                        })
                        .child(ui::glyph(
                            gpui_kit_assets::IconName::Magnet,
                            ui::Region::StatusBar,
                        ))
                        .small_caption(if snap_on {
                            tr!("shell.snap_on")
                        } else {
                            tr!("shell.snap_off")
                        })
                        .toggled(snap_on)
                        .tooltip(if snap_on {
                            tr!("shell.snap_on_tip")
                        } else {
                            tr!("shell.snap_off_tip")
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_snap(cx))),
                )
                .child(
                    ui::control("zoom", ui::ButtonVariant::Ghost, ui::ButtonSize::Small)
                        .font_family(theme::MONO_FONT)
                        .text_color(tokens.text)
                        .small_caption(format!("{:.0}%", doc.zoom * 100.0))
                        .tooltip(tr!("shell.fit_tip"))
                        .on_click(cx.listener(|this, _, _, cx| this.zoom_fit(cx))),
                );
        }
        StatusBar::new()
            .h(px(STATUS_H))
            .flex_none()
            .px(px(inset::PANEL))
            .py_0()
            .gap(px(space::GROUPS))
            .text_size(ui::text_size(ui::TextRole::Label))
            .text_color(tokens.text_muted)
            .bg(tokens.chrome)
            .border_color(tokens.hairline)
            .left(left)
            .right(right)
    }

    /// The failure that stays in the bar: its first words, the popover with all of it, and the button that drops it.
    fn render_failure(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let failure = self.failure.as_ref()?;
        let message = failure.message.text()?;
        let path = failure.path.clone();
        let workspace = cx.entity().downgrade();
        let copier = workspace.clone();
        let announcement = LiveRegion::new("status-failure", message.clone())
            .min_w(px(0.0))
            .max_w(px(FAILURE_W))
            .text_color(tokens.danger)
            .truncate()
            .assertive();
        let tokens = *tokens;
        let details = Popover::new("status-failure-details")
            .anchor(gpui::Anchor::BottomLeft)
            .open(self.failure_open)
            .on_open_change(move |open, _, cx| {
                let open = *open;
                if let Some(workspace) = workspace.upgrade() {
                    workspace.update(cx, |this, cx| {
                        this.failure_open = open;
                        cx.notify();
                    });
                }
            })
            .trigger(
                ui::control(
                    "status-failure-open",
                    ui::ButtonVariant::Ghost,
                    ui::ButtonSize::Small,
                )
                .text_color(tokens.text_muted)
                .small_caption(tr!("shell.details").to_string()),
            )
            .content(move |_, _, _| {
                failure_card(&tokens, &message, path.as_deref(), copier.clone())
            });
        Some(
            div()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap(px(space::INSIDE))
                .child(ui::icon_sized(
                    IconName::TriangleAlert,
                    tokens.danger,
                    ui::Region::StatusBar,
                ))
                .child(announcement)
                .child(div().flex_none().child(details))
                .child(
                    ui::small_icon_button("status-failure-dismiss", IconName::X)
                        .accessibility_label(tr!("shell.dismiss"))
                        .tooltip(tr!("shell.dismiss"))
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_failure(cx))),
                )
                .into_any_element(),
        )
    }
}

/// The whole message of a failure, its file and what can be done with them.
fn failure_card(
    tokens: &Tokens,
    message: &str,
    path: Option<&Path>,
    workspace: WeakEntity<Workspace>,
) -> AnyElement {
    let shown = path.map(|path| path.display().to_string());
    let copied = match &shown {
        Some(path) => format!("{message}\n{path}"),
        None => message.to_string(),
    };
    let actions = div().flex().justify_end().gap(px(space::RELATED)).child(
        ui::button(
            tokens,
            "status-failure-copy",
            tr!("shell.copy_details"),
            ui::Kind::Quiet,
        )
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()));
            if let Some(workspace) = workspace.upgrade() {
                workspace.update(cx, |this, cx| {
                    this.say(said!(tr!("shell.details_copied")), Tone::Ok);
                    cx.notify();
                });
            }
        }),
    );
    #[cfg(not(target_family = "wasm"))]
    let actions = actions.when_some(path.map(Path::to_path_buf), |actions, path| {
        actions.child(
            ui::button(
                tokens,
                "status-failure-reveal",
                tr!("start.show_in_folder"),
                ui::Kind::Quiet,
            )
            .on_click(move |_, _, cx| reveal(&path, cx)),
        )
    });
    div()
        .w(px(CARD_W))
        .p(px(inset::CARD))
        .flex()
        .flex_col()
        .gap(px(space::GROUPS))
        .child(
            div()
                .id("status-failure-text")
                .max_h(px(CARD_TEXT_H))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(space::LABEL))
                .text_size(ui::text_size(ui::TextRole::Body))
                .child(
                    div()
                        .text_color(tokens.text)
                        .child(SharedString::from(message.to_string())),
                )
                .children(shown.map(|path| {
                    div()
                        .text_color(tokens.text_muted)
                        .child(SharedString::from(path))
                })),
        )
        .child(actions)
        .into_any_element()
}

/// Selects `path` in the file manager, or opens its folder when the file was never written.
#[cfg(not(target_family = "wasm"))]
fn reveal(path: &Path, cx: &mut gpui::App) {
    if path.exists() {
        cx.reveal_path(path);
    } else if let Some(folder) = path.parent().filter(|folder| folder.is_dir()) {
        cx.open_with_system(folder);
    }
}
