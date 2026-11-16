//! Theme operations: light/dark mode, theme family, accent color and persistence of the choice.
use super::*;

use gpui::{Context, Window};

use crate::theme::{self};

impl Workspace {
    /// Switches between light and dark, leaving the `System` mode.
    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = if self.theme.tokens.dark {
            crate::themes::Mode::Light
        } else {
            crate::themes::Mode::Dark
        };
        self.set_mode(mode, window, cx);
    }

    pub fn set_family(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let appearance = self.theme.appearance.with_family(id);
        self.set_appearance(appearance, window, cx);
    }

    pub fn set_mode(
        &mut self,
        mode: crate::themes::Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let appearance = crate::themes::Appearance {
            mode,
            ..self.theme.appearance.clone()
        };
        self.set_appearance(appearance, window, cx);
    }

    pub fn set_accent(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let appearance = crate::themes::Appearance {
            accent: id,
            ..self.theme.appearance.clone()
        };
        self.set_appearance(appearance, window, cx);
    }

    /// Resolves and applies `a`; the choice is saved only when it differs from the current one.
    pub fn set_appearance(
        &mut self,
        a: crate::themes::Appearance,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tokens = a.resolve(crate::workspace::os_dark(window));
        if a != self.theme.appearance {
            a.save(&mut self.settings);
            self.settings.save();
        }
        theme::apply(&tokens, Some(window), cx);
        self.theme = crate::workspace::Theme {
            appearance: a,
            tokens,
        };
        cx.notify();
    }
}
