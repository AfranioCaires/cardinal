use crate::theme::tokens::{inset, space};
use cardinal_core::palette::ColorVision;
use cardinal_i18n::{language, language_name, languages, tr};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Styled,
};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit_assets::IconName;

use super::art::{picture, Art};
use super::{cap, kind_groups, preview, Path};
use crate::commands::Cmd;
use crate::io::Background;
use crate::shell::start::catalog;
use crate::shell::start::thumb::thumbnail;
use crate::theme::{Tokens, DISPLAY_FONT};
use crate::themes::Mode;
use crate::ui;
use crate::workspace::Workspace;

/// The big title of a screen.
fn title(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(DISPLAY_FONT)
        .text_size(ui::text_size(ui::TextRole::Display))
        .line_height(ui::line_height(ui::TextRole::Display))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// `left` and `right` at the two ends of a button's width; the kit centers a button's children, so rows wrap them.
fn spread(left: impl IntoElement, right: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(space::GROUPS))
        .child(left)
        .child(right)
}

/// The small heading over a group of choices, with the current value at the far end when there is one.
fn field(tokens: &Tokens, text: &'static str, value: Option<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .text_size(ui::text_size(ui::TextRole::Control))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
        .children(value.map(|value| {
            div()
                .font_weight(FontWeight::NORMAL)
                .text_color(tokens.text_muted)
                .child(value)
        }))
}

/// A screen: the choices in a column and the drawing beside them when the window is wide, below them when it is not.
fn layout(choices: Div, art: Option<AnyElement>, wide: bool, width: f32) -> AnyElement {
    div()
        .flex_1()
        .flex()
        .when(!wide, |d| d.flex_col())
        .items_center()
        .child(
            div()
                .when(wide, |d| {
                    d.w(px(width))
                        .flex_none()
                        .pl(px(space::HERO))
                        .pr(px(inset::PAGE))
                })
                .when(!wide, |d| d.w_full().max_w(px(width)).px(px(inset::PAGE)))
                .py(px(inset::PAGE))
                .child(choices),
        )
        .children(art.map(|art| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .p(px(inset::CARD))
                .flex()
                .items_center()
                .justify_center()
                .child(art)
        }))
        .into_any_element()
}

impl Workspace {
    fn vision_is_safe(&self) -> bool {
        !self.settings.accessibility.color_vision.is_standard()
    }

    /// The language as a line that opens the list of languages.
    fn language_line(
        &self,
        tokens: &Tokens,
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let workspace = cx.entity().downgrade();
        let current = language();
        ui::plain_button(id)
            .ml(px(-inset::CONTROL))
            .h(ui::height(ui::Control::Button))
            .px(px(inset::CONTROL))
            .gap(px(space::INSIDE))
            .accessibility_label(tr!("settings.language"))
            .child(ui::icon_sized(
                IconName::Globe,
                tokens.text_muted,
                ui::Region::Button,
            ))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::MEDIUM)
                    .child(language_name(current)),
            )
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                let mut menu = menu.min_w(px(220.0));
                for code in languages().iter().copied() {
                    let workspace = workspace.clone();
                    menu = menu.item(
                        PopupMenuItem::new(language_name(code))
                            .checked(code == language())
                            .on_click(move |_, window, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    workspace.update(cx, |this, cx| {
                                        this.run_cmd(Cmd::Language(code), window, cx)
                                    });
                                }
                            }),
                    );
                }
                menu
            })
    }

    /// The greeting: one sentence, one button, the language on a line, and the drawing of one file feeding every kind.
    pub(super) fn onboarding_welcome(
        &self,
        tokens: &Tokens,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let start = ui::button_with(tokens, "onboarding-start", ui::Kind::Primary, |d| {
            d.gap(px(space::RELATED))
                .child(tr!("onboarding.welcome.start"))
                .child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .opacity(0.7)
                        .child("↵"),
                )
        })
        .h(px(36.0))
        .px(px(inset::CARD))
        .on_click(cx.listener(|this, _, window, cx| this.onboarding_next(window, cx)));
        let open = ui::plain_button("onboarding-open")
            .h(ui::height(ui::Control::ListRow))
            .px(px(inset::CONTROL))
            .gap(px(space::RELATED))
            .accessibility_label(tr!("onboarding.welcome.open_file"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.onboarding_setup.path = Path::Files;
                this.finish_onboarding(true, window, cx)
            }))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(tr!("onboarding.welcome.open_file")),
            )
            .child(cap(tokens, "Ctrl"))
            .child(cap(tokens, "O"));
        let choices = div()
            .flex()
            .flex_col()
            .gap(px(space::SECTIONS))
            .child(
                title(tr!("onboarding.welcome.headline_a"))
                    .child(div().child(tr!("onboarding.welcome.headline_b"))),
            )
            .child(
                div()
                    .max_w(px(420.0))
                    .text_size(ui::text_size(ui::TextRole::Title))
                    .line_height(ui::line_height(ui::TextRole::Heading))
                    .text_color(tokens.text_muted)
                    .child(tr!("onboarding.welcome.body")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::GROUPS))
                    .child(start)
                    .child(open),
            )
            .child(div().pt(px(space::REGION)).flex().child(self.language_line(
                tokens,
                "onboarding-language",
                cx,
            )));
        let size = if wide { 600.0 } else { 360.0 };
        let art = picture(Art::Product, tokens, false, size, size).map(|p| p.into_any_element());
        layout(choices, art, wide, 600.0)
    }

    /// The look: the mode with 1 2 3, the accents with the arrows, and the accessibility lines folded away.
    pub(super) fn onboarding_look(
        &self,
        tokens: &Tokens,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = self.theme.appearance.clone();
        let reopened = self.onboarding_setup.reopened;
        let modes = if wide {
            let rows =
                Mode::ALL.iter().enumerate().map(|(i, m)| {
                    let mode = *m;
                    let on = mode == look.mode;
                    let icon = [IconName::Sun, IconName::Moon, IconName::AppWindow][i.min(2)];
                    let hint = (mode == Mode::System).then(|| {
                        let now = if tokens.dark { Mode::Dark } else { Mode::Light };
                        SharedString::from(tr!(
                            "onboarding.look.system_now",
                            mode = now.name().to_lowercase()
                        ))
                    });
                    ui::picked(
                        ui::plain_button(SharedString::from(format!("onboarding-mode-{mode:?}"))),
                        tokens,
                        on,
                    )
                    .w_full()
                    .h(px(44.0))
                    .px(px(inset::BUTTON))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .accessibility_label(mode.name())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_cmd(Cmd::Mode(mode), window, cx)
                    }))
                    .child(spread(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::RELATED))
                            .child(ui::icon_sized(icon, tokens.text_muted, ui::Region::ListRow))
                            .child(
                                div()
                                    .text_size(ui::text_size(ui::TextRole::Body))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(mode.name()),
                            )
                            .children(hint.map(|hint| {
                                div()
                                    .text_size(ui::text_size(ui::TextRole::Control))
                                    .text_color(tokens.text_muted)
                                    .child(hint)
                            })),
                        cap(tokens, (i + 1).to_string()),
                    ))
                    .into_any_element()
                });
            div()
                .flex()
                .flex_col()
                .gap(px(space::TIGHT))
                .children(rows)
                .into_any_element()
        } else {
            let names: Vec<&str> = Mode::ALL.iter().map(|m| m.name()).collect();
            let at = Mode::ALL.iter().position(|m| *m == look.mode).unwrap_or(0);
            let workspace = cx.entity().downgrade();
            div()
                .w(px(300.0))
                .child(ui::segmented(
                    tokens,
                    "onboarding-modes",
                    &names,
                    at,
                    move |i, window, cx| {
                        let (Some(mode), Some(workspace)) =
                            (Mode::ALL.get(i).copied(), workspace.upgrade())
                        else {
                            return;
                        };
                        workspace.update(cx, |this, cx| this.run_cmd(Cmd::Mode(mode), window, cx));
                    },
                ))
                .into_any_element()
        };
        let chosen = SharedString::from(look.accent_def().label());
        let swatches = self.accent_swatches(tokens, "onboarding-accent", cx);
        let vision = self.settings.accessibility.color_vision;
        let open = self.onboarding_setup.a11y_open;
        let disclosure = ui::plain_button("onboarding-accessibility")
            .h(ui::height(ui::Control::Button))
            .px(px(inset::ICON))
            .gap(px(space::INSIDE))
            .accessibility_label(tr!("onboarding.look.accessibility"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.onboarding_setup.a11y_open = !this.onboarding_setup.a11y_open;
                cx.notify();
            }))
            .child(ui::icon_sized(
                if open {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                },
                tokens.text_muted,
                ui::Region::Indicator,
            ))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr!("onboarding.look.accessibility")),
            )
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(format!(
                        "· {}: {}",
                        tr!("onboarding.look.vision"),
                        vision_label(vision)
                    ))),
            );
        let visions = [
            tr!("settings.a11y.vision_standard"),
            tr!("settings.a11y.vision_protanopia"),
            tr!("settings.a11y.vision_deuteranopia"),
            tr!("settings.a11y.vision_tritanopia"),
        ];
        let vision_at = ColorVision::ALL
            .iter()
            .position(|v| *v == vision)
            .unwrap_or(0);
        let workspace = cx.entity().downgrade();
        let vision_control = div()
            .pl(px(inset::DIALOG))
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(div().w(px(340.0)).child(ui::segmented(
                tokens,
                "onboarding-vision",
                &visions,
                vision_at,
                move |i, window, cx| {
                    let (Some(chosen), Some(workspace)) =
                        (ColorVision::ALL.get(i).copied(), workspace.upgrade())
                    else {
                        return;
                    };
                    workspace.update(cx, |this, cx| {
                        this.update_accessibility(move |a| a.color_vision = chosen, window, cx)
                    });
                },
            )))
            .when(!vision.is_standard(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::INSIDE))
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text_muted)
                        .child(ui::icon_sized(
                            IconName::Info,
                            tokens.text_muted,
                            ui::Region::Message,
                        ))
                        .child(tr!("settings.a11y.vision_hint")),
                )
            });
        let choices = div()
            .flex()
            .flex_col()
            .gap(px(space::SECTIONS))
            .child(title(if reopened {
                tr!("onboarding.look.title_reopened")
            } else {
                tr!("onboarding.look.title")
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::RELATED))
                    .child(field(tokens, tr!("onboarding.look.mode"), None))
                    .child(modes),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::ROWS))
                    .child(field(tokens, tr!("onboarding.look.accent"), Some(chosen)))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(space::RELATED))
                            .children(swatches),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::RELATED))
                    .child(div().flex().child(disclosure))
                    .when(open, |d| d.child(vision_control)),
            )
            .when(reopened, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::RELATED))
                        .child(field(tokens, tr!("settings.language"), None))
                        .child(div().flex().child(self.language_line(
                            tokens,
                            "onboarding-language",
                            cx,
                        ))),
                )
            });
        let (w, h) = if wide { (640.0, 448.0) } else { (480.0, 336.0) };
        let art =
            picture(Art::Editor, tokens, self.vision_is_safe(), w, h).map(|p| p.into_any_element());
        layout(choices, art, wide, 560.0)
    }

    /// The last screen: three ways to start, and for a blank one the list of kinds with a filter and a preview.
    pub(super) fn onboarding_start(
        &self,
        tokens: &Tokens,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let setup = &self.onboarding_setup;
        let example = catalog::examples(None)
            .find(|t| t.kind == cardinal_core::DiagramKind::Flowchart)
            .map(|t| format!("{} · {}", t.label(), t.kind.label()))
            .unwrap_or_default();
        let paths = [
            (
                Path::Blank,
                tr!("onboarding.start.blank"),
                tr!(
                    "onboarding.start.blank_detail",
                    n = cardinal_core::DiagramKind::ALL.len()
                ),
                Art::Blank,
            ),
            (
                Path::Example,
                tr!("onboarding.start.example"),
                example,
                Art::Example,
            ),
            (
                Path::Files,
                tr!("onboarding.start.files"),
                tr!("onboarding.start.files_detail").to_string(),
                Art::Files,
            ),
        ];
        let rows = paths
            .into_iter()
            .enumerate()
            .map(|(i, (path, name, detail, art))| {
                let on = setup.path == path;
                ui::picked(
                    ui::plain_button(SharedString::from(format!("onboarding-path-{i}"))),
                    tokens,
                    on,
                )
                .w_full()
                .px(px(inset::BUTTON))
                .py(px(inset::PANEL))
                .rounded(ui::radius(ui::Component::Control))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(space::GROUPS))
                .accessibility_label(name)
                .on_click(
                    cx.listener(move |this, _, window, cx| this.choose_path(path, window, cx)),
                )
                .child(spread(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::ROWS))
                        .child(cap(tokens, (i + 1).to_string()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(space::TIGHT))
                                .max_w(px(300.0))
                                .child(
                                    div()
                                        .text_size(ui::text_size(ui::TextRole::Title))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .text_size(ui::text_size(ui::TextRole::Body))
                                        .line_height(ui::line_height(ui::TextRole::Body))
                                        .text_color(tokens.text_muted)
                                        .whitespace_normal()
                                        .text_left()
                                        .child(SharedString::from(detail)),
                                ),
                        ),
                    div().children(picture(art, tokens, false, 96.0, 72.0)),
                ))
                .into_any_element()
            });
        let choices = div()
            .flex()
            .flex_col()
            .gap(px(space::SECTIONS))
            .child(title(tr!("onboarding.start.title")))
            .child(div().flex().flex_col().gap(px(space::TIGHT)).children(rows));
        let side = match setup.path {
            Path::Blank => Some(self.kind_index(tokens, cx)),
            Path::Example | Path::Files => None,
        };
        let width = if wide { 600.0 } else { 560.0 };
        div()
            .flex_1()
            .flex()
            .when(!wide, |d| d.flex_col())
            .items_center()
            .child(layout(choices, None, wide, width))
            .children(side.map(|side| {
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .px(px(inset::PAGE))
                    .pb(px(space::SECTIONS))
                    .child(side)
            }))
            .into_any_element()
    }

    /// The filter over the kinds in columns by category, and the sketch of the chosen one.
    fn kind_index(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let setup = &self.onboarding_setup;
        let query = self.kind_query(cx);
        let chosen = self.chosen_kind(cx);
        let groups = kind_groups(&query);
        let columns = groups.into_iter().map(|(category, kinds)| {
            let rows = kinds.into_iter().map(|kind| {
                let on = kind == chosen;
                ui::plain_button(SharedString::from(format!("onboarding-kind-{kind:?}")))
                    .w_full()
                    .h(ui::height(ui::Control::Button))
                    .px(px(inset::CONTROL))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .flex()
                    .items_center()
                    .justify_between()
                    .when(on, |d| d.bg(tokens.accent_wash))
                    .accessibility_label(kind.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.onboarding_setup.kind = kind;
                        cx.notify();
                    }))
                    .child(spread(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Body))
                            .text_color(if on { tokens.accent_text } else { tokens.text })
                            .child(kind.label()),
                        div()
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .text_color(tokens.accent_text)
                            .child(if on { "↵" } else { "" }),
                    ))
                    .into_any_element()
            });
            div()
                .w(px(200.0))
                .flex_none()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px(px(inset::CONTROL))
                        .pb(px(space::LABEL))
                        .text_size(ui::text_size(ui::TextRole::Label))
                        .text_color(tokens.text_muted)
                        .child(category.label()),
                )
                .children(rows)
        });
        let empty =
            query.chars().any(|c| !c.is_whitespace()) && catalog::kinds_matching(&query).is_empty();
        let preview_box = div()
            .relative()
            .h(px(180.0))
            .w_full()
            .rounded(ui::radius(ui::Component::Control))
            .overflow_hidden()
            .bg(tokens.sheet)
            .border_1()
            .border_color(tokens.hairline)
            .child(preview::pattern(tokens, Background::Dots, 20.0))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .p(px(inset::CARD))
                    .child(thumbnail(chosen, tokens.text_muted, tokens.sheet)),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(space::GROUPS))
            .children(setup.kind_filter.as_ref().map(|(input, _)| {
                ui::input(input).prefix(ui::icon_sized(
                    IconName::Search,
                    tokens.text_muted,
                    ui::Region::Field,
                ))
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::GROUPS))
                    .children(columns)
                    .when(empty, |d| {
                        d.child(
                            div()
                                .text_size(ui::text_size(ui::TextRole::Body))
                                .text_color(tokens.text_muted)
                                .child(tr!("onboarding.start.filter_none", query = query.trim())),
                        )
                    }),
            )
            .child(preview_box)
            .into_any_element()
    }
}

/// The name of a color-vision mode, as the settings dialog says it.
fn vision_label(vision: ColorVision) -> &'static str {
    match vision {
        ColorVision::Standard => tr!("settings.a11y.vision_standard"),
        ColorVision::Protanopia => tr!("settings.a11y.vision_protanopia"),
        ColorVision::Deuteranopia => tr!("settings.a11y.vision_deuteranopia"),
        ColorVision::Tritanopia => tr!("settings.a11y.vision_tritanopia"),
    }
}
