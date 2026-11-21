//! The status bar: diagram kind, imported-file notice, backup age, zoom (click to fit) and the transient message set by `Workspace::say`.
use crate::workspace::*;
use cardinal_i18n::{tr, tr_n};
use std::time::Duration;

use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::theme::{self, Tokens, STATUS_H};

impl Workspace {
    /// Renders the bar. A status message disappears after 8 seconds, except errors, which stay until replaced.
    pub(crate) fn render_status(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let doc = self.doc();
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
                    .child(SharedString::from(doc.diagram.kind.label().to_string())),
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
        if let Some((msg, tone, at)) = &self.status {
            if at.elapsed() < Duration::from_secs(8) || *tone == Tone::Error {
                let col = match tone {
                    Tone::Error => tokens.danger,
                    Tone::Ok => tokens.success,
                    Tone::Info => tokens.text,
                };
                left = left.child(
                    div()
                        .min_w(px(0.0))
                        .text_color(col)
                        .truncate()
                        .child(SharedString::from(msg.clone())),
                );
            }
        }
        #[cfg(not(target_family = "wasm"))]
        if let Some(count) = doc.and_then(|d| d.conflicts.as_ref()).map(|c| c.count) {
            let hov = tokens.hover;
            let action = |id: &'static str, label: String| {
                div()
                    .id(id)
                    .flex_none()
                    .whitespace_nowrap()
                    .px(px(6.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .text_color(tokens.accent_text)
                    .child(SharedString::from(label))
            };
            left = left
                .child(
                    div()
                        .id("disk-conflicts")
                        .flex_none()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .text_color(tokens.warning)
                        .child(SharedString::from(tr_n!("workspace.disk_conflicts", count)))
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
        if let Some(doc) = doc {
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
            let hov = tokens.hover;
            let snap_on = !self.settings.snap_off;
            right = right.child(
                div()
                    .id("snap")
                    .h(px(18.0))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .text_color(if snap_on {
                        tokens.accent_text
                    } else {
                        tokens.text_muted
                    })
                    .child(crate::ui::icon(
                        gpui_kit_assets::IconName::Magnet,
                        if snap_on {
                            tokens.accent_text
                        } else {
                            tokens.text_faint
                        },
                        12.0,
                    ))
                    .child(if snap_on {
                        tr!("shell.snap_on")
                    } else {
                        tr!("shell.snap_off")
                    })
                    .tooltip(move |w, cx| {
                        gpui_component::tooltip::Tooltip::new(if snap_on {
                            tr!("shell.snap_on_tip")
                        } else {
                            tr!("shell.snap_off_tip")
                        })
                        .build(w, cx)
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_snap(cx))),
            );
            right = right.child(
                div()
                    .id("zoom")
                    .px(px(6.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .font_family(theme::MONO_FONT)
                    .text_color(tokens.text)
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new(tr!("shell.fit_tip")).build(w, cx)
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_fit(cx)))
                    .child(SharedString::from(format!("{:.0}%", doc.zoom * 100.0))),
            );
        }
        div()
            .h(px(STATUS_H))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .px(px(10.0))
            .bg(tokens.chrome)
            .border_t_1()
            .border_color(tokens.hairline)
            .text_size(px(11.5))
            .child(left)
            .child(right)
    }
}
