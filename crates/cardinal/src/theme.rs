//! Color tokens and typography constants for the application chrome and the canvas.
//!
//! [`Tokens`] is the single palette every view reads from. A palette is built by
//! one of the constructors (light, dark, Solarized) and then recolored with an
//! accent by [`crate::themes::Appearance::resolve`]. [`apply`] pushes the result into
//! `gpui_component`'s global theme so stock widgets match the hand-built ones.
//! Views must take colors from `Tokens` rather than hard-coding hex values, or
//! they will not follow theme changes.

use cardinal_core::palette;
use cardinal_core::Color;
use gpui::{px, rgb, App, Hsla, Rgba, Window};
use gpui_component::{Theme, ThemeMode};

use crate::io::Accessibility;

/// The complete palette of one theme variant.
///
/// Colors are grouped as: surfaces (`chrome`, `panel`, `raised`), interaction
/// (`hover`, `hairline*`), text, accent, status colors, and the drawing surface
/// (`sheet` and everything after it).
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    /// True for dark variants; selects light or dark behavior wherever a color is derived rather than stored.
    pub dark: bool,
    /// Window frame: title bar, rail and status bar.
    pub chrome: Rgba,
    /// Side panels and dialog bodies, the base surface of the UI.
    pub panel: Rgba,
    /// Surfaces that sit above a panel: inputs, popovers, active segmented options.
    pub raised: Rgba,
    /// Translucent overlay for hovered rows and buttons, so it works on any surface.
    pub hover: Rgba,
    /// Subtle divider between regions.
    pub hairline: Rgba,
    /// Border of controls that must be visible against the panel.
    pub hairline_strong: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    /// Lowest-emphasis text such as disabled labels and placeholders.
    pub text_faint: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    /// Accent shade tuned to stay legible as text on `panel`, which `accent` itself may not be.
    pub accent_text: Rgba,
    /// Text and icons drawn on top of `accent`.
    pub on_accent: Rgba,
    /// Pale accent used as the background of active or selected controls.
    pub accent_wash: Rgba,
    pub danger: Rgba,
    pub danger_wash: Rgba,
    pub warning: Rgba,
    pub success: Rgba,
    /// Canvas background, the paper the diagram is drawn on.
    pub sheet: Rgba,
    /// Dots or lines of the canvas background pattern.
    pub grid: Rgba,
    /// Default stroke and label color of diagram elements.
    pub ink: Rgba,
    /// Secondary diagram text such as cardinality labels and notes.
    pub ink_muted: Rgba,
    /// Default fill of diagram elements.
    pub shape_fill: Rgba,
    /// Fill of table headers in the logical model.
    pub header_fill: Rgba,
    /// Outline and handles of selected elements.
    pub selection: Rgba,
    /// Translucent fill of the selection rectangle and selected elements.
    pub selection_wash: Rgba,
    pub shadow: Hsla,
}

#[cfg(target_os = "windows")]
mod fonts {
    pub const UI: &str = "Segoe UI";
    pub const MONO: &str = "Cascadia Mono";
}
#[cfg(target_os = "macos")]
mod fonts {
    pub const UI: &str = ".SystemUIFont";
    pub const MONO: &str = "Menlo";
}
#[cfg(target_family = "wasm")]
mod fonts {
    pub const UI: &str = "Inter";
    pub const MONO: &str = "Fira Mono";
}
#[cfg(not(any(target_os = "windows", target_os = "macos", target_family = "wasm")))]
mod fonts {
    pub const UI: &str = "Inter";
    pub const MONO: &str = "DejaVu Sans Mono";
}
/// Family used for interface text: the platform UI font, or the bundled Inter where none is available.
pub const UI_FONT: &str = fonts::UI;
/// Monospace family for code, SQL and key hints.
pub const MONO_FONT: &str = fonts::MONO;

/// Base interface text size, in pixels.
pub const UI_SIZE: f32 = 13.0;
/// Width of the tool rail, in pixels.
pub const RAIL_W: f32 = 44.0;
/// Height of the status bar, in pixels.
pub const STATUS_H: f32 = 24.0;

fn c(hex: u32) -> Rgba {
    rgb(hex)
}

fn a(hex: u32, alpha: f32) -> Rgba {
    let mut color = rgb(hex);
    color.a = alpha;
    color
}

fn to_color(color: Rgba) -> Color {
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color(byte(color.r), byte(color.g), byte(color.b), 255)
}

fn from_color(color: Color, alpha: f32) -> Rgba {
    let channel = |byte: u8| byte as f32 / 255.0;
    Rgba {
        r: channel(color.0),
        g: channel(color.1),
        b: channel(color.2),
        a: alpha,
    }
}

impl Tokens {
    /// These tokens adjusted for the user's colour vision and contrast settings.
    ///
    /// A colour-vision mode swaps the status colours and the selection colour for the safe ones of
    /// [`palette::status`]; high contrast then pushes text, borders and status colours to at least
    /// [`palette::AAA`] (borders to 3:1) against the surface they sit on.
    pub fn with_accessibility(mut self, access: &Accessibility) -> Self {
        let vision = access.color_vision;
        if !vision.is_standard() {
            let status = palette::status(vision, self.dark);
            self.danger = from_color(status.error, 1.0);
            self.warning = from_color(status.warning, 1.0);
            self.success = status.success.map_or(self.text, |c| from_color(c, 1.0));
            let (danger, base) = (self.danger, self.panel);
            self.danger_wash = Rgba {
                r: base.r + (danger.r - base.r) * 0.14,
                g: base.g + (danger.g - base.g) * 0.14,
                b: base.b + (danger.b - base.b) * 0.14,
                a: 1.0,
            };
            if let Some(selection) = status.selection {
                self.selection = from_color(selection, 1.0);
                self.selection_wash = Rgba {
                    a: self.selection_wash.a,
                    ..self.selection
                };
            }
        }
        if access.high_contrast {
            let (panel, sheet, accent) = (
                to_color(self.panel),
                to_color(self.sheet),
                to_color(self.accent),
            );
            let lift = |color: Rgba, background: Color, minimum: f32| {
                from_color(
                    palette::with_contrast(to_color(color), background, minimum),
                    1.0,
                )
            };
            self.text = if self.dark {
                rgb(0xFFFFFF)
            } else {
                rgb(0x000000)
            };
            self.text_muted = lift(self.text_muted, panel, palette::AAA);
            self.text_faint = lift(self.text_faint, panel, palette::AAA);
            self.hairline = lift(self.hairline, panel, 3.0);
            self.hairline_strong = lift(self.hairline_strong, panel, 3.0);
            self.accent_text = lift(self.accent_text, panel, palette::AAA);
            self.on_accent = lift(self.on_accent, accent, palette::AAA);
            self.danger = lift(self.danger, panel, palette::AAA);
            self.warning = lift(self.warning, panel, palette::AAA);
            self.success = lift(self.success, panel, palette::AAA);
            self.ink = lift(self.ink, sheet, palette::AAA);
            self.ink_muted = lift(self.ink_muted, sheet, palette::AAA);
        }
        self
    }

    /// Default light palette. Image and PDF exports always use it, whatever the UI theme.
    pub fn light() -> Self {
        Self {
            dark: false,
            chrome: c(0xECEEF2),
            panel: c(0xF6F7F9),
            raised: c(0xFFFFFF),
            hover: a(0x1A2233, 0.06),
            hairline: c(0xDCE0E7),
            hairline_strong: c(0xC5CBD6),
            text: c(0x171A21),
            text_muted: c(0x535B69),
            text_faint: c(0x687080),
            accent: c(0x2448D8),
            accent_hover: c(0x1C3CBF),
            accent_text: c(0x1F40C8),
            on_accent: c(0xFFFFFF),
            accent_wash: c(0xE5EBFD),
            danger: c(0xB8322A),
            danger_wash: c(0xFBECEA),
            warning: c(0x8A5A00),
            success: c(0x1D7046),
            sheet: c(0xFFFFFF),
            grid: c(0xD3D8E1),
            ink: c(0x15171C),
            ink_muted: c(0x5C6370),
            shape_fill: c(0xFFFFFF),
            header_fill: c(0xF1F3F7),
            selection: c(0x2448D8),
            selection_wash: a(0x2448D8, 0.08),
            shadow: gpui::hsla(222.0 / 360.0, 0.25, 0.12, 0.16),
        }
    }

    /// Solarized light palette (Solarized by Ethan Schoonover, https://ethanschoonover.com/solarized/); text shades are one step darker than canonical so small labels stay readable.
    pub fn solarized_light() -> Self {
        Self {
            dark: false,
            chrome: c(0xEEE8D5),
            panel: c(0xF5EFDC),
            raised: c(0xFDF6E3),
            hover: a(0x586E75, 0.08),
            hairline: c(0xE2DBC4),
            hairline_strong: c(0xD0C8AE),
            text: c(0x073642),
            text_muted: c(0x586E75),
            text_faint: c(0x6F8289),
            accent: c(0x268BD2),
            accent_hover: c(0x1F7ABD),
            accent_text: c(0x1D6FA8),
            on_accent: c(0xFDF6E3),
            accent_wash: c(0xDCE8E6),
            danger: c(0xC4271F),
            danger_wash: c(0xF8E2D2),
            warning: c(0x8F6B00),
            success: c(0x5F7000),
            sheet: c(0xFDF6E3),
            grid: c(0xE4DCC4),
            ink: c(0x073642),
            ink_muted: c(0x586E75),
            shape_fill: c(0xFDF6E3),
            header_fill: c(0xF1EAD4),
            selection: c(0x268BD2),
            selection_wash: a(0x268BD2, 0.10),
            shadow: gpui::hsla(45.0 / 360.0, 0.3, 0.2, 0.14),
        }
    }

    /// Solarized dark palette; see [`Tokens::solarized_light`] for the contrast adjustment.
    pub fn solarized_dark() -> Self {
        Self {
            dark: true,
            chrome: c(0x00222B),
            panel: c(0x002B36),
            raised: c(0x073642),
            hover: a(0x93A1A1, 0.08),
            hairline: c(0x0B3B47),
            hairline_strong: c(0x184B57),
            text: c(0xA6B3B3),
            text_muted: c(0x8A9A9B),
            text_faint: c(0x6E8287),
            accent: c(0x268BD2),
            accent_hover: c(0x3B9BE0),
            accent_text: c(0x4FA7E4),
            on_accent: c(0x002B36),
            accent_wash: c(0x0A3D56),
            danger: c(0xE5534F),
            danger_wash: c(0x2E2A30),
            warning: c(0xC69A1A),
            success: c(0x9BAE1A),
            sheet: c(0x002B36),
            grid: c(0x0D3C47),
            ink: c(0xA6B3B3),
            ink_muted: c(0x6E8287),
            shape_fill: c(0x03303C),
            header_fill: c(0x073642),
            selection: c(0x268BD2),
            selection_wash: a(0x268BD2, 0.16),
            shadow: gpui::hsla(0.0, 0.0, 0.0, 0.5),
        }
    }

    /// Default dark palette, used when the resolved theme is dark and no other palette is chosen.
    pub fn dark() -> Self {
        Self {
            dark: true,
            chrome: c(0x16181C),
            panel: c(0x1B1E23),
            raised: c(0x23272E),
            hover: a(0xE8ECF4, 0.06),
            hairline: c(0x2C3038),
            hairline_strong: c(0x3A3F49),
            text: c(0xE7E9ED),
            text_muted: c(0xA3A9B4),
            text_faint: c(0x8A919E),
            accent: c(0x5B7CFF),
            accent_hover: c(0x7390FF),
            accent_text: c(0x8EA5FF),
            on_accent: c(0x0B1030),
            accent_wash: c(0x222C4F),
            danger: c(0xF07167),
            danger_wash: c(0x3A2022),
            warning: c(0xE0B252),
            success: c(0x5DCB8E),
            sheet: c(0x111316),
            grid: c(0x2A2E35),
            ink: c(0xE9EBEF),
            ink_muted: c(0x9AA1AD),
            shape_fill: c(0x17191D),
            header_fill: c(0x1E2126),
            selection: c(0x6F8CFF),
            selection_wash: a(0x6F8CFF, 0.12),
            shadow: gpui::hsla(0.0, 0.0, 0.0, 0.5),
        }
    }
}

fn h(color: Rgba) -> Hsla {
    color.into()
}

/// Installs `chosen` as the active `gpui_component` theme: mode, fonts, radii and the color slots the stock widgets read.
///
/// Pass the `window` when one is available so it repaints immediately. Scrollbars are
/// always visible and the library's shadows are disabled to match the flat chrome.
pub fn apply(chosen: &Tokens, window: Option<&mut Window>, cx: &mut App) {
    let tokens = *chosen;
    let dark = tokens.dark;
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        window,
        cx,
    );
    Theme::update(cx, |th| {
        th.font_family = UI_FONT.into();
        th.font_size = px(UI_SIZE);
        th.mono_font_family = MONO_FONT.into();
        th.mono_font_size = px(12.5);
        th.radius = px(5.0);
        th.radius_lg = px(8.0);
        th.scrollbar_mode = gpui_component::scroll::ScrollbarMode::Always;
        th.shadow = false;
        let theme_color = &mut th.colors;
        theme_color.background = h(tokens.panel);
        theme_color.foreground = h(tokens.text);
        theme_color.border = h(tokens.hairline_strong);
        theme_color.input = h(tokens.hairline_strong);
        theme_color.ring = h(tokens.accent);
        theme_color.caret = h(tokens.accent);
        theme_color.selection = h(Rgba {
            a: if dark { 0.35 } else { 0.22 },
            ..tokens.accent
        });
        theme_color.primary = h(tokens.accent);
        theme_color.primary_hover = h(tokens.accent_hover);
        theme_color.primary_active = h(tokens.accent_hover);
        theme_color.primary_foreground = h(tokens.on_accent);
        theme_color.muted = h(tokens.chrome);
        theme_color.muted_foreground = h(tokens.text_muted);
        theme_color.accent = h(tokens.hover);
        theme_color.accent_foreground = h(tokens.text);
        theme_color.popover = h(tokens.raised);
        theme_color.popover_foreground = h(tokens.text);
        theme_color.title_bar = h(tokens.chrome);
        theme_color.title_bar_border = h(tokens.hairline);
        theme_color.secondary = h(tokens.chrome);
        theme_color.secondary_hover = h(tokens.hover);
        theme_color.secondary_foreground = h(tokens.text);
        theme_color.list = h(tokens.panel);
        theme_color.list_hover = h(tokens.hover);
        theme_color.list_active = h(tokens.accent_wash);
        theme_color.list_active_border = h(tokens.accent);
        theme_color.scrollbar = gpui::transparent_black();
        theme_color.scrollbar_thumb = h(tokens.hairline_strong);
        theme_color.scrollbar_thumb_hover = h(tokens.text_faint);
        theme_color.danger = h(tokens.danger);
        theme_color.window_border = h(tokens.hairline);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::palette::ColorVision;

    fn ratio(a: Rgba, b: Rgba) -> f32 {
        palette::contrast_ratio(to_color(a), to_color(b))
    }

    #[test]
    fn high_contrast_lifts_text_and_borders_in_both_modes() {
        let access = Accessibility {
            high_contrast: true,
            ..Default::default()
        };
        for base in [Tokens::light(), Tokens::dark()] {
            let tokens = base.with_accessibility(&access);
            assert!(ratio(tokens.text_muted, tokens.panel) >= palette::AAA);
            assert!(ratio(tokens.text_faint, tokens.panel) >= palette::AAA);
            assert!(ratio(tokens.hairline_strong, tokens.panel) >= 3.0);
            assert!(ratio(tokens.danger, tokens.panel) >= palette::AAA);
        }
    }

    #[test]
    fn colour_vision_makes_success_plain_text_and_selection_blue() {
        let access = Accessibility {
            color_vision: ColorVision::Deuteranopia,
            ..Default::default()
        };
        let tokens = Tokens::light().with_accessibility(&access);
        assert_eq!(tokens.success, tokens.text);
        assert_ne!(tokens.danger, tokens.success);
        assert_eq!(tokens.selection, rgb(0x0072B2));
        assert_eq!(
            Tokens::light()
                .with_accessibility(&Accessibility::default())
                .danger,
            Tokens::light().danger
        );
    }
}
