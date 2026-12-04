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
use std::rc::Rc;

use gpui::{rgb, App, Hsla, Rgba, SharedString};
use gpui_component::scroll::ScrollbarMode;
use gpui_component::{Theme, ThemeConfig, ThemeMode};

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

/// Family used for interface text: Inter, bundled on every platform (DESIGN.md, Brand).
pub const UI_FONT: &str = "Inter";
/// Family for titles from 28 px up: Geist, bundled on every platform (DESIGN.md, Brand).
pub const DISPLAY_FONT: &str = "Geist";
/// Monospace family for data, values, code and identifiers: Fragment Mono, bundled on every platform.
pub const MONO_FONT: &str = "Fragment Mono";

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

    /// Default light palette (DESIGN.md: pure greys, no tint). Image and PDF exports always use it, whatever the UI theme.
    pub fn light() -> Self {
        Self {
            dark: false,
            chrome: c(0xFAFAFA),
            panel: c(0xFFFFFF),
            raised: c(0xFFFFFF),
            hover: a(0x000000, 0.05),
            hairline: c(0xEAEAEA),
            hairline_strong: c(0xD4D4D4),
            text: c(0x0A0A0A),
            text_muted: c(0x5C5C5C),
            text_faint: c(0x6B6B6B),
            accent: c(0xC41E3A),
            accent_hover: c(0xA81832),
            accent_text: c(0xC41E3A),
            on_accent: c(0xFFFFFF),
            accent_wash: c(0xFBE8EB),
            danger: c(0xC2410C),
            danger_wash: c(0xFDF0E9),
            warning: c(0x7A6200),
            success: c(0x1D7046),
            sheet: c(0xFFFFFF),
            grid: c(0xE5E5E5),
            ink: c(0x0A0A0A),
            ink_muted: c(0x5C5C5C),
            shape_fill: c(0xFFFFFF),
            header_fill: c(0xF5F5F5),
            selection: c(0xC41E3A),
            selection_wash: a(0xC41E3A, 0.08),
            shadow: gpui::hsla(0.0, 0.0, 0.0, 0.05),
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
            text_muted: c(0x4E656D),
            text_faint: c(0x536970),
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
            text_muted: c(0x96A6A7),
            text_faint: c(0x8FA5A9),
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

    /// Default dark palette (DESIGN.md: pure greys, no tint), used when the resolved theme is dark and no other palette is chosen.
    pub fn dark() -> Self {
        Self {
            dark: true,
            chrome: c(0x0A0A0A),
            panel: c(0x111111),
            raised: c(0x171717),
            hover: a(0xFFFFFF, 0.07),
            hairline: c(0x222222),
            hairline_strong: c(0x333333),
            text: c(0xEDEDED),
            text_muted: c(0xA1A1A1),
            text_faint: c(0x8F8F8F),
            accent: c(0xFF5C72),
            accent_hover: c(0xFF7A8C),
            accent_text: c(0xFF5C72),
            on_accent: c(0x2A0A0D),
            accent_wash: c(0x3A1A21),
            danger: c(0xFF7A45),
            danger_wash: c(0x2E1A12),
            warning: c(0xE2BE45),
            success: c(0x5DCB8E),
            sheet: c(0x0A0A0A),
            grid: c(0x262626),
            ink: c(0xEDEDED),
            ink_muted: c(0xA1A1A1),
            shape_fill: c(0x111111),
            header_fill: c(0x171717),
            selection: c(0xFF5C72),
            selection_wash: a(0xFF5C72, 0.14),
            shadow: gpui::hsla(0.0, 0.0, 0.0, 0.4),
        }
    }
}

fn hex(color: Rgba) -> SharedString {
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        byte(color.r),
        byte(color.g),
        byte(color.b),
        byte(color.a)
    )
    .into()
}

fn mix(color: Rgba, base: Rgba, amount: f32) -> Rgba {
    let blend = |from: f32, to: f32| from * amount + to * (1.0 - amount);
    Rgba {
        r: blend(color.r, base.r),
        g: blend(color.g, base.g),
        b: blend(color.b, base.b),
        a: 1.0,
    }
}

fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
}

/// The kit theme generated from `tokens`: fonts, radii and every colour slot the stock widgets read.
///
/// The slots the kit would otherwise derive from its own blue (focus ring, switches, sliders, tabs,
/// sidebars, lists, links) are set from the accent and the neutrals, so a kit widget follows the
/// user's family, accent and accessibility settings.
pub fn kit_config(tokens: &Tokens) -> ThemeConfig {
    let mut config = ThemeConfig::default();
    config.name = if tokens.dark {
        "Cardinal Dark"
    } else {
        "Cardinal Light"
    }
    .into();
    config.mode = if tokens.dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    config.font_family = Some(UI_FONT.into());
    config.font_size = Some(UI_SIZE);
    config.mono_font_family = Some(MONO_FONT.into());
    config.mono_font_size = Some(12.5);
    // DESIGN.md radii: 8 for controls (the kit derives 4 for chips and checks from it), 14 for dialogs.
    config.radius = Some(8);
    config.radius_lg = Some(14);
    config.shadow = Some(false);

    let slot = |color: Rgba| Some(hex(color));
    let colors = &mut config.colors;
    colors.background = slot(tokens.panel);
    colors.foreground = slot(tokens.text);
    colors.border = slot(tokens.hairline_strong);
    colors.input = slot(tokens.hairline_strong);
    colors.ring = slot(tokens.accent);
    colors.caret = slot(tokens.accent);
    // The kit caps the selection alpha at 0.3.
    colors.selection = slot(with_alpha(
        tokens.accent,
        if tokens.dark { 0.3 } else { 0.22 },
    ));
    colors.muted = slot(tokens.chrome);
    colors.muted_foreground = slot(tokens.text_muted);
    colors.accent = slot(tokens.hover);
    colors.accent_foreground = slot(tokens.text);
    colors.popover = slot(tokens.raised);
    colors.popover_foreground = slot(tokens.text);
    colors.overlay = slot(with_alpha(
        rgb(0x000000),
        if tokens.dark { 0.5 } else { 0.3 },
    ));
    colors.window_border = slot(tokens.hairline);

    colors.primary = slot(tokens.accent);
    colors.primary_hover = slot(tokens.accent_hover);
    colors.primary_active = slot(tokens.accent_hover);
    colors.primary_foreground = slot(tokens.on_accent);
    // DESIGN.md keeps the accent for selection, focus and the active marker; the primary button is ink.
    colors.button_primary = slot(tokens.text);
    colors.button_primary_hover = slot(mix(tokens.text, tokens.panel, 0.86));
    colors.button_primary_active = slot(mix(tokens.text, tokens.panel, 0.76));
    colors.button_primary_foreground = slot(tokens.panel);
    colors.secondary = slot(tokens.chrome);
    colors.secondary_hover = slot(tokens.hover);
    colors.secondary_active = slot(tokens.hairline);
    colors.secondary_foreground = slot(tokens.text);
    colors.info = slot(tokens.accent);
    colors.info_foreground = slot(tokens.on_accent);
    colors.danger = slot(tokens.danger);
    colors.warning = slot(tokens.warning);
    colors.success = slot(tokens.success);
    colors.link = slot(tokens.accent_text);
    colors.progress_bar = slot(tokens.accent);
    colors.slider_bar = slot(tokens.accent);
    colors.drag_border = slot(tokens.accent);
    colors.drop_target = slot(with_alpha(tokens.accent, 0.2));

    colors.switch = slot(tokens.hairline_strong);
    colors.switch_thumb = slot(if tokens.dark {
        tokens.text
    } else {
        tokens.raised
    });

    colors.title_bar = slot(tokens.chrome);
    colors.title_bar_border = slot(tokens.hairline);
    colors.status_bar = slot(tokens.chrome);
    colors.status_bar_border = slot(tokens.hairline);
    colors.tab_bar = slot(tokens.chrome);
    colors.tab_bar_segmented = slot(tokens.chrome);
    colors.tab = slot(tokens.chrome);
    // `text_muted` is tuned for `panel`; on the darker `chrome` of Solarized light it falls under 4.5:1.
    colors.tab_foreground = slot(from_color(
        palette::with_contrast(
            to_color(tokens.text_muted),
            to_color(tokens.chrome),
            palette::AA,
        ),
        1.0,
    ));
    colors.tab_active = slot(tokens.panel);
    colors.tab_active_foreground = slot(tokens.text);
    colors.sidebar = slot(tokens.panel);
    colors.sidebar_foreground = slot(tokens.text);
    colors.sidebar_border = slot(tokens.hairline);
    colors.sidebar_accent = slot(tokens.accent_wash);
    colors.sidebar_accent_foreground = slot(tokens.accent_text);
    colors.sidebar_primary = slot(tokens.accent);
    colors.sidebar_primary_foreground = slot(tokens.on_accent);

    colors.list = slot(tokens.panel);
    colors.list_hover = slot(tokens.hover);
    // The kit caps the active row alpha at 0.2, so the opaque `accent_wash` cannot go here.
    colors.list_active = slot(with_alpha(tokens.accent, 0.14));
    colors.list_active_border = slot(tokens.accent);
    colors.list_highlight_foreground = slot(tokens.accent_text);
    colors.table_active = slot(with_alpha(tokens.accent, 0.14));
    colors.table_active_border = slot(tokens.accent);

    colors.scrollbar = slot(with_alpha(tokens.panel, 0.0));
    colors.scrollbar_thumb = slot(tokens.hairline_strong);
    colors.scrollbar_thumb_hover = slot(tokens.text_faint);
    config
}

/// Installs `chosen` as the active `gpui_component` theme through [`kit_config`] and refreshes every window.
///
/// Scrollbars stay visible, so the canvas and long panels always show where they are.
pub fn apply(chosen: &Tokens, cx: &mut App) {
    let config = Rc::new(kit_config(chosen));
    Theme::update(cx, |theme| {
        theme.apply_config(&config);
        theme.scrollbar_mode = ScrollbarMode::Always;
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

    #[test]
    fn text_meets_aa_on_its_surfaces_in_every_family() {
        for family in &crate::themes::FAMILIES {
            for dark in [false, true] {
                let tokens = family.neutrals(dark);
                for (what, text, surfaces) in [
                    (
                        "text",
                        tokens.text,
                        [tokens.chrome, tokens.panel, tokens.raised, tokens.sheet],
                    ),
                    (
                        "muted",
                        tokens.text_muted,
                        [tokens.chrome, tokens.panel, tokens.raised, tokens.sheet],
                    ),
                    (
                        "ink",
                        tokens.ink,
                        [
                            tokens.sheet,
                            tokens.shape_fill,
                            tokens.header_fill,
                            tokens.sheet,
                        ],
                    ),
                ] {
                    for surface in surfaces {
                        let contrast = ratio(text, surface);
                        assert!(
                            contrast >= palette::AA,
                            "{} dark={dark} {what}: {contrast:.2}",
                            family.id
                        );
                    }
                }
                for surface in [tokens.panel, tokens.raised] {
                    let contrast = ratio(tokens.text_faint, surface);
                    assert!(
                        contrast >= palette::AA,
                        "{} dark={dark} faint: {contrast:.2}",
                        family.id
                    );
                }
            }
        }
    }

    #[test]
    fn default_family_carries_the_design_md_identity() {
        let light = crate::themes::Appearance {
            mode: crate::themes::Mode::Light,
            ..Default::default()
        }
        .resolve(false);
        let dark = crate::themes::Appearance::default().resolve(true);
        assert_eq!(
            [
                light.panel,
                light.chrome,
                light.hairline,
                light.accent,
                light.danger,
                light.warning
            ],
            [
                rgb(0xFFFFFF),
                rgb(0xFAFAFA),
                rgb(0xEAEAEA),
                rgb(0xC41E3A),
                rgb(0xC2410C),
                rgb(0x7A6200)
            ]
        );
        assert_eq!(
            [
                dark.chrome,
                dark.panel,
                dark.hairline,
                dark.accent,
                dark.danger,
                dark.warning
            ],
            [
                rgb(0x0A0A0A),
                rgb(0x111111),
                rgb(0x222222),
                rgb(0xFF5C72),
                rgb(0xFF7A45),
                rgb(0xE2BE45)
            ]
        );
        assert_eq!(MONO_FONT, "Fragment Mono");
        assert_eq!(DISPLAY_FONT, "Geist");
    }

    fn kit_theme(tokens: &Tokens) -> Theme {
        let mut theme = Theme::default();
        theme.apply_config(&Rc::new(kit_config(tokens)));
        theme
    }

    fn solid(color: Hsla) -> Rgba {
        color.into()
    }

    fn every_variant() -> Vec<(String, Tokens)> {
        let mut settings = vec![Accessibility::default()];
        settings.push(Accessibility {
            high_contrast: true,
            ..Default::default()
        });
        for vision in ColorVision::ALL {
            settings.push(Accessibility {
                color_vision: vision,
                ..Default::default()
            });
        }
        let mut variants = Vec::new();
        for family in &crate::themes::FAMILIES {
            for accent in family.accents {
                for dark in [false, true] {
                    let appearance = crate::themes::Appearance {
                        family: family.id,
                        mode: if dark {
                            crate::themes::Mode::Dark
                        } else {
                            crate::themes::Mode::Light
                        },
                        accent: accent.id,
                    };
                    for access in &settings {
                        let name = format!("{}/{}/dark={dark}/{access:?}", family.id, accent.id);
                        variants.push((name, appearance.resolve_with(false, access)));
                    }
                }
            }
        }
        variants
    }

    #[test]
    fn kit_accent_slots_take_the_users_accent_in_every_theme() {
        for (name, tokens) in every_variant() {
            let theme = kit_theme(&tokens);
            assert_eq!(theme.is_dark(), tokens.dark, "{name}");
            for slot in [
                theme.primary,
                theme.ring,
                theme.caret,
                theme.sidebar_primary,
                theme.slider_bar,
                theme.list_active_border,
            ] {
                assert_eq!(to_color(solid(slot)), to_color(tokens.accent), "{name}");
            }
            assert_eq!(
                to_color(solid(theme.primary_foreground)),
                to_color(tokens.on_accent),
                "{name}"
            );
            assert_eq!(
                to_color(solid(theme.background)),
                to_color(tokens.panel),
                "{name}"
            );
        }
    }

    #[test]
    fn kit_primary_button_is_ink_on_the_panel_in_every_theme() {
        for (name, tokens) in every_variant() {
            let theme = kit_theme(&tokens);
            assert_eq!(
                to_color(solid(theme.button_primary)),
                to_color(tokens.text),
                "{name}"
            );
            assert_eq!(
                to_color(solid(theme.button_primary_foreground)),
                to_color(tokens.panel),
                "{name}"
            );
        }
    }

    #[test]
    fn kit_text_meets_aa_on_its_background_in_every_theme() {
        for (name, tokens) in every_variant() {
            let theme = kit_theme(&tokens);
            for (what, text, background) in [
                ("foreground", theme.foreground, theme.background),
                ("muted", theme.muted_foreground, theme.background),
                ("popover", theme.popover_foreground, theme.popover),
                ("tab", theme.tab_active_foreground, theme.tab_active),
                ("tab bar", theme.tab_foreground, theme.tab),
                ("sidebar", theme.sidebar_foreground, theme.sidebar),
                (
                    "primary",
                    theme.button_primary_foreground,
                    theme.button_primary,
                ),
            ] {
                let contrast = ratio(solid(text), solid(background));
                assert!(contrast >= palette::AA, "{name} {what}: {contrast:.2}");
            }
        }
    }
}
