use cardinal_core::palette::ColorVision;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, Div, FontWeight, IntoElement, SharedString,
    Styled, Window,
};
use gpui_component::button::Button;
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::Sizable as _;
use gpui_kit_assets::IconName;

use super::Runner;
use crate::commands::Cmd;
use crate::io::{Accessibility, MotionPreference};
use crate::theme::Tokens;
use crate::themes::{Family, Mode, FAMILIES};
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

/// One settings row: the label, and under it an optional line of explanation, on the left and the control on the right.
fn row(
    tokens: &Tokens,
    label: &'static str,
    hint: Option<&'static str>,
    control: AnyElement,
) -> AnyElement {
    div()
        .min_h(px(44.0))
        .py(px(6.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .border_b_1()
        .border_color(tokens.hairline)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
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
        .child(div().flex_none().child(control))
        .into_any_element()
}

/// A heading with the rows of one group under it.
fn group(tokens: &Tokens, heading: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .pb(px(6.0))
                .border_b_1()
                .border_color(tokens.hairline)
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .children(rows)
        .into_any_element()
}

/// A segmented control of `width` pixels whose options are `labels`.
fn choice(
    tokens: &Tokens,
    id: &str,
    width: f32,
    labels: &[&str],
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .w(px(width))
        .child(ui::segmented(tokens, id, labels, selected, on_pick))
        .into_any_element()
}

/// A little sheet in the colors of a theme, for the theme list.
fn swatch(family: &Family, dark: bool) -> Div {
    let neutrals = family.neutrals(dark);
    let accent = family.accents.first().map_or(neutrals.accent, |a| {
        gpui::rgb(if dark { a.dark.accent } else { a.light.accent })
    });
    div()
        .flex_none()
        .size(px(16.0))
        .rounded(px(4.0))
        .bg(neutrals.sheet)
        .border_1()
        .border_color(neutrals.hairline_strong)
        .flex()
        .items_end()
        .justify_center()
        .pb(px(3.0))
        .child(div().w(px(8.0)).h(px(2.0)).rounded_full().bg(accent))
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
        let mode = choice(
            tokens,
            "settings-mode",
            250.0,
            &modes,
            mode_at,
            move |i, w, cx| {
                if let Some(mode) = Mode::ALL.get(i) {
                    run_mode(Cmd::Mode(*mode), w, cx);
                }
            },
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
                ui::plain_button(SharedString::from(format!("settings-accent-{id}")))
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
                    .tooltip(name)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_accent(id, window, cx)),
                    )
                    .child(div().size(px(18.0)).rounded_full().bg(color))
            })
            .collect();
        let accent_row = div()
            .py(px(10.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(12.5))
                    .child(tr!("settings.accent"))
                    .child(
                        div()
                            .text_color(tokens.text_muted)
                            .child(look.accent_def().label()),
                    ),
            )
            .child(div().flex().gap(px(6.0)).children(accents))
            .into_any_element();

        let background = div()
            .py(px(10.0))
            .child(field(
                tokens,
                tr!("settings.background"),
                Some(tr!("settings.background_hint")),
                self.background_picker(tokens, "settings-bg", cx),
            ))
            .into_any_element();

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(group(
                tokens,
                tr!("settings.interface"),
                vec![
                    row(tokens, tr!("settings.mode"), None, mode),
                    self.theme_select(tokens, cx),
                    accent_row,
                ],
            ))
            .child(group(tokens, tr!("settings.canvas"), vec![background]))
            .into_any_element()
    }

    /// The theme row: the current theme in a select that opens a list of light themes, then dark ones.
    fn theme_select(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let family = self.theme.appearance.family();
        let dark = tokens.dark;
        let workspace = cx.entity().downgrade();
        let current = self.theme.appearance.family;
        let button = Button::new("settings-theme")
            .outline()
            .small()
            .w(px(220.0))
            .h(px(28.0))
            .child(swatch(family, dark))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(SharedString::from(family.theme_name(dark))),
            )
            .child(ui::icon(IconName::ChevronDown, tokens.text_muted, 10.0))
            .dropdown_menu(move |menu, _, _| {
                let mut menu = menu.min_w(px(220.0));
                for (heading, entry_dark) in [
                    (tr!("settings.themes_light"), false),
                    (tr!("settings.themes_dark"), true),
                ] {
                    menu = menu.label(heading);
                    for family in FAMILIES.iter() {
                        let id = family.id;
                        let workspace = workspace.clone();
                        menu = menu.item(
                            PopupMenuItem::element(move |_, _| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(swatch(family, entry_dark))
                                    .child(SharedString::from(family.theme_name(entry_dark)))
                            })
                            .accessibility_label(family.theme_name(entry_dark))
                            .checked(id == current && entry_dark == dark)
                            .on_click(move |_, window, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    workspace.update(cx, |this, cx| {
                                        this.set_theme(id, entry_dark, window, cx)
                                    });
                                }
                            }),
                        );
                    }
                }
                menu.scrollable(true)
            });
        row(
            tokens,
            tr!("settings.family"),
            None,
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(4.0))
                .child(button)
                .into_any_element(),
        )
    }

    pub(super) fn settings_accessibility(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let access = self.settings.accessibility;
        let workspace = cx.entity().downgrade();
        let update = move |change: fn(&mut Accessibility), window: &mut Window, cx: &mut App| {
            if let Some(workspace) = workspace.upgrade() {
                workspace.update(cx, |this, cx| this.update_accessibility(change, window, cx));
            }
        };

        let visions = [
            tr!("settings.a11y.vision_standard"),
            tr!("settings.a11y.vision_protanopia"),
            tr!("settings.a11y.vision_deuteranopia"),
            tr!("settings.a11y.vision_tritanopia"),
        ];
        let vision_at = ColorVision::ALL
            .iter()
            .position(|v| *v == access.color_vision)
            .unwrap_or(0);
        let pick_vision = update.clone();
        let vision = choice(
            tokens,
            "settings-vision",
            340.0,
            &visions,
            vision_at,
            move |i, window, cx| {
                const SET: [fn(&mut Accessibility); 4] = [
                    |a| a.color_vision = ColorVision::Standard,
                    |a| a.color_vision = ColorVision::Protanopia,
                    |a| a.color_vision = ColorVision::Deuteranopia,
                    |a| a.color_vision = ColorVision::Tritanopia,
                ];
                if let Some(set) = SET.get(i) {
                    pick_vision(*set, window, cx);
                }
            },
        );
        let contrast_update = update.clone();
        let contrast = ui::switch(
            tokens,
            "settings-contrast",
            tr!("settings.a11y.contrast"),
            access.high_contrast,
            move |_, window, cx| {
                contrast_update(|a| a.high_contrast = !a.high_contrast, window, cx)
            },
        );

        let motions: Vec<&str> = MotionPreference::ALL.iter().map(|m| m.label()).collect();
        let motion_at = MotionPreference::ALL
            .iter()
            .position(|m| *m == access.motion)
            .unwrap_or(0);
        let pick_motion = update.clone();
        let motion = choice(
            tokens,
            "settings-motion",
            290.0,
            &motions,
            motion_at,
            move |i, window, cx| {
                const SET: [fn(&mut Accessibility); 3] = [
                    |a| a.motion = MotionPreference::System,
                    |a| a.motion = MotionPreference::Reduce,
                    |a| a.motion = MotionPreference::Full,
                ];
                if let Some(set) = SET.get(i) {
                    pick_motion(*set, window, cx);
                }
            },
        );

        let thick_update = update.clone();
        let thick = ui::switch(
            tokens,
            "settings-thick",
            tr!("settings.a11y.thick_lines"),
            access.thick_lines,
            move |_, window, cx| thick_update(|a| a.thick_lines = !a.thick_lines, window, cx),
        );
        let ring_update = update;
        let ring = ui::switch(
            tokens,
            "settings-focus-ring",
            tr!("settings.a11y.focus_ring"),
            access.focus_ring,
            move |_, window, cx| ring_update(|a| a.focus_ring = !a.focus_ring, window, cx),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(group(
                tokens,
                tr!("settings.a11y.group_colors"),
                vec![
                    row(
                        tokens,
                        tr!("settings.a11y.vision"),
                        (!access.color_vision.is_standard())
                            .then_some(tr!("settings.a11y.vision_hint")),
                        vision,
                    ),
                    row(tokens, tr!("settings.a11y.contrast"), None, contrast),
                ],
            ))
            .child(group(
                tokens,
                tr!("settings.a11y.group_motion"),
                vec![row(tokens, tr!("settings.a11y.motion"), None, motion)],
            ))
            .child(group(
                tokens,
                tr!("settings.a11y.group_size"),
                vec![
                    row(
                        tokens,
                        tr!("settings.a11y.thick_lines"),
                        Some(tr!("settings.a11y.thick_lines_hint")),
                        thick,
                    ),
                    row(tokens, tr!("settings.a11y.focus_ring"), None, ring),
                ],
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
        let dialects: Vec<&str> = cardinal_sql::Dialect::ALL
            .iter()
            .map(|d| d.label())
            .collect();
        let dialect_at = self
            .settings
            .sql_dialect
            .as_deref()
            .and_then(|name| {
                cardinal_sql::Dialect::ALL
                    .iter()
                    .position(|d| d.name() == name)
            })
            .unwrap_or(0);
        let ws = cx.entity().downgrade();
        let dialect = ui::segmented(
            tokens,
            "settings-dialect",
            &dialects,
            dialect_at,
            move |i, _, cx| {
                let Some(chosen) = cardinal_sql::Dialect::ALL.get(i) else {
                    return;
                };
                if let Some(ws) = ws.upgrade() {
                    ws.update(cx, |w, cx| {
                        w.settings.sql_dialect = Some(chosen.name().to_string());
                        w.settings.save();
                        cx.notify();
                    });
                }
            },
        );
        let recent = self.settings.recent.len();
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(switches(tr!("settings.saving"), vec![write_back]))
            .child(switches(tr!("settings.recovery"), vec![toggle]))
            .child(field(tokens, tr!("settings.sql_dialect"), None, dialect))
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
