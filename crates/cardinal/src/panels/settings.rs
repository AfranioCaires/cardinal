use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, App, Context, FontWeight, IntoElement, SharedString, Styled, Window,
};
use gpui_kit_assets::IconName;

use crate::commands::Cmd;
use crate::shell::modal::Modal;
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
    Accessibility,
    Editing,
    Files,
    General,
    About,
}

impl Page {
    const ALL: [Page; 6] = [
        Page::Appearance,
        Page::Accessibility,
        Page::Editing,
        Page::Files,
        Page::General,
        Page::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Appearance => tr!("settings.page.appearance"),
            Page::Accessibility => tr!("settings.page.accessibility"),
            Page::Editing => tr!("settings.page.editing"),
            Page::Files => tr!("settings.page.files"),
            Page::General => tr!("settings.page.general"),
            Page::About => tr!("settings.page.about"),
        }
    }

    fn icon(self) -> IconName {
        match self {
            Page::Appearance => IconName::Palette,
            Page::Accessibility => IconName::Accessibility,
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
        self.close_app_menu(window, cx);
        self.open_modal(Modal::Settings, window, cx);
        cx.notify();
    }

    /// Hides the settings dialog.
    pub(crate) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_modal(Modal::Settings, window, cx);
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
        let hov = tokens.hover;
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
                    .when(on, |d| {
                        d.bg(tokens.accent_wash).text_color(tokens.accent_text)
                    })
                    .when(!on, |d| d.hover(move |s| s.bg(hov)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_page = p;
                        cx.notify();
                    }))
                    .child(ui::icon(
                        p.icon(),
                        if on {
                            tokens.accent_text
                        } else {
                            tokens.text_muted
                        },
                        15.0,
                    ))
                    .child(p.label())
            })
            .collect();
        let body = match current {
            Page::Appearance => self.settings_appearance(tokens, &run, cx),
            Page::Accessibility => self.settings_accessibility(tokens, cx),
            Page::Editing => self.settings_editing(tokens, &run, cx),
            Page::Files => self.settings_files(tokens, cx),
            Page::General => self.settings_general(tokens, cx),
            Page::About => self.settings_about(tokens, cx),
        };
        div()
            .id("settings")
            .w_full()
            .h(px(580.0))
            .flex()
            .child(
                div()
                    .w(px(210.0))
                    .flex_none()
                    .p(px(12.0))
                    .bg(tokens.panel)
                    .border_r_1()
                    .border_color(tokens.hairline)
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
                            .border_color(tokens.hairline)
                            .flex()
                            .justify_end()
                            .child(
                                ui::button(
                                    tokens,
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
            )
    }
}
