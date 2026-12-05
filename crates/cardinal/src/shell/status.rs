//! The status bar on the kit's `StatusBar`: diagram kind, imported-file notice, backup age, zoom (click to fit) and the transient message set by `Workspace::say`, which a `LiveRegion` announces to screen readers.
use crate::workspace::*;
use cardinal_i18n::{tr, tr_n};
use std::time::Duration;

use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, SharedString, Styled};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::live_region::LiveRegion;
use gpui_component::status_bar::StatusBar;
use gpui_component::{Icon, Sizable};

use crate::theme::{self, Tokens, STATUS_H};

impl Workspace {
    /// Renders the bar. A status message disappears after 8 seconds, except errors, which stay until replaced.
    pub(crate) fn render_status(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let doc = self.doc();
        let paper = doc.and_then(|d| d.paper());
        let mut left = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .min_w(px(0.0))
            .overflow_hidden();
        if let Some(doc) = doc {
            left = left.child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(match paper {
                        Some(_) => tr!("paper.kind").to_string(),
                        None => doc.diagram.kind.label().to_string(),
                    })),
            );
            if let Some(import_origin) = &doc.imported {
                left = left.child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .px(px(6.0))
                        .rounded(px(3.0))
                        .bg(tokens.accent_wash)
                        .text_color(tokens.accent_text)
                        .text_size(px(11.0))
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
                    let edit = if self.settings.side_hidden {
                        tr!("shell.enter_edits")
                    } else {
                        ""
                    };
                    let what = element.kind.label();
                    if name.is_empty() || name.eq_ignore_ascii_case(what) {
                        Some(format!("{what}{owner}{edit}"))
                    } else {
                        Some(format!("{what} {name}{owner}{edit}"))
                    }
                }
                None if count > 1 => Some(tr!("shell.selected_n", n = count)),
                None => None,
            };
            if let Some(label) = label.filter(|_| paper.is_none()) {
                left = left.child(
                    div()
                        .min_w(px(0.0))
                        .text_color(tokens.text_muted)
                        .truncate()
                        .child(SharedString::from(label)),
                );
            }
        }
        let shown = self
            .status
            .as_ref()
            .filter(|(_, tone, at)| at.elapsed() < Duration::from_secs(8) || *tone == Tone::Error);
        let (message, tone) = shown.map_or((String::new(), Tone::Info), |(msg, tone, _)| {
            (msg.clone(), *tone)
        });
        let tone_color = match tone {
            Tone::Error => tokens.danger,
            Tone::Ok => tokens.success,
            Tone::Info => tokens.text,
        };
        let announcement = LiveRegion::new("status-message", message.clone())
            .min_w(px(0.0))
            .text_color(tone_color)
            .truncate()
            .when(message.is_empty(), |region| region.absolute());
        left = left.child(if tone == Tone::Error {
            announcement.assertive()
        } else {
            announcement
        });
        #[cfg(not(target_family = "wasm"))]
        if let Some(count) = doc.and_then(|d| d.conflicts.as_ref()).map(|c| c.count) {
            let action = |id: &'static str, label: String| {
                Button::new(id)
                    .ghost()
                    .xsmall()
                    .compact()
                    .text_color(tokens.accent_text)
                    .label(label)
            };
            left = left
                .child(
                    Button::new("disk-conflicts")
                        .ghost()
                        .xsmall()
                        .compact()
                        .text_color(tokens.warning)
                        .label(tr_n!("workspace.disk_conflicts", count))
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
        let mut right = div().flex().items_center().gap(px(12.0)).flex_none();
        if let Some(paper) = paper {
            let layout = self.current_layout();
            let pages = layout.map_or(0, |l| l.pages.len());
            let page = self
                .paper
                .selected
                .zip(layout)
                .and_then(|(block, layout)| layout.page_of(block))
                .map_or(1, |page| page + 1)
                .min(pages.max(1));
            right = right
                .when(pages > 0, |row| {
                    row.child(SharedString::from(tr!(
                        "paper.page_of",
                        page = page,
                        pages = pages
                    )))
                })
                .child(SharedString::from(tr_n!("paper.words", paper.word_count())))
                .child(
                    div()
                        .font_family(theme::MONO_FONT)
                        .text_color(tokens.text)
                        .child(format!("{:.0}%", crate::paper::ZOOM_PERCENT)),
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
                    Button::new("snap")
                        .ghost()
                        .xsmall()
                        .compact()
                        .text_color(if snap_on {
                            tokens.accent_text
                        } else {
                            tokens.text_muted
                        })
                        .icon(Icon::new(gpui_kit_assets::IconName::Magnet).size(px(12.0)))
                        .label(if snap_on {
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
                    Button::new("zoom")
                        .ghost()
                        .xsmall()
                        .compact()
                        .font_family(theme::MONO_FONT)
                        .text_color(tokens.text)
                        .label(format!("{:.0}%", doc.zoom * 100.0))
                        .tooltip(tr!("shell.fit_tip"))
                        .on_click(cx.listener(|this, _, _, cx| this.zoom_fit(cx))),
                );
        }
        StatusBar::new()
            .h(px(STATUS_H))
            .flex_none()
            .px(px(10.0))
            .py(px(0.0))
            .gap(px(12.0))
            .text_size(px(11.5))
            .text_color(tokens.text_muted)
            .bg(tokens.chrome)
            .border_color(tokens.hairline)
            .left(left)
            .right(right)
    }
}
