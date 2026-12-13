use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_16, SPACE_2, SPACE_24, SPACE_6, SPACE_8};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, App, Context, FontWeight, IntoElement, KeyDownEvent, Role, SharedString,
    Styled, Window,
};
use gpui_component::{ActiveTheme as _, Selectable as _};
use gpui_kit_assets::IconName;

use crate::commands::Cmd;
use crate::shell::modal::Modal;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// The credits and licenses page.
mod credits;
/// The searchable language list.
mod language;
/// The controls of each page.
mod pages;
/// The read-only shortcuts page.
mod shortcuts;

/// A page of the settings dialog, listed in its sidebar.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Appearance,
    Accessibility,
    Editing,
    Presentations,
    Files,
    Export,
    Shortcuts,
    Language,
    About,
    Credits,
}

impl Page {
    pub(crate) const ALL: [Page; 10] = [
        Page::Appearance,
        Page::Accessibility,
        Page::Editing,
        Page::Presentations,
        Page::Files,
        Page::Export,
        Page::Shortcuts,
        Page::Language,
        Page::About,
        Page::Credits,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Appearance => tr!("settings.page.appearance"),
            Page::Accessibility => tr!("settings.page.accessibility"),
            Page::Editing => tr!("settings.page.editing"),
            Page::Presentations => tr!("settings.page.presentations"),
            Page::Files => tr!("settings.page.files"),
            Page::Export => tr!("settings.page.export"),
            Page::Shortcuts => tr!("settings.page.shortcuts"),
            Page::Language => tr!("settings.page.language"),
            Page::About => tr!("settings.page.about"),
            Page::Credits => tr!("settings.page.credits"),
        }
    }

    fn icon(self) -> IconName {
        match self {
            Page::Appearance => IconName::Palette,
            Page::Accessibility => IconName::Accessibility,
            Page::Editing => IconName::SlidersHorizontal,
            Page::Presentations => IconName::Presentation,
            Page::Files => IconName::Folder,
            Page::Export => IconName::Download,
            Page::Shortcuts => IconName::Keyboard,
            Page::Language => IconName::Globe,
            Page::About => IconName::Info,
            Page::Credits => IconName::BookOpen,
        }
    }

    /// The page this one sits under in the sidebar, if it is a sub-page.
    fn parent(self) -> Option<Page> {
        match self {
            Page::Presentations => Some(Page::Editing),
            _ => None,
        }
    }

    /// The pages the sidebar lists while `self` is open: a sub-page shows only while it or its parent is open.
    fn listed(self) -> Vec<Page> {
        Page::ALL
            .into_iter()
            .filter(|p| p.parent().is_none_or(|parent| self == *p || self == parent))
            .collect()
    }

    /// The page `delta` places after this one in the sidebar, stopping at the ends.
    fn step(self, delta: isize) -> Page {
        let listed = self.listed();
        let at = listed.iter().position(|p| *p == self).unwrap_or(0) as isize;
        let last = listed.len() as isize - 1;
        listed
            .get((at + delta).clamp(0, last) as usize)
            .copied()
            .unwrap_or(self)
    }
}

/// Runs `cmd` on the workspace from a control's click handler, which only gets the window and the app.
pub(super) type Runner = std::rc::Rc<dyn Fn(Cmd, &mut Window, &mut App)>;

impl Workspace {
    /// Shows the settings dialog and moves focus into it.
    pub(crate) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = true;
        self.close_app_menu(window, cx);
        self.open_modal(Modal::Settings, window, cx);
        let workspace = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            if let Some(workspace) = workspace.upgrade() {
                let focus = workspace.read(cx).settings_focus.clone();
                focus.focus(window, cx);
            }
        });
        cx.notify();
    }

    /// Hides the settings dialog.
    pub(crate) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_modal(Modal::Settings, window, cx);
    }

    /// Shows `page` in the settings dialog.
    pub(crate) fn set_settings_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.settings_page != page {
            self.settings_page = page;
            cx.notify();
        }
    }

    /// The content of the settings dialog: pages on the left, the controls of the current page on the right.
    ///
    /// Controls run the same [`Cmd`] as their menu or palette entry, so a setting is applied and saved the same way
    /// wherever it is changed.
    pub(crate) fn settings_body(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ws = cx.entity().downgrade();
        let run: Runner = std::rc::Rc::new(move |cmd, window, cx| {
            if let Some(ws) = ws.upgrade() {
                ws.update(cx, |w, cx| w.run_cmd(cmd, window, cx));
            }
        });
        let current = self.settings_page;
        let nav: Vec<_> = current
            .listed()
            .into_iter()
            .map(|p| {
                let on = p == current;
                ui::plain_button(SharedString::from(format!("settings-page-{p:?}")))
                    .h(ui::height(ui::Control::ListRow))
                    .w_full()
                    .pl(px(SPACE_8))
                    .pr(px(SPACE_10))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .flex()
                    .items_center()
                    .justify_start()
                    .gap(px(SPACE_6))
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::MEDIUM)
                    .role(Role::Tab)
                    .accessibility_label(SharedString::from(p.label()))
                    .selected(on)
                    .toggled(on)
                    .tab_stop(false)
                    .when(on, |d| d.bg(tokens.selected).text_color(tokens.text))
                    .when(!on, |d| d.text_color(tokens.text_muted))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_settings_page(p, cx)))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_6))
                            .child(ui::icon_sized(
                                p.icon(),
                                if on { tokens.text } else { tokens.text_muted },
                                ui::IconSize::Inline,
                            ))
                            .child(p.label()),
                    )
            })
            .collect();
        let body = match current {
            Page::Appearance => self.settings_appearance(tokens, &run, cx),
            Page::Accessibility => self.settings_accessibility(tokens, cx),
            Page::Editing => self.settings_editing(tokens, &run, cx),
            Page::Presentations => self.settings_presentations(tokens, cx),
            Page::Files => self.settings_files(tokens, cx),
            Page::Export => self.settings_export(tokens, cx),
            Page::Shortcuts => self.settings_shortcuts(tokens, cx),
            Page::Language => self.settings_language(tokens, cx),
            Page::About => self.settings_about(tokens, cx),
            Page::Credits => self.settings_credits(tokens, cx),
        };
        let own_scroll = matches!(current, Page::Shortcuts | Page::Credits);
        div()
            .id("settings")
            .w_full()
            .h(px(640.0))
            .flex()
            .child(
                div()
                    .id("settings-nav")
                    .role(Role::TabList)
                    .track_focus(&self.settings_focus)
                    .tab_stop(true)
                    .w(px(208.0))
                    .flex_none()
                    .px(px(SPACE_8))
                    .py(px(SPACE_16))
                    .bg(tokens.panel)
                    .rounded_l(cx.theme().radius_lg)
                    .border_r_1()
                    .border_color(tokens.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_2))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        let delta = match event.keystroke.key.as_str() {
                            "down" => 1,
                            "up" => -1,
                            "home" => -(Page::ALL.len() as isize),
                            "end" => Page::ALL.len() as isize,
                            _ => return,
                        };
                        let page = this.settings_page.step(delta);
                        this.set_settings_page(page, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .px(px(SPACE_10))
                            .pb(px(SPACE_12))
                            .text_size(ui::text_size(ui::TextRole::Body))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("settings.title")),
                    )
                    .children(nav),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(60.0))
                            .flex_none()
                            .px(px(SPACE_24))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(ui::text_size(ui::TextRole::Title))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(current.label()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(SPACE_8))
                                    .child(settings_key(tokens, tr!("settings.close_key")))
                                    .child(
                                        ui::icon_button(
                                            tokens,
                                            "settings-close",
                                            IconName::X,
                                            false,
                                        )
                                        .tooltip(tr!("settings.close"))
                                        .accessibility_label(tr!("settings.close"))
                                        .on_click(
                                            cx.listener(|this, _, window, cx| {
                                                this.close_settings(window, cx)
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .child(if own_scroll {
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex()
                            .flex_col()
                            .child(body)
                            .into_any_element()
                    } else {
                        div()
                            .id("settings-body")
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .px(px(SPACE_24))
                            .pb(px(SPACE_16))
                            .child(body)
                            .into_any_element()
                    }),
            )
    }
}

/// The small key cap that names the key closing the dialog.
fn settings_key(tokens: &Tokens, key: &'static str) -> impl IntoElement {
    div()
        .h(ui::height(ui::Control::Chip))
        .px(px(SPACE_6))
        .flex()
        .items_center()
        .rounded(ui::radius(ui::Component::Chip))
        .bg(tokens.recessed)
        .border_1()
        .border_color(tokens.hairline)
        .font_family(crate::theme::MONO_FONT)
        .text_size(ui::text_size(ui::TextRole::Chip))
        .text_color(tokens.text_muted)
        .child(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::modal::tests::{settle, window};
    use gpui::{Focusable as _, TestAppContext};

    fn open(cx: &mut gpui::VisualTestContext, workspace: &gpui::Entity<Workspace>) {
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.open_settings(window, cx)));
        settle(cx);
        let focus = workspace.read_with(cx, |this, _| this.settings_focus.clone());
        cx.update(|window, cx| focus.focus(window, cx));
        settle(cx);
    }

    fn page(cx: &mut gpui::VisualTestContext, workspace: &gpui::Entity<Workspace>) -> Page {
        workspace.read_with(cx, |this, _| this.settings_page)
    }

    #[gpui::test]
    fn the_arrow_keys_step_through_the_pages_and_home_and_end_reach_the_ends(
        cx: &mut TestAppContext,
    ) {
        let (cx, workspace) = window(cx);
        open(cx, &workspace);
        assert_eq!(page(cx, &workspace), Page::Appearance);
        cx.simulate_keystrokes("down down");
        settle(cx);
        assert_eq!(page(cx, &workspace), Page::Editing);
        cx.simulate_keystrokes("up");
        settle(cx);
        assert_eq!(page(cx, &workspace), Page::Accessibility);
        cx.simulate_keystrokes("end");
        settle(cx);
        assert_eq!(page(cx, &workspace), Page::Credits);
        cx.simulate_keystrokes("down");
        settle(cx);
        assert_eq!(page(cx, &workspace), Page::Credits);
        cx.simulate_keystrokes("home");
        settle(cx);
        assert_eq!(page(cx, &workspace), Page::Appearance);
    }

    #[test]
    fn presentations_is_listed_only_while_editing_or_presentations_is_open() {
        assert!(!Page::Appearance.listed().contains(&Page::Presentations));
        assert!(Page::Editing.listed().contains(&Page::Presentations));
        assert!(Page::Presentations.listed().contains(&Page::Presentations));
        assert_eq!(Page::Accessibility.step(1), Page::Editing);
        assert_eq!(Page::Editing.step(1), Page::Presentations);
        assert_eq!(Page::Files.step(-1), Page::Editing);
    }

    #[gpui::test]
    fn every_page_draws(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        open(cx, &workspace);
        for page in Page::ALL {
            workspace.update(cx, |this, cx| this.set_settings_page(page, cx));
            settle(cx);
        }
    }

    #[gpui::test]
    fn the_name_typed_in_editing_is_saved_with_the_settings(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        open(cx, &workspace);
        workspace.update(cx, |this, cx| this.set_settings_page(Page::Editing, cx));
        settle(cx);
        let input = workspace.read_with(cx, |this, cx| {
            this.panes.author_input.read(cx).focus_handle(cx)
        });
        cx.update(|window, cx| input.focus(window, cx));
        cx.simulate_input("Ana Beatriz");
        settle(cx);
        assert_eq!(
            workspace.read_with(cx, |this, _| this.settings.author.clone()),
            "Ana Beatriz"
        );
        assert_eq!(crate::io::Settings::load().author, "Ana Beatriz");
    }

    #[gpui::test]
    fn an_export_default_changed_in_settings_is_kept(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        workspace.update(cx, |this, _| {
            this.settings.export.scale = 3;
            this.settings.export.transparent = true;
            this.settings.save();
        });
        let saved = crate::io::Settings::load().export;
        assert_eq!(saved.scale, 3);
        assert!(saved.transparent);
    }

    #[test]
    fn a_saturated_accent_near_the_error_hue_is_called_out() {
        let danger = gpui::rgb(0xC2410C);
        assert!(pages::reads_like_error(gpui::rgb(0xC41E3A), danger));
        assert!(pages::reads_like_error(gpui::rgb(0xF25C05), danger));
        assert!(!pages::reads_like_error(gpui::rgb(0x2448D8), danger));
        assert!(!pages::reads_like_error(gpui::rgb(0x2E3440), danger));
    }
}
