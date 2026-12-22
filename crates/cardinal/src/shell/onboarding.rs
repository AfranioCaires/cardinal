use crate::theme::tokens::{inset, space};
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, Entity, Focusable as _, FontWeight, IntoElement,
    KeyDownEvent, Keystroke, SharedString, Styled, Subscription, Window,
};
use gpui_component::input::{Enter, Escape, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::scroll::ScrollableElement as _;
use gpui_kit_assets::IconName;

use crate::commands::Cmd;
use crate::kinds::Category;
use crate::shell::start::catalog;
use crate::theme::{Tokens, MONO_FONT};
use crate::themes::Mode;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// The setup's drawings and the first empty canvas's.
pub(crate) mod art;
/// The background cards of the settings dialog.
mod preview;
/// The three screens.
mod screens;

/// A screen of the first-run setup.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Welcome,
    Look,
    Start,
}

impl Step {
    const ALL: [Step; 3] = [Step::Welcome, Step::Look, Step::Start];

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    fn next(self) -> Option<Step> {
        Self::ALL.get(self.index() + 1).copied()
    }

    fn back(self) -> Option<Step> {
        self.index().checked_sub(1).map(|i| Self::ALL[i])
    }
}

/// How the last screen starts the first diagram.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Path {
    Blank,
    Example,
    Files,
}

impl Path {
    pub const ALL: [Path; 3] = [Path::Blank, Path::Example, Path::Files];

    fn from_key(key: &str) -> Option<Path> {
        let at = key.parse::<usize>().ok()?.checked_sub(1)?;
        Self::ALL.get(at).copied()
    }
}

/// What the person has chosen so far, and the parts of the screens that open and close.
pub struct Setup {
    /// Whether the accessibility lines of the look screen are shown.
    pub a11y_open: bool,
    pub path: Path,
    /// The kind a blank start creates.
    pub kind: DiagramKind,
    /// Opened again from the empty canvas: one screen with the look and the language, and nothing is created.
    pub reopened: bool,
    /// The filter of the kind list, made when the last screen opens so its hint is in the language then chosen.
    kind_filter: Option<(Entity<InputState>, Subscription)>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            a11y_open: false,
            path: Path::Blank,
            kind: DiagramKind::Flowchart,
            reopened: false,
            kind_filter: None,
        }
    }
}

/// Width from which the drawing sits beside the choices; narrower windows stack them.
const WIDE_W: f32 = 1180.0;

/// The kinds the filter leaves, grouped by category in the order of the list.
fn kind_groups(query: &str) -> Vec<(Category, Vec<DiagramKind>)> {
    let found = catalog::kinds_matching(query);
    Category::ALL
        .into_iter()
        .map(|category| {
            let kinds = found
                .iter()
                .copied()
                .filter(|k| crate::kinds::ui(*k).category == category)
                .collect();
            (category, kinds)
        })
        .filter(|(_, kinds): &(_, Vec<DiagramKind>)| !kinds.is_empty())
        .collect()
}

/// A key cap.
fn cap(tokens: &Tokens, key: impl Into<SharedString>) -> gpui::Div {
    div()
        .min_w(px(20.0))
        .h(ui::height(ui::Control::Chip))
        .px(px(inset::ICON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(ui::radius(ui::Component::Chip))
        .border_1()
        .border_color(tokens.hairline_strong)
        .bg(tokens.panel)
        .font_family(MONO_FONT)
        .text_size(ui::text_size(ui::TextRole::Chip))
        .text_color(tokens.text_muted)
        .child(key.into())
}

impl Workspace {
    /// Starts the setup from its greeting; opened again by someone who finished it, it is the one look-and-language screen.
    pub(crate) fn open_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = false;
        self.app_menu = None;
        self.onboarding_setup = Setup {
            reopened: self.settings.onboarded,
            ..Setup::default()
        };
        let first = if self.settings.onboarded {
            Step::Look
        } else {
            Step::Welcome
        };
        self.onboarding_go(first, window, cx);
    }

    /// Walks the whole setup again from its first screen, exactly as on the first launch.
    pub(crate) fn restart_onboarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = false;
        self.app_menu = None;
        self.onboarding_setup = Setup::default();
        self.onboarding_go(Step::Welcome, window, cx);
    }

    fn kind_query(&self, cx: &gpui::App) -> String {
        self.onboarding_setup
            .kind_filter
            .as_ref()
            .map(|(input, _)| input.read(cx).value().to_string())
            .unwrap_or_default()
    }

    /// Shows `step`; the last screen starts with its kind filter focused so typing narrows the list at once.
    pub(crate) fn onboarding_go(
        &mut self,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.onboarding = Some(step);
        if step == Step::Start {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(tr!("onboarding.start.filter", n = DiagramKind::ALL.len()))
            });
            let sub = cx.subscribe(&input, |_: &mut Self, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            });
            self.onboarding_setup.kind_filter = Some((input, sub));
        }
        self.onboarding_focus_screen(window, cx);
        cx.notify();
    }

    fn onboarding_focus_screen(&self, window: &mut Window, cx: &mut Context<Self>) {
        let filter = (self.onboarding == Some(Step::Start)
            && self.onboarding_setup.path == Path::Blank)
            .then_some(self.onboarding_setup.kind_filter.as_ref())
            .flatten();
        match filter {
            Some((input, _)) => input.read(cx).focus_handle(cx).focus(window, cx),
            None => self.onboarding_focus.focus(window, cx),
        }
    }

    /// The kind a blank start creates: the chosen one while the filter lists it, else the first the filter lists.
    fn chosen_kind(&self, cx: &gpui::App) -> DiagramKind {
        let chosen = self.onboarding_setup.kind;
        let groups = kind_groups(&self.kind_query(cx));
        let mut listed = groups.iter().flat_map(|(_, kinds)| kinds.iter().copied());
        if listed.clone().any(|kind| kind == chosen) {
            return chosen;
        }
        listed.next().unwrap_or(chosen)
    }

    /// Moves the chosen kind `delta` places down the filtered list.
    fn step_kind(&mut self, delta: isize, cx: &mut Context<Self>) {
        let all: Vec<DiagramKind> = kind_groups(&self.kind_query(cx))
            .into_iter()
            .flat_map(|(_, kinds)| kinds)
            .collect();
        let Some(last) = all.len().checked_sub(1) else {
            return;
        };
        let current = self.chosen_kind(cx);
        let at = all.iter().position(|k| *k == current).unwrap_or(0) as isize;
        if let Some(kind) = all.get((at + delta).clamp(0, last as isize) as usize) {
            self.onboarding_setup.kind = *kind;
        }
        cx.notify();
    }

    fn choose_path(&mut self, path: Path, window: &mut Window, cx: &mut Context<Self>) {
        self.onboarding_setup.path = path;
        self.onboarding_focus_screen(window, cx);
        cx.notify();
    }

    fn onboarding_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.onboarding.and_then(Step::next) {
            Some(step) if !self.onboarding_setup.reopened => self.onboarding_go(step, window, cx),
            _ => self.finish_onboarding(true, window, cx),
        }
    }

    fn onboarding_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.onboarding_setup.reopened {
            return;
        }
        if let Some(step) = self.onboarding.and_then(Step::back) {
            self.onboarding_go(step, window, cx);
        }
    }

    /// Closes the setup and remembers that it ran; every choice was already applied as it was made. With `create`, the
    /// last screen's path opens the first diagram, which then shows the empty state that offers the way back.
    fn finish_onboarding(&mut self, create: bool, window: &mut Window, cx: &mut Context<Self>) {
        let kind = self.chosen_kind(cx);
        let (path, reopened) = (self.onboarding_setup.path, self.onboarding_setup.reopened);
        let started = self.onboarding == Some(Step::Start) || (create && !reopened);
        self.onboarding = None;
        self.onboarding_setup.kind_filter = None;
        self.settings.onboarded = true;
        self.settings.save();
        self.canvas_focus.focus(window, cx);
        if create && started && !reopened {
            match path {
                Path::Blank => {
                    self.open_blank(kind, cx);
                    self.arrival = self.doc().map(|d| d.id);
                    self.arrival_at.get_or_insert(crate::ui::motion::now(cx));
                }
                Path::Example => {
                    let example = catalog::examples(None)
                        .find(|t| t.kind == DiagramKind::Flowchart)
                        .or_else(|| crate::templates::Template::ALL.first().copied());
                    if let Some(example) = example {
                        self.open_template(example, cx);
                        self.arrival = self.doc().map(|d| d.id);
                        self.arrival_at.get_or_insert(crate::ui::motion::now(cx));
                    }
                }
                Path::Files => self.open_dialog(cx),
            }
        }
        cx.notify();
    }

    /// Cycles the language, for the L key of the greeting.
    fn next_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = cardinal_i18n::languages();
        let at = all
            .iter()
            .position(|code| *code == cardinal_i18n::language())
            .unwrap_or(0);
        if let Some(code) = all.get((at + 1) % all.len().max(1)) {
            self.run_cmd(Cmd::Language(code), window, cx);
        }
    }

    /// Handles the setup's keys and returns whether it used the key. Enter goes on, Escape skips the rest (first
    /// clearing the kind filter), and each screen has its own: L switches the language, 1 2 3 pick the mode or the way
    /// to start, the arrows pick the accent or the kind. Digits belong to the filter once it holds text.
    fn onboarding_key(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(step) = self.onboarding else {
            return false;
        };
        let key = keystroke.key.as_str();
        let command = keystroke.modifiers.control || keystroke.modifiers.platform;
        let filtering = !self.kind_query(cx).is_empty();
        match (step, key) {
            (_, "enter") => self.onboarding_next(window, cx),
            (Step::Start, "escape") if filtering => {
                if let Some((input, _)) = &self.onboarding_setup.kind_filter {
                    input.update(cx, |state, cx| state.set_value("", window, cx));
                }
            }
            (_, "escape") => self.finish_onboarding(false, window, cx),
            (Step::Welcome, "l") if !command => self.next_language(window, cx),
            (Step::Welcome, "o") if command => {
                self.onboarding_setup.path = Path::Files;
                self.finish_onboarding(true, window, cx);
            }
            (Step::Look, "1" | "2" | "3") => {
                let mode = key
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| Mode::ALL.get(i).copied());
                if let Some(mode) = mode {
                    self.run_cmd(Cmd::Mode(mode), window, cx);
                }
            }
            (Step::Look, "left" | "right") => self.step_accent(key == "right", window, cx),
            (Step::Start, "1" | "2" | "3") if !filtering => {
                if let Some(path) = Path::from_key(key) {
                    self.choose_path(path, window, cx);
                }
            }
            (Step::Start, "up" | "down") if self.onboarding_setup.path == Path::Blank => {
                self.step_kind(if key == "down" { 1 } else { -1 }, cx)
            }
            _ => return false,
        }
        true
    }

    /// Picks the accent before or after the current one, wrapping around.
    fn step_accent(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let look = self.theme.appearance.clone();
        let accents = &look.family().accents;
        let Some(at) = accents.iter().position(|a| a.id == look.accent_def().id) else {
            return;
        };
        let count = accents.len();
        let next = if forward { at + 1 } else { at + count - 1 } % count;
        if let Some(accent) = accents.get(next) {
            self.set_accent(accent.id, window, cx);
        }
    }

    /// Renders the setup in place of the window body: the screen, then the bar with the way back, the progress and the
    /// way on. Choices run the same commands as the settings dialog, so the whole app changes behind the setup.
    pub(crate) fn render_onboarding(
        &self,
        step: Step,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let wide = f32::from(window.viewport_size().width) >= WIDE_W;
        let motion = ui::motion::tokens(cx);
        let arrival = ui::motion::arrival(
            SharedString::from(format!("onboarding-enter-{step:?}")),
            motion.slow,
            &motion,
            window,
            cx,
        );
        let screen = match step {
            Step::Welcome => self.onboarding_welcome(tokens, wide, cx),
            Step::Look => self.onboarding_look(tokens, wide, cx),
            Step::Start => self.onboarding_start(tokens, wide, cx),
        };
        let key = |name: &'static str| {
            cx.listener(move |this: &mut Self, _: &(), window, cx| {
                if !this.onboarding_key(&Keystroke::parse(name).unwrap_or_default(), window, cx) {
                    cx.propagate();
                }
            })
        };
        let (up, down, enter, escape) = (key("up"), key("down"), key("enter"), key("escape"));
        div()
            .id("onboarding")
            .track_focus(&self.onboarding_focus)
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex()
            .flex_col()
            .bg(tokens.chrome)
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.onboarding_key(&ev.keystroke, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // The filter box binds these keys to its own actions, which run before key listeners do.
            .capture_action(move |_: &MoveUp, window, cx| up(&(), window, cx))
            .capture_action(move |_: &MoveDown, window, cx| down(&(), window, cx))
            .capture_action(move |_: &Enter, window, cx| enter(&(), window, cx))
            .capture_action(move |_: &Escape, window, cx| escape(&(), window, cx))
            .child(
                div()
                    .id("onboarding-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("onboarding-screen")
                            .flex_1()
                            .flex()
                            .flex_col()
                            .relative()
                            .top(px(arrival.offset))
                            .opacity(arrival.shown)
                            .child(screen),
                    ),
            )
            .child(self.onboarding_bar(step, tokens, cx))
    }

    /// The bar under every screen: Back, three dashes for the progress, and Skip with the primary action.
    fn onboarding_bar(&self, step: Step, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let reopened = self.onboarding_setup.reopened;
        let back = (step != Step::Welcome && !reopened).then(|| {
            ui::plain_button("onboarding-back")
                .h(ui::height(ui::Control::ListRow))
                .px(px(inset::BUTTON))
                .gap(px(space::INSIDE))
                .accessibility_label(tr!("onboarding.back"))
                .on_click(cx.listener(|this, _, window, cx| this.onboarding_back(window, cx)))
                .child(ui::icon_sized(
                    IconName::ArrowLeft,
                    tokens.text_muted,
                    ui::Region::Button,
                ))
                .child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Body))
                        .font_weight(FontWeight::MEDIUM)
                        .child(tr!("onboarding.back")),
                )
        });
        let dashes =
            (!reopened).then(|| {
                div()
                    .flex()
                    .gap(px(space::TIGHT))
                    .children(Step::ALL.iter().map(|s| {
                        div().w(px(24.0)).h(px(2.0)).rounded_full().bg(
                            if s.index() <= step.index() {
                                tokens.text
                            } else {
                                tokens.hairline_strong
                            },
                        )
                    }))
            });
        let skip_label = match (step, reopened) {
            (_, true) => tr!("onboarding.close"),
            (Step::Welcome, _) => tr!("onboarding.skip_all"),
            _ => tr!("onboarding.skip"),
        };
        let skip = ui::plain_button("onboarding-skip")
            .h(ui::height(ui::Control::ListRow))
            .px(px(inset::BUTTON))
            .gap(px(space::INSIDE))
            .accessibility_label(skip_label)
            .on_click(cx.listener(|this, _, window, cx| this.finish_onboarding(false, window, cx)))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(skip_label),
            )
            .child(cap(tokens, "Esc"));
        let next_label = if reopened {
            tr!("onboarding.done")
        } else {
            match (step, self.onboarding_setup.path) {
                (Step::Welcome, _) => "",
                (Step::Look, _) => tr!("onboarding.next"),
                (Step::Start, Path::Blank) => {
                    return self.onboarding_bar_with(
                        back,
                        dashes,
                        skip,
                        tr!(
                            "onboarding.start.create",
                            kind = self.chosen_kind(cx).label()
                        ),
                        tokens,
                        cx,
                    )
                }
                (Step::Start, Path::Example) => tr!("onboarding.start.create_example"),
                (Step::Start, Path::Files) => tr!("onboarding.start.create_files"),
            }
        };
        self.onboarding_bar_with(back, dashes, skip, next_label, tokens, cx)
    }

    fn onboarding_bar_with(
        &self,
        back: Option<impl IntoElement>,
        dashes: Option<impl IntoElement>,
        skip: impl IntoElement,
        next_label: impl Into<SharedString>,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let next_label: SharedString = next_label.into();
        let next = (!next_label.is_empty()).then(|| {
            ui::button_with(tokens, "onboarding-next", Kind::Primary, |d| {
                d.gap(px(space::RELATED)).child(next_label).child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .opacity(0.7)
                        .child("↵"),
                )
            })
            .h(ui::height(ui::Control::ListRow))
            .px(px(inset::BUTTON))
            .on_click(cx.listener(|this, _, window, cx| this.onboarding_next(window, cx)))
        });
        div()
            .flex_none()
            .h(px(56.0))
            .px(px(inset::PAGE))
            .flex()
            .items_center()
            .border_t_1()
            .border_color(tokens.hairline)
            .child(div().flex_1().flex().justify_start().children(back))
            .children(dashes)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(skip)
                    .children(next),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::*;
    use crate::settings::Settings;
    use crate::shell::modal::tests::{settle, window};

    fn start(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) {
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.settings.onboarded = false;
                this.open_onboarding(window, cx)
            })
        });
        settle(cx);
    }

    fn press(cx: &mut VisualTestContext, keys: &str) {
        cx.simulate_keystrokes(keys);
        settle(cx);
    }

    fn step_of(cx: &VisualTestContext, workspace: &Entity<Workspace>) -> Option<Step> {
        workspace.read_with(cx, |this, _| this.onboarding)
    }

    #[gpui::test]
    fn three_steps_by_keyboard_end_inside_the_first_diagram_and_keep_the_choices(
        cx: &mut TestAppContext,
    ) {
        let (cx, workspace) = window(cx);
        start(cx, &workspace);
        assert_eq!(step_of(cx, &workspace), Some(Step::Welcome));
        let accent = workspace.read_with(cx, |this, _| this.theme.appearance.accent_def().id);

        press(cx, "enter");
        assert_eq!(step_of(cx, &workspace), Some(Step::Look));
        press(cx, "2");
        press(cx, "right");
        let (mode, now) = workspace.read_with(cx, |this, _| {
            (
                this.theme.appearance.mode,
                this.theme.appearance.accent_def().id,
            )
        });
        assert_eq!(mode, Mode::Dark);
        assert_ne!(now, accent);

        press(cx, "enter");
        assert_eq!(step_of(cx, &workspace), Some(Step::Start));
        press(cx, "3");
        assert_eq!(
            workspace.read_with(cx, |this, _| this.onboarding_setup.path),
            Path::Files
        );
        press(cx, "1");
        press(cx, "down");
        let kind = workspace.read_with(cx, |this, cx| this.chosen_kind(cx));
        assert_ne!(kind, DiagramKind::Flowchart);

        press(cx, "enter");
        assert_eq!(step_of(cx, &workspace), None);
        workspace.read_with(cx, |this, _| {
            assert_eq!(this.docs.len(), 1);
            assert_eq!(this.doc().map(|d| d.diagram.kind), Some(kind));
            assert_eq!(this.arrival, this.doc().map(|d| d.id));
            assert!(this.settings.onboarded);
        });
        let saved = Settings::load();
        assert!(saved.onboarded);
        assert_eq!(saved.mode.as_deref(), Some("dark"));
        assert_eq!(saved.accent.as_deref(), Some(now));
    }

    #[gpui::test]
    fn escape_skips_the_rest_without_opening_a_diagram(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        start(cx, &workspace);
        press(cx, "enter");
        press(cx, "escape");
        assert_eq!(step_of(cx, &workspace), None);
        workspace.read_with(cx, |this, _| {
            assert!(this.docs.is_empty());
            assert!(this.settings.onboarded);
        });
    }

    #[gpui::test]
    fn the_kind_filter_narrows_the_list_and_digits_type_once_it_has_text(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        start(cx, &workspace);
        press(cx, "enter");
        press(cx, "enter");
        let wanted = DiagramKind::MindMap;
        let text = wanted.label().to_lowercase();
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                if let Some((input, _)) = &this.onboarding_setup.kind_filter {
                    input.update(cx, |state, cx| state.set_value(text.as_str(), window, cx));
                }
            })
        });
        settle(cx);
        workspace.read_with(cx, |this, cx| assert_eq!(this.chosen_kind(cx), wanted));
        press(cx, "3");
        workspace.read_with(cx, |this, _| {
            assert_eq!(this.onboarding_setup.path, Path::Blank);
        });
    }

    #[gpui::test]
    fn redoing_the_setup_walks_every_screen_like_the_first_launch(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.settings.onboarded = true;
                this.run_cmd(crate::commands::Cmd::Onboarding, window, cx)
            })
        });
        settle(cx);
        assert_eq!(step_of(cx, &workspace), Some(Step::Welcome));
        assert!(!workspace.read_with(cx, |this, _| this.onboarding_setup.reopened));
        press(cx, "enter");
        assert_eq!(step_of(cx, &workspace), Some(Step::Look));
        press(cx, "enter");
        assert_eq!(step_of(cx, &workspace), Some(Step::Start));
    }

    #[gpui::test]
    fn reopened_from_the_menu_it_is_one_screen_that_creates_nothing(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.settings.onboarded = true;
                this.open_onboarding(window, cx)
            })
        });
        settle(cx);
        assert_eq!(step_of(cx, &workspace), Some(Step::Look));
        press(cx, "enter");
        assert_eq!(step_of(cx, &workspace), None);
        assert!(workspace.read_with(cx, |this, _| this.docs.is_empty()));
    }
}
