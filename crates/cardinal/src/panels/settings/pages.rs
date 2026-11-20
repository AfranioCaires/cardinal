use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, SharedString, Styled};

use super::Runner;
use crate::commands::Cmd;
use crate::theme::Tokens;
use crate::themes::{Mode, FAMILIES};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// Autosave intervals offered, in seconds.
const INTERVALS: [u32; 4] = [10, 20, 60, 300];

/// A labelled control, with an optional line of explanation under the label.
fn field(
    tokens: &Tokens,
    label: &'static str,
    hint: Option<&'static str>,
    control: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .flex_col()
                .child(div().text_size(px(12.5)).child(label))
                .children(hint.map(|h| {
                    div()
                        .text_size(px(11.5))
                        .text_color(tokens.text_muted)
                        .child(h)
                })),
        )
        .child(control)
        .into_any_element()
}

/// A group of switches under a small heading.
fn switches(heading: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().pb(px(4.0)).text_size(px(12.5)).child(heading))
        .children(rows)
        .into_any_element()
}

fn interval_label(secs: u32) -> String {
    match secs {
        s if s < 60 => format!("{s} s"),
        s => format!("{} min", s / 60),
    }
}

impl Workspace {
    pub(super) fn settings_appearance(
        &self,
        tokens: &Tokens,
        run: &Runner,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = self.theme.appearance.clone();
        let modes: Vec<&str> = Mode::ALL.iter().map(|m| m.name()).collect();
        let mode_at = Mode::ALL.iter().position(|m| *m == look.mode).unwrap_or(0);
        let run_mode = run.clone();
        let mode = ui::segmented(tokens, "settings-mode", &modes, mode_at, move |i, w, cx| {
            run_mode(Cmd::Mode(Mode::ALL[i]), w, cx)
        });

        let names: Vec<&str> = FAMILIES.iter().map(|f| f.name).collect();
        let fam_at = FAMILIES
            .iter()
            .position(|f| f.id == look.family)
            .unwrap_or(0);
        let run_family = run.clone();
        let family = ui::segmented(
            tokens,
            "settings-family",
            &names,
            fam_at,
            move |i, w, cx| run_family(Cmd::Family(FAMILIES[i].id), w, cx),
        );

        let current = look.accent_def().id;
        let accents: Vec<_> = look
            .family()
            .accents
            .iter()
            .map(|a| {
                let id = a.id;
                let color = gpui::rgb(if tokens.dark {
                    a.dark.accent
                } else {
                    a.light.accent
                });
                let on = id == current;
                let name = a.label();
                div()
                    .id(SharedString::from(format!("settings-accent-{id}")))
                    .size(px(26.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(if on {
                        color
                    } else {
                        gpui::transparent_black().into()
                    })
                    .cursor_pointer()
                    .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(name).build(w, cx))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_accent(id, window, cx)),
                    )
                    .child(div().size(px(18.0)).rounded_full().bg(color))
            })
            .collect();

        let background = self.background_picker(tokens, "settings-bg", cx);

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(field(tokens, tr!("settings.mode"), None, mode))
            .child(field(tokens, tr!("settings.family"), None, family))
            .child(field(
                tokens,
                tr!("settings.accent"),
                None,
                div()
                    .flex()
                    .gap(px(6.0))
                    .children(accents)
                    .into_any_element(),
            ))
            .child(field(
                tokens,
                tr!("settings.background"),
                Some(tr!("settings.background_hint")),
                background,
            ))
            .into_any_element()
    }

    pub(super) fn settings_editing(
        &self,
        tokens: &Tokens,
        run: &Runner,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let switch = |id: &'static str, label: &'static str, on: bool, cmd: Cmd| {
            let run_toggle = run.clone();
            ui::toggle(tokens, id, label, on, true, move |_, w, cx| {
                run_toggle(cmd.clone(), w, cx)
            })
        };
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(switches(
                tr!("settings.canvas"),
                vec![
                    switch(
                        "settings-snap",
                        tr!("settings.snap"),
                        !self.settings.snap_off,
                        Cmd::Snap,
                    ),
                    switch(
                        "settings-minimap",
                        tr!("settings.minimap"),
                        !self.settings.hide_minimap,
                        Cmd::Minimap,
                    ),
                    switch(
                        "settings-pins",
                        tr!("settings.pins"),
                        !self.settings.hide_pins,
                        Cmd::Pins,
                    ),
                ],
            ))
            .child(field(
                tokens,
                tr!("settings.rail"),
                Some(tr!("settings.rail_hint")),
                self.rail_mode_picker(tokens, "settings-rail", cx),
            ))
            .into_any_element()
    }

    pub(super) fn settings_files(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let on = !self.settings.autosave_off;
        let ws = cx.entity().downgrade();
        let toggle = ui::toggle(
            tokens,
            "settings-autosave",
            tr!("settings.autosave"),
            on,
            true,
            move |_, _, cx| {
                if let Some(ws) = ws.upgrade() {
                    ws.update(cx, |w, cx| {
                        w.settings.autosave_off = !w.settings.autosave_off;
                        w.settings.save();
                        cx.notify();
                    });
                }
            },
        );
        let write_back = ui::toggle(
            tokens,
            "settings-write-back",
            tr!("settings.write_back"),
            !self.settings.write_back_off,
            true,
            {
                let ws = cx.entity().downgrade();
                move |_, _, cx| {
                    if let Some(ws) = ws.upgrade() {
                        ws.update(cx, |w, cx| {
                            w.settings.write_back_off = !w.settings.write_back_off;
                            w.settings.save();
                            cx.notify();
                        });
                    }
                }
            },
        );
        let labels: Vec<String> = INTERVALS.iter().map(|s| interval_label(*s)).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let every = self.settings.autosave_interval();
        let at = INTERVALS.iter().position(|s| *s == every).unwrap_or(1);
        let ws = cx.entity().downgrade();
        let interval = ui::segmented(tokens, "settings-interval", &refs, at, move |i, _, cx| {
            if let Some(ws) = ws.upgrade() {
                ws.update(cx, |w, cx| {
                    w.settings.autosave_secs = INTERVALS[i];
                    w.settings.save();
                    cx.notify();
                });
            }
        });
        let recent = self.settings.recent.len();
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(switches(tr!("settings.saving"), vec![write_back]))
            .child(switches(tr!("settings.recovery"), vec![toggle]))
            .when(on, |d| {
                d.child(field(
                    tokens,
                    tr!("settings.autosave_every"),
                    Some(tr!("settings.autosave_hint")),
                    interval,
                ))
            })
            .child(field(
                tokens,
                tr!("settings.recent"),
                None,
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.5))
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(cardinal_i18n::tr_n!(
                                "settings.recent_count",
                                recent
                            ))),
                    )
                    .child(
                        ui::button_if(
                            tokens,
                            "settings-clear-recent",
                            tr!("settings.clear_recent"),
                            Kind::Quiet,
                            recent > 0,
                        )
                        .h(px(28.0))
                        .px(px(12.0))
                        .when(recent > 0, |b| {
                            b.on_click(cx.listener(|this, _, _, cx| {
                                this.settings.recent.clear();
                                this.settings.save();
                                cx.notify();
                            }))
                        }),
                    )
                    .into_any_element(),
            ))
            .into_any_element()
    }

    pub(super) fn settings_general(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let language = self.language_cards(tokens, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(field(
                tokens,
                tr!("settings.language"),
                Some(tr!("settings.language_hint")),
                language,
            ))
            .into_any_element()
    }

    /// Version, updates, platform and license; the same content as the about dialog.
    pub(super) fn settings_about(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.about_header(tokens))
            .children(
                self.about_updates(tokens, cx)
                    .map(|u| div().mx(px(-24.0)).child(u)),
            )
            .child(self.about_details(tokens))
            .child(self.about_links(tokens, cx))
            .into_any_element()
    }
}
