use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_16, SPACE_2, SPACE_20, SPACE_4, SPACE_8};
use cardinal_core::palette::ColorVision;
use cardinal_i18n::{tr, tr_n};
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

/// How close, in turns of the color wheel, an accent may sit to the error color before it is called out.
const ERROR_HUE_GAP: f32 = 0.085;

/// True when `accent` is a saturated color within [`ERROR_HUE_GAP`] of `danger`, so a selection in it could be read
/// as an error.
pub(super) fn reads_like_error(accent: gpui::Rgba, danger: gpui::Rgba) -> bool {
    let (accent, danger): (gpui::Hsla, gpui::Hsla) = (accent.into(), danger.into());
    let gap = (accent.h - danger.h).abs();
    accent.s > 0.4 && danger.s > 0.4 && gap.min(1.0 - gap) < ERROR_HUE_GAP
}

fn interval_label(secs: u32) -> String {
    match secs {
        s if s < 60 => tr_n!("settings.every_seconds", s),
        s => tr_n!("settings.every_minutes", s / 60),
    }
}

/// One settings row: the label, and under it an optional line of explanation, on the left and the control on the right.
fn row(
    tokens: &Tokens,
    label: impl Into<SharedString>,
    hint: Option<&'static str>,
    control: AnyElement,
) -> AnyElement {
    detailed_row(tokens, label, hint.map(SharedString::from), control)
}

/// A [`row`] whose line of explanation is computed.
fn detailed_row(
    tokens: &Tokens,
    label: impl Into<SharedString>,
    hint: Option<SharedString>,
    control: AnyElement,
) -> AnyElement {
    div()
        .min_h(px(48.0))
        .py(px(SPACE_8))
        .flex()
        .items_center()
        .gap(px(SPACE_20))
        .border_t_1()
        .border_color(tokens.hairline)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Body))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label.into()),
                )
                .children(hint.map(|h| {
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text_muted)
                        .child(h)
                })),
        )
        .child(div().flex_none().child(control))
        .into_any_element()
}

/// A block under a row-style label whose control takes the whole width, such as the swatches or the cards.
fn stacked(
    tokens: &Tokens,
    label: impl Into<SharedString>,
    side: Option<SharedString>,
    control: AnyElement,
) -> AnyElement {
    div()
        .pt(px(SPACE_12))
        .pb(px(SPACE_12))
        .flex()
        .flex_col()
        .gap(px(SPACE_10))
        .border_t_1()
        .border_color(tokens.hairline)
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(ui::text_size(ui::TextRole::Body))
                .font_weight(FontWeight::MEDIUM)
                .child(label.into())
                .children(side.map(|text| {
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(tokens.text_muted)
                        .child(text)
                })),
        )
        .child(control)
        .into_any_element()
}

/// A heading with the rows of one group under it. The first group of a page cancels the top margin.
fn group(_: &Tokens, heading: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .pt(px(SPACE_20))
                .pb(px(SPACE_4))
                .text_size(ui::text_size(ui::TextRole::Body))
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .children(rows)
        .into_any_element()
}

/// The groups of a page, which start 18 pixels higher than their own top margin.
fn page(groups: Vec<AnyElement>) -> AnyElement {
    div()
        .mt(px(-18.0))
        .flex()
        .flex_col()
        .children(groups)
        .into_any_element()
}

/// A closed list of values as a button showing the current one that opens a menu of all of them; `on_pick` gets the
/// chosen index.
fn select(
    tokens: &Tokens,
    id: &'static str,
    width: f32,
    current: SharedString,
    options: Vec<(SharedString, bool)>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_pick = std::rc::Rc::new(on_pick);
    Button::new(id)
        .outline()
        .small()
        .w(px(width))
        .h(ui::height(ui::Control::Button))
        .accessibility_label(current.clone())
        .child(div().flex_1().truncate().text_left().child(current))
        .child(ui::icon_sized(
            IconName::ChevronDown,
            tokens.text_muted,
            ui::IconSize::Small,
        ))
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu.min_w(px(width));
            for (index, (label, chosen)) in options.iter().enumerate() {
                let on_pick = on_pick.clone();
                menu = menu.item(
                    PopupMenuItem::new(label.clone())
                        .checked(*chosen)
                        .on_click(move |_, window, cx| on_pick(index, window, cx)),
                );
            }
            menu
        })
        .into_any_element()
}

/// An on/off switch that flips `change` on the settings and saves them.
fn settings_switch(
    tokens: &Tokens,
    cx: &mut Context<Workspace>,
    id: &'static str,
    label: &'static str,
    on: bool,
    change: fn(&mut crate::io::Settings),
) -> AnyElement {
    let workspace = cx.entity().downgrade();
    ui::switch(tokens, id, label, on, move |_, _, cx| {
        if let Some(workspace) = workspace.upgrade() {
            workspace.update(cx, |this, cx| {
                change(&mut this.settings);
                this.settings.save();
                cx.notify();
            });
        }
    })
}

/// The group that names the folder of the settings and offers to open it; none on the web, which has no disk.
#[cfg(not(target_family = "wasm"))]
fn data_folder_group(tokens: &Tokens) -> Option<AnyElement> {
    let folder = crate::store::data_dir();
    let shown = SharedString::from(folder.display().to_string());
    let open_folder = ui::button(
        tokens,
        "settings-open-data",
        tr!("settings.open_folder"),
        Kind::Quiet,
    )
    .icon(gpui_component::Icon::new(IconName::FolderOpen))
    .on_click(move |_, _, cx| cx.reveal_path(&folder));
    Some(group(
        tokens,
        tr!("settings.data_folder"),
        vec![detailed_row(
            tokens,
            tr!("settings.data_folder_detail"),
            Some(shown),
            open_folder.into_any_element(),
        )],
    ))
}

#[cfg(target_family = "wasm")]
fn data_folder_group(_: &Tokens) -> Option<AnyElement> {
    None
}

/// A segmented control as wide as its options `labels`, so its row has no spare space and every control ends on the
/// row's right edge.
fn choice(
    tokens: &Tokens,
    id: &str,
    labels: &[&str],
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .flex()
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
        .rounded(ui::radius(ui::Component::Chip))
        .bg(neutrals.sheet)
        .border_1()
        .border_color(neutrals.hairline_strong)
        .flex()
        .items_end()
        .justify_center()
        .pb(px(SPACE_2))
        .child(div().w(px(8.0)).h(px(2.0)).rounded_full().bg(accent))
}

impl Workspace {
    /// One round button per accent of the theme family, the chosen one checked; `prefix` names their ids.
    pub(crate) fn accent_swatches(
        &self,
        tokens: &Tokens,
        prefix: &'static str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let look = self.theme.appearance.clone();
        let current = look.accent_def().id;
        look.family()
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
                ui::plain_button(SharedString::from(format!("{prefix}-{id}")))
                    .w(px(28.0))
                    .min_w(px(28.0))
                    .h(ui::height(ui::Control::Button))
                    .p_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(if on {
                        tokens.text
                    } else {
                        gpui::transparent_black().into()
                    })
                    .accessibility_label(name)
                    .tooltip(name)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_accent(id, window, cx)),
                    )
                    .child(
                        div()
                            .size(px(22.0))
                            .rounded_full()
                            .bg(color)
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(on, |d| {
                                d.child(ui::icon_sized(
                                    IconName::Check,
                                    tokens.on_accent,
                                    ui::IconSize::Inline,
                                ))
                            }),
                    )
                    .into_any_element()
            })
            .collect()
    }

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
        let mode = choice(tokens, "settings-mode", &modes, mode_at, move |i, w, cx| {
            if let Some(mode) = Mode::ALL.get(i) {
                run_mode(Cmd::Mode(*mode), w, cx);
            }
        });

        let accents = self.accent_swatches(tokens, "settings-accent", cx);
        let chosen = look.accent_def();
        let chosen_color = gpui::rgb(if tokens.dark {
            chosen.dark.accent
        } else {
            chosen.light.accent
        });
        let warns = reads_like_error(chosen_color, tokens.danger);
        let accent_row = stacked(
            tokens,
            tr!("settings.accent"),
            Some(SharedString::from(chosen.label())),
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE_10))
                .child(div().flex().gap(px(SPACE_8)).children(accents))
                .when(warns, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_4))
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text_muted)
                            .child(ui::icon_sized(
                                IconName::TriangleAlert,
                                tokens.text_muted,
                                ui::IconSize::Inline,
                            ))
                            .child(tr!("settings.accent_warning")),
                    )
                })
                .into_any_element(),
        );

        let background = stacked(
            tokens,
            tr!("settings.background"),
            None,
            self.background_picker(tokens, "settings-bg", cx),
        );

        page(vec![
            group(
                tokens,
                tr!("settings.interface"),
                vec![
                    row(tokens, tr!("settings.mode"), None, mode),
                    self.theme_select(tokens, cx),
                    accent_row,
                ],
            ),
            group(tokens, tr!("settings.canvas"), vec![background]),
        ])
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
            .h(ui::height(ui::Control::Button))
            .child(swatch(family, dark))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(SharedString::from(family.theme_name(dark))),
            )
            .child(ui::icon_sized(
                IconName::ChevronDown,
                tokens.text_muted,
                ui::IconSize::Small,
            ))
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
                                    .gap(px(SPACE_8))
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
                .gap(px(SPACE_4))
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

        page(vec![
            group(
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
            ),
            group(
                tokens,
                tr!("settings.a11y.group_motion"),
                vec![row(tokens, tr!("settings.a11y.motion"), None, motion)],
            ),
            group(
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
            ),
        ])
    }

    pub(super) fn settings_editing(
        &self,
        tokens: &Tokens,
        run: &Runner,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let switch = |id: &'static str, label: &'static str, on: bool, cmd: Cmd| {
            let run_toggle = run.clone();
            row(
                tokens,
                label,
                None,
                ui::switch(tokens, id, label, on, move |_, w, cx| {
                    run_toggle(cmd.clone(), w, cx)
                }),
            )
        };
        page(vec![
            group(
                tokens,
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
                    switch(
                        "settings-floating-tools",
                        tr!("settings.floating_tools"),
                        self.settings.floating_tools,
                        Cmd::FloatingTools,
                    ),
                    row(
                        tokens,
                        tr!("settings.rail"),
                        Some(tr!("settings.rail_hint")),
                        self.rail_mode_picker(tokens, "settings-rail", cx),
                    ),
                ],
            ),
            group(
                tokens,
                tr!("settings.authoring"),
                vec![row(
                    tokens,
                    tr!("settings.author"),
                    None,
                    div()
                        .w(px(220.0))
                        .child(ui::input(&self.panes.author_input))
                        .into_any_element(),
                )],
            ),
        ])
    }

    pub(super) fn settings_files(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let autosave = settings_switch(
            tokens,
            cx,
            "settings-autosave",
            tr!("settings.autosave"),
            !self.settings.autosave_off,
            |settings| settings.autosave_off = !settings.autosave_off,
        );
        let write_back = settings_switch(
            tokens,
            cx,
            "settings-write-back",
            tr!("settings.write_back"),
            !self.settings.write_back_off,
            |settings| settings.write_back_off = !settings.write_back_off,
        );
        let every = self.settings.autosave_interval();
        let workspace = cx.entity().downgrade();
        let interval = select(
            tokens,
            "settings-interval",
            150.0,
            SharedString::from(interval_label(every)),
            INTERVALS
                .iter()
                .map(|secs| (SharedString::from(interval_label(*secs)), *secs == every))
                .collect(),
            move |index, _, cx| {
                let (Some(secs), Some(workspace)) = (INTERVALS.get(index), workspace.upgrade())
                else {
                    return;
                };
                workspace.update(cx, |this, cx| {
                    this.settings.autosave_secs = *secs;
                    this.settings.save();
                    cx.notify();
                });
            },
        );
        let chosen = self
            .settings
            .sql_dialect
            .as_deref()
            .and_then(|name| {
                cardinal_sql::Dialect::ALL
                    .iter()
                    .position(|d| d.name() == name)
            })
            .unwrap_or(0);
        let workspace = cx.entity().downgrade();
        let dialect = select(
            tokens,
            "settings-dialect",
            170.0,
            SharedString::from(
                cardinal_sql::Dialect::ALL
                    .get(chosen)
                    .map_or("", |d| d.label()),
            ),
            cardinal_sql::Dialect::ALL
                .iter()
                .enumerate()
                .map(|(i, d)| (SharedString::from(d.label()), i == chosen))
                .collect(),
            move |index, _, cx| {
                let (Some(picked), Some(workspace)) =
                    (cardinal_sql::Dialect::ALL.get(index), workspace.upgrade())
                else {
                    return;
                };
                workspace.update(cx, |this, cx| {
                    this.settings.sql_dialect = Some(picked.name().to_string());
                    this.settings.save();
                    cx.notify();
                });
            },
        );
        let recent = self.settings.recent.len();
        let clear = ui::button_if(
            tokens,
            "settings-clear-recent",
            tr!("settings.clear_recent"),
            Kind::Quiet,
            recent > 0,
        )
        .icon(gpui_component::Icon::new(IconName::Trash))
        .px(px(SPACE_12))
        .when(recent > 0, |b| {
            b.on_click(cx.listener(|this, _, _, cx| {
                this.settings.recent.clear();
                this.settings.save();
                cx.notify();
            }))
        });
        let web = cfg!(target_family = "wasm");
        let mut groups = Vec::new();
        if web {
            groups.push(
                div()
                    .mb(px(SPACE_4))
                    .mt(px(SPACE_16))
                    .h(px(36.0))
                    .px(px(SPACE_12))
                    .rounded(ui::radius(ui::Component::Control))
                    .bg(tokens.panel)
                    .flex()
                    .items_center()
                    .gap(px(SPACE_8))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(ui::icon_sized(
                        IconName::Info,
                        tokens.text_muted,
                        ui::IconSize::Inline,
                    ))
                    .child(tr!("settings.web_save"))
                    .into_any_element(),
            );
        } else {
            groups.push(group(
                tokens,
                tr!("settings.saving"),
                vec![row(tokens, tr!("settings.write_back"), None, write_back)],
            ));
        }
        groups.push(group(
            tokens,
            tr!("settings.recovery"),
            [row(tokens, tr!("settings.autosave"), None, autosave)]
                .into_iter()
                .chain(
                    (!self.settings.autosave_off)
                        .then(|| row(tokens, tr!("settings.autosave_every"), None, interval)),
                )
                .collect(),
        ));
        groups.push(group(
            tokens,
            tr!("settings.new_projects"),
            vec![row(tokens, tr!("settings.sql_dialect"), None, dialect)],
        ));
        if !web {
            groups.push(group(
                tokens,
                tr!("settings.recent"),
                vec![row(
                    tokens,
                    SharedString::from(tr_n!("settings.recent_count", recent)),
                    None,
                    clear.into_any_element(),
                )],
            ));
            groups.extend(data_folder_group(tokens));
        }
        page(groups)
    }

    pub(super) fn settings_export(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let prefs = self.settings.export;
        let workspace = cx.entity().downgrade();
        let update = move |change: fn(&mut crate::panels::export::ExportPrefs), cx: &mut App| {
            if let Some(workspace) = workspace.upgrade() {
                workspace.update(cx, |this, cx| {
                    change(&mut this.settings.export);
                    this.settings.save();
                    cx.notify();
                });
            }
        };
        let pick_format = update.clone();
        let format = choice(
            tokens,
            "settings-export-format",
            &["PNG", "SVG"],
            usize::from(!prefs.png),
            move |i, _, cx| {
                pick_format(
                    if i == 0 {
                        |p| p.png = true
                    } else {
                        |p| p.png = false
                    },
                    cx,
                )
            },
        );
        let transparent_update = update.clone();
        let transparent = ui::switch(
            tokens,
            "settings-export-transparent",
            tr!("settings.export.transparent"),
            prefs.transparent,
            move |_, _, cx| transparent_update(|p| p.transparent = !p.transparent, cx),
        );
        let pick_scale = update.clone();
        let scale = choice(
            tokens,
            "settings-export-scale",
            &["1×", "2×", "3×"],
            usize::from(prefs.scale.clamp(1, 3) - 1),
            move |i, _, cx| {
                const SET: [fn(&mut crate::panels::export::ExportPrefs); 3] =
                    [|p| p.scale = 1, |p| p.scale = 2, |p| p.scale = 3];
                if let Some(set) = SET.get(i) {
                    pick_scale(*set, cx);
                }
            },
        );
        let embed = ui::switch(
            tokens,
            "settings-export-embed",
            tr!("settings.export.embed"),
            prefs.embed,
            move |_, _, cx| update(|p| p.embed = !p.embed, cx),
        );
        page(vec![
            group(
                tokens,
                tr!("settings.export.image"),
                vec![
                    row(tokens, tr!("settings.export.format"), None, format),
                    row(
                        tokens,
                        tr!("settings.export.transparent"),
                        None,
                        transparent,
                    ),
                    row(tokens, tr!("settings.export.scale"), None, scale),
                ],
            ),
            group(
                tokens,
                tr!("settings.export.file"),
                vec![row(tokens, tr!("settings.export.embed"), None, embed)],
            ),
        ])
    }

    pub(super) fn settings_presentations(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use crate::io::{Camera, PresenterScreen};
        let prefs = self.settings.presenter;
        let workspace = cx.entity().downgrade();
        let update = move |change: &dyn Fn(&mut crate::io::PresenterPrefs), cx: &mut App| {
            if let Some(workspace) = workspace.upgrade() {
                workspace.update(cx, |this, cx| {
                    change(&mut this.settings.presenter);
                    this.settings.save();
                    cx.notify();
                });
            }
        };
        const SCREENS: [PresenterScreen; 2] = [PresenterScreen::Second, PresenterScreen::Same];
        let screen_label = |screen: PresenterScreen| match screen {
            PresenterScreen::Second => tr!("settings.presenter.second_screen"),
            PresenterScreen::Same => tr!("settings.presenter.same_screen"),
        };
        let pick_screen = update.clone();
        let screen = select(
            tokens,
            "settings-presenter-screen",
            160.0,
            screen_label(prefs.screen).into(),
            SCREENS
                .iter()
                .map(|s| (SharedString::from(screen_label(*s)), *s == prefs.screen))
                .collect(),
            move |index, _, cx| {
                if let Some(screen) = SCREENS.get(index).copied() {
                    pick_screen(&|p| p.screen = screen, cx);
                }
            },
        );
        let camera = choice(
            tokens,
            "settings-presenter-camera",
            &[
                tr!("settings.presenter.smooth"),
                tr!("slides.transition.cut"),
            ],
            usize::from(prefs.camera == Camera::Cut),
            move |index, _, cx| {
                let camera = if index == 0 {
                    Camera::Smooth
                } else {
                    Camera::Cut
                };
                update(&|p| p.camera = camera, cx);
            },
        );
        page(vec![group(
            tokens,
            tr!("settings.presenter.title"),
            vec![
                row(tokens, tr!("settings.presenter.open_on"), None, screen),
                row(tokens, tr!("settings.presenter.camera"), None, camera),
            ],
        )])
    }

    pub(super) fn settings_language(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        page(vec![group(
            tokens,
            tr!("settings.language"),
            vec![div()
                .pt(px(SPACE_4))
                .child(self.language_picker(tokens, 616.0, 400.0, cx))
                .into_any_element()],
        )])
    }

    /// Version, updates, platform and license; the same content as the about dialog.
    pub(super) fn settings_about(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_12))
            .child(self.about_header(tokens))
            .children(
                self.about_updates(tokens, cx)
                    .map(|u| div().mx(px(-28.0)).child(u)),
            )
            .child(self.about_details(tokens))
            .child(self.about_links(tokens, cx))
            .into_any_element()
    }
}
