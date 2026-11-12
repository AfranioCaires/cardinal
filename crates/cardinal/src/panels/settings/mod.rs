use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, App, Context, FontWeight, IntoElement, KeyDownEvent, SharedString, Styled,
    Window,
};
use gpui_kit_assets::IconName;

use crate::panels::palette::Cmd;
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// The searchable language list.
mod language;
/// The controls of each page.
mod pages;

/// A page of the settings dialog, listed in its sidebar.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Appearance,
    Editing,
    Files,
    General,
    About,
}

impl Page {
    const ALL: [Page; 5] = [
        Page::Appearance,
        Page::Editing,
        Page::Files,
        Page::General,
        Page::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Appearance => tr!("settings.page.appearance"),
            Page::Editing => tr!("settings.page.editing"),
            Page::Files => tr!("settings.page.files"),
            Page::General => tr!("settings.page.general"),
            Page::About => tr!("settings.page.about"),
        }
    }

    fn icon(self) -> IconName {
        match self {
            Page::Appearance => IconName::Palette,
            Page::Editing => IconName::Magnet,
            Page::Files => IconName::Download,
            Page::General => IconName::Settings,
            Page::About => IconName::Info,
        }
    }
}

/// Runs `cmd` on the workspace from a control's click handler, which only gets the window and the app.
pub(super) type Runner = std::rc::Rc<dyn Fn(Cmd, &mut Window, &mut App)>;

impl Workspace {
    /// Shows the settings dialog and moves focus into it.
    pub(crate) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = true;
        self.app_menu = None;
        self.confirm_focus.focus(window, cx);
        cx.notify();
    }

    /// Hides the settings dialog and returns focus to the canvas.
    pub(crate) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = false;
        self.canvas_focus.focus(window, cx);
        cx.notify();
    }

    /// Renders the settings dialog: pages on the left, the controls of the current page on the right.
    ///
    /// Controls run the same [`Cmd`] as their menu or palette entry, so a setting is applied and saved the same way
    /// wherever it is changed.
    pub(crate) fn render_settings(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let ws = cx.entity().downgrade();
        let run: Runner = std::rc::Rc::new(move |cmd, window, cx| {
            let _ = ws.update(cx, |w, cx| w.run_cmd(cmd, window, cx));
        });
        let hov = t.hover;
        let current = self.settings_page;
        let nav: Vec<_> = Page::ALL
            .into_iter()
            .map(|p| {
                let on = p == current;
                div()
                    .id(SharedString::from(format!("settings-page-{p:?}")))
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .text_size(px(13.0))
                    .when(on, |d| d.bg(t.accent_wash).text_color(t.accent_text))
                    .when(!on, |d| d.hover(move |s| s.bg(hov)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_page = p;
                        cx.notify();
                    }))
                    .child(ui::icon(
                        p.icon(),
                        if on { t.accent_text } else { t.text_muted },
                        15.0,
                    ))
                    .child(p.label())
            })
            .collect();
        let body = match current {
            Page::Appearance => self.settings_appearance(t, &run, cx),
            Page::Editing => self.settings_editing(t, &run, cx),
            Page::Files => self.settings_files(t, cx),
            Page::General => self.settings_general(t, cx),
            Page::About => self.settings_about(t, cx),
        };
        let dialog = div()
            .id("settings")
            .track_focus(&self.confirm_focus)
            .w(px(820.0))
            .h(px(580.0))
            .max_w_full()
            .max_h_full()
            .flex()
            .bg(t.raised)
            .rounded(px(10.0))
            .border_1()
            .border_color(t.hairline_strong)
            .p(px(1.0))
            .overflow_hidden()
            .shadow(vec![gpui::BoxShadow {
                color: t.shadow,
                offset: gpui::point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.close_settings(window, cx);
                }
            }))
            .child(
                div()
                    .w(px(210.0))
                    .flex_none()
                    .p(px(12.0))
                    .rounded_tl(px(9.0))
                    .rounded_bl(px(9.0))
                    .bg(t.panel)
                    .border_r_1()
                    .border_color(t.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .px(px(10.0))
                            .pt(px(6.0))
                            .pb(px(12.0))
                            .text_size(px(15.0))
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
                            .id("settings-body")
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .px(px(24.0))
                            .py(px(20.0))
                            .flex()
                            .flex_col()
                            .gap(px(20.0))
                            .child(
                                div()
                                    .text_size(px(17.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(current.label()),
                            )
                            .child(body),
                    )
                    .child(
                        div()
                            .px(px(24.0))
                            .py(px(12.0))
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .justify_end()
                            .child(
                                ui::button(
                                    t,
                                    "settings-close",
                                    tr!("settings.close"),
                                    Kind::Primary,
                                )
                                .h(px(30.0))
                                .px(px(14.0))
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.close_settings(window, cx),
                                )),
                            ),
                    ),
            );
        div()
            .id("settings-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(if t.dark {
                gpui::hsla(0.0, 0.0, 0.0, 0.45)
            } else {
                gpui::hsla(220.0 / 360.0, 0.2, 0.2, 0.18)
            })
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.close_settings(window, cx)))
            .child(dialog)
    }
}
