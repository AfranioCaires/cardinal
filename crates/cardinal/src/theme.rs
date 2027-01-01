//! Color tokens and typography constants for the application chrome and the canvas.
//!
//! [`Tokens`] is the single palette every view reads from. A palette is built by
//! one of the constructors (light, dark, Solarized) and then recolored with an
//! accent by [`crate::themes::Appearance::resolve`]. [`apply`] pushes the result into
//! `gpui_component`'s global theme so stock widgets match the hand-built ones.
//! Views must take colors from `Tokens` rather than hard-coding hex values, or
//! they will not follow theme changes.

// The screens adopt these tokens batch by batch; until then some have no caller.
#[allow(dead_code)]
pub mod tokens;

use cardinal_core::palette;
use cardinal_core::Color;
use std::rc::Rc;

use gpui::{px, rgb, App, Rgba, SharedString};
use gpui_base::{set_reduce_motion_preference, Easing, ReduceMotionPreference, TooltipDefaults};
use gpui_component::scroll::ScrollbarMode;
use gpui_component::{MotionTokens, Theme, ThemeConfig, ThemeMode};

use crate::settings::{Accessibility, MotionPreference};
use tokens::{Component, Motion, TextRole};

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
    /// Recessed areas: wells, tracks and the idle secondary button.
    pub recessed: Rgba,
    /// Translucent overlay for hovered rows and buttons, so it works on any surface.
    pub hover: Rgba,
    /// Translucent overlay for pressed rows and buttons.
    pub pressed: Rgba,
    /// Translucent overlay for selected rows and buttons.
    pub selected: Rgba,
    /// Subtle divider between regions.
    pub hairline: Rgba,
    /// Border of controls that must be visible against the panel.
    pub hairline_strong: Rgba,
    /// Border of a hovered control.
    pub border_hover: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    /// Lowest-emphasis text such as disabled labels and placeholders.
    pub text_faint: Rgba,
    /// Primary button fill on hover; the idle fill is `text`.
    pub primary_hover: Rgba,
    /// Text and icons drawn on the primary button.
    pub on_primary: Rgba,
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
    pub warning_wash: Rgba,
    /// Equal to `text` in the default family, which has no success colour: status is shown by icon and word.
    pub success: Rgba,
    /// Canvas background, the paper the diagram is drawn on.
    pub sheet: Rgba,
    /// Dots or lines of the canvas background pattern.
    pub grid: Rgba,
    /// Connectors and the hover outline of diagram elements.
    pub edge: Rgba,
    /// Default stroke and label color of diagram elements.
    pub ink: Rgba,
    /// Secondary diagram text such as cardinality labels and notes.
    pub ink_muted: Rgba,
    /// Default fill of diagram elements.
    pub shape_fill: Rgba,
    /// Fill of table headers in the logical model; the default family draws none, so it equals `shape_fill`.
    pub header_fill: Rgba,
    /// Outline and handles of selected elements.
    pub selection: Rgba,
    /// Translucent fill of the selection rectangle and selected elements.
    pub selection_wash: Rgba,
}

/// Family used for interface text: Inter, bundled on every platform (DESIGN.md, Brand).
pub const UI_FONT: &str = cardinal_scene::svg::UI_FONT;
/// Family for titles from 28 px up: Geist, bundled on every platform (DESIGN.md, Brand).
pub const DISPLAY_FONT: &str = "Geist";
/// Monospace family for data, values, code and identifiers: Ancolia Mono, bundled on every platform.
pub const MONO_FONT: &str = cardinal_scene::svg::MONO_FONT;

/// Height of the title bar, in pixels (the book's `.tbar`). The kit's `TITLE_BAR_HEIGHT` is patched to match.
// Only Windows draws its own caption buttons in this bar.
#[cfg(any(windows, test))]
pub const TITLE_H: f32 = 44.0;
/// Width of the tool rail, in pixels (the book's `.rl`).
pub const RAIL_W: f32 = 48.0;
/// Height of the status bar, in pixels (the book's `.stb`).
pub const STATUS_H: f32 = 28.0;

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
    /// The colors a diagram is drawn with in this theme.
    pub fn palette(&self) -> cardinal_scene::Palette {
        use crate::render::ToScene as _;
        cardinal_scene::Palette {
            dark: self.dark,
            sheet: self.sheet.to_scene(),
            ink: self.ink.to_scene(),
            ink_muted: self.ink_muted.to_scene(),
            shape_fill: self.shape_fill.to_scene(),
            header_fill: self.header_fill.to_scene(),
            hairline_strong: self.hairline_strong.to_scene(),
            recessed: self.recessed.to_scene(),
            accent: self.accent.to_scene(),
            accent_text: self.accent_text.to_scene(),
            warning: self.warning.to_scene(),
            success: self.success.to_scene(),
            edge: self.edge.to_scene(),
        }
    }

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
            let warning = self.warning;
            self.warning_wash = Rgba {
                r: base.r + (warning.r - base.r) * 0.14,
                g: base.g + (warning.g - base.g) * 0.14,
                b: base.b + (warning.b - base.b) * 0.14,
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
            self.edge = lift(self.edge, sheet, 3.0);
            self.ink = lift(self.ink, sheet, palette::AAA);
            self.ink_muted = lift(self.ink_muted, sheet, palette::AAA);
        }
        self
    }

    /// Default light palette (DESIGN.md: pure greys, no tint). Image and PDF exports always use it, whatever the UI theme.
    pub fn light() -> Self {
        Self {
            dark: false,
            chrome: c(0xFFFFFF),
            panel: c(0xFAFAFA),
            raised: c(0xFFFFFF),
            recessed: c(0xF2F2F2),
            hover: a(0x000000, 0.04),
            pressed: a(0x000000, 0.08),
            selected: a(0x000000, 0.06),
            hairline: c(0xEDEDED),
            hairline_strong: c(0xE3E3E3),
            border_hover: c(0xC9C9C9),
            text: c(0x0A0A0A),
            text_muted: c(0x666666),
            text_faint: c(0x767676),
            primary_hover: c(0x27272A),
            on_primary: c(0xFFFFFF),
            accent: c(0xC41E3A),
            accent_hover: c(0xA81832),
            accent_text: c(0xC41E3A),
            on_accent: c(0xFFFFFF),
            accent_wash: c(0xFBE9EC),
            danger: c(0xC2410C),
            danger_wash: c(0xFDEDE5),
            warning: c(0x7A6200),
            warning_wash: c(0xFBF5DC),
            success: c(0x0A0A0A),
            sheet: c(0xFAFAFA),
            grid: c(0xD4D4D4),
            edge: c(0x858585),
            ink: c(0x0A0A0A),
            ink_muted: c(0x666666),
            shape_fill: c(0xFFFFFF),
            header_fill: c(0xFFFFFF),
            selection: c(0xC41E3A),
            selection_wash: a(0xC41E3A, 0.08),
        }
    }

    /// Solarized light palette (Solarized by Ethan Schoonover, https://ethanschoonover.com/solarized/); text shades are one step darker than canonical so small labels stay readable.
    pub fn solarized_light() -> Self {
        Self {
            dark: false,
            chrome: c(0xEEE8D5),
            panel: c(0xF5EFDC),
            raised: c(0xFDF6E3),
            recessed: c(0xEEE8D5),
            hover: a(0x586E75, 0.08),
            pressed: a(0x586E75, 0.14),
            selected: a(0x586E75, 0.11),
            hairline: c(0xE2DBC4),
            hairline_strong: c(0xD0C8AE),
            border_hover: c(0xBDB598),
            text: c(0x073642),
            text_muted: c(0x4E656D),
            text_faint: c(0x536970),
            primary_hover: mix(c(0x073642), c(0xF5EFDC), 0.86),
            on_primary: c(0xF5EFDC),
            accent: c(0x268BD2),
            accent_hover: c(0x1F7ABD),
            accent_text: c(0x1D6FA8),
            on_accent: c(0xFDF6E3),
            accent_wash: c(0xDCE8E6),
            danger: c(0xC4271F),
            danger_wash: c(0xF8E2D2),
            warning: c(0x8F6B00),
            warning_wash: c(0xF3EBC9),
            success: c(0x5F7000),
            sheet: c(0xFDF6E3),
            grid: c(0xE4DCC4),
            edge: c(0xB7AE92),
            ink: c(0x073642),
            ink_muted: c(0x586E75),
            shape_fill: c(0xFDF6E3),
            header_fill: c(0xF1EAD4),
            selection: c(0x268BD2),
            selection_wash: a(0x268BD2, 0.10),
        }
    }

    /// Solarized dark palette; see [`Tokens::solarized_light`] for the contrast adjustment.
    pub fn solarized_dark() -> Self {
        Self {
            dark: true,
            chrome: c(0x00222B),
            panel: c(0x002B36),
            raised: c(0x073642),
            recessed: c(0x00222B),
            hover: a(0x93A1A1, 0.08),
            pressed: a(0x93A1A1, 0.14),
            selected: a(0x93A1A1, 0.11),
            hairline: c(0x0B3B47),
            hairline_strong: c(0x184B57),
            border_hover: c(0x2B5F6B),
            text: c(0xA6B3B3),
            text_muted: c(0x96A6A7),
            text_faint: c(0x8FA5A9),
            primary_hover: mix(c(0xA6B3B3), c(0x002B36), 0.86),
            on_primary: c(0x002B36),
            accent: c(0x268BD2),
            accent_hover: c(0x3B9BE0),
            accent_text: c(0x4FA7E4),
            on_accent: c(0x002B36),
            accent_wash: c(0x0A3D56),
            danger: c(0xE5534F),
            danger_wash: c(0x2E2A30),
            warning: c(0xC69A1A),
            warning_wash: c(0x2A2E1E),
            success: c(0x9BAE1A),
            sheet: c(0x002B36),
            grid: c(0x0D3C47),
            edge: c(0x4F6B72),
            ink: c(0xA6B3B3),
            ink_muted: c(0x6E8287),
            shape_fill: c(0x03303C),
            header_fill: c(0x073642),
            selection: c(0x268BD2),
            selection_wash: a(0x268BD2, 0.16),
        }
    }

    /// Default dark palette (DESIGN.md: pure greys, no tint), used when the resolved theme is dark and no other palette is chosen.
    pub fn dark() -> Self {
        Self {
            dark: true,
            chrome: c(0x0A0A0A),
            panel: c(0x111111),
            raised: c(0x161616),
            recessed: c(0x1C1C1C),
            hover: a(0xFFFFFF, 0.05),
            pressed: a(0xFFFFFF, 0.10),
            selected: a(0xFFFFFF, 0.08),
            hairline: c(0x1F1F1F),
            hairline_strong: c(0x2A2A2A),
            border_hover: c(0x454545),
            text: c(0xEDEDED),
            text_muted: c(0xA1A1A1),
            text_faint: c(0x8A8A8A),
            primary_hover: c(0xD4D4D4),
            on_primary: c(0x0A0A0A),
            accent: c(0xFF5C72),
            accent_hover: c(0xFF7A8C),
            accent_text: c(0xFF8A99),
            on_accent: c(0x2A0A0D),
            accent_wash: c(0x2A1218),
            danger: c(0xFF7A45),
            danger_wash: c(0x2A160C),
            warning: c(0xE2BE45),
            warning_wash: c(0x241F0C),
            success: c(0xEDEDED),
            sheet: c(0x0D0D0D),
            grid: c(0x2A2A2A),
            edge: c(0x7A7A7A),
            ink: c(0xEDEDED),
            ink_muted: c(0xA1A1A1),
            shape_fill: c(0x161616),
            header_fill: c(0x161616),
            selection: c(0xFF5C72),
            selection_wash: a(0xFF5C72, 0.14),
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

/// The off track of a switch: the diagram edge color moved until it reaches 3:1 against every surface a control
/// sits on (WCAG 1.4.11), which `hairline_strong` does not.
fn control_edge(tokens: &Tokens) -> Rgba {
    let edge = [tokens.panel, tokens.raised, tokens.recessed]
        .into_iter()
        .fold(to_color(tokens.edge), |edge, surface| {
            palette::with_contrast(edge, to_color(surface), 3.0)
        });
    from_color(edge, 1.0)
}

/// The kit's `accent` slot: a ghost button's hover, a menu row's highlight and the palette's current row. The kit
/// halves it for a ghost button on dark, so on dark it is twice `hover`; every hover, kit or hand-built, is then the
/// book's `th`.
fn kit_hover(tokens: &Tokens) -> Rgba {
    if tokens.dark {
        with_alpha(tokens.hover, (tokens.hover.a * 2.0).min(1.0))
    } else {
        tokens.hover
    }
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
    let body = TextRole::Body.style();
    let code = TextRole::Code.style();
    config.font_family = Some(body.family.into());
    // The kit sizes its widgets in rems of this size, so it stays the body size.
    config.font_size = Some(body.size);
    config.mono_font_family = Some(code.family.into());
    config.mono_font_size = Some(code.size);
    // The kit derives its chip and check radius as half of this one.
    config.radius = Some(Component::Control.radius() as usize);
    config.radius_lg = Some(Component::Dialog.radius() as usize);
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
    colors.muted = slot(tokens.recessed);
    colors.muted_foreground = slot(tokens.text_muted);
    colors.accent = slot(kit_hover(tokens));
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
    colors.button_primary_hover = slot(tokens.primary_hover);
    colors.button_primary_active = slot(mix(tokens.text, tokens.panel, 0.76));
    colors.button_primary_foreground = slot(tokens.on_primary);
    colors.secondary = slot(tokens.recessed);
    colors.secondary_hover = slot(tokens.hover);
    colors.secondary_active = slot(tokens.pressed);
    // A ghost button's pressed fill.
    colors.button_active = slot(tokens.pressed);
    colors.secondary_foreground = slot(tokens.text);
    colors.info = slot(tokens.accent);
    colors.info_foreground = slot(tokens.on_accent);
    colors.danger = slot(tokens.danger);
    // The book's `.cb.dg`: filled with the error color, white text on light and near-black on dark, darker when
    // hovered and pressed.
    colors.button_danger = slot(tokens.danger);
    colors.button_danger_hover = slot(mix(tokens.danger, rgb(0x000000), 0.92));
    colors.button_danger_active = slot(mix(tokens.danger, rgb(0x000000), 0.84));
    colors.button_danger_foreground = slot(rgb(if tokens.dark { 0x0A0A0A } else { 0xFFFFFF }));
    colors.warning = slot(tokens.warning);
    colors.success = slot(tokens.success);
    colors.link = slot(tokens.accent_text);
    colors.progress_bar = slot(tokens.accent);
    colors.slider_bar = slot(tokens.accent);
    colors.drag_border = slot(tokens.accent);
    colors.drop_target = slot(with_alpha(tokens.accent, 0.2));

    colors.switch = slot(control_edge(tokens));
    // A checked switch is ink (`Switch::color`), so on dark the one thumb colour must be the dark `on_primary`.
    colors.switch_thumb = slot(if tokens.dark {
        tokens.on_primary
    } else {
        tokens.raised
    });

    colors.title_bar = slot(tokens.chrome);
    colors.title_bar_border = slot(tokens.hairline);
    colors.status_bar = slot(tokens.chrome);
    colors.status_bar_border = slot(tokens.hairline);
    colors.tab_bar = slot(tokens.chrome);
    colors.tab_bar_segmented = slot(tokens.recessed);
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
    colors.sidebar_accent = slot(tokens.selected);
    colors.sidebar_accent_foreground = slot(tokens.text);
    colors.sidebar_primary = slot(tokens.accent);
    colors.sidebar_primary_foreground = slot(tokens.on_accent);

    colors.list = slot(tokens.panel);
    colors.list_hover = slot(tokens.hover);
    // A chosen row is neutral; the accent marks only what is selected on the canvas.
    colors.list_active = slot(tokens.selected);
    colors.list_active_border = slot(tokens.hairline_strong);
    colors.list_highlight_foreground = slot(tokens.accent_text);
    colors.table_active = slot(tokens.selected);
    colors.table_active_border = slot(tokens.accent);

    colors.scrollbar = slot(with_alpha(tokens.panel, 0.0));
    colors.scrollbar_thumb = slot(tokens.hairline_strong);
    colors.scrollbar_thumb_hover = slot(tokens.border_hover);
    config
}

/// The kit's motion policy from [`Motion`], with every duration zero when `reduced`: the kit's own motion slides and
/// scales, so under reduced motion it shows its end state at once.
pub fn kit_motion(reduced: bool) -> MotionTokens {
    let motion = Motion::new(false);
    let mut kit = MotionTokens::default();
    let duration = |full: std::time::Duration| {
        if reduced {
            std::time::Duration::ZERO
        } else {
            full
        }
    };
    kit.duration_fast = duration(motion.fast);
    kit.duration_normal = duration(motion.normal);
    kit.duration_slow = duration(motion.slow);
    kit.duration_menu = duration(motion.menu);
    kit.duration_indicator = duration(motion.slide);
    let easing = |[x1, y1, x2, y2]: tokens::Bezier, fallback: &Easing| {
        Easing::cubic_bezier(x1, y1, x2, y2).unwrap_or_else(|_| fallback.clone())
    };
    kit.easing_enter = easing(motion.easing_enter, &kit.easing_enter);
    kit.easing_exit = easing(motion.easing_exit, &kit.easing_exit);
    kit.easing_move = easing(motion.easing_move, &kit.easing_move);
    kit
}

/// The kit's reduced-motion preference for `access`. "System" stays with the kit's own reading of the platform, unless
/// Cardinal's reading already asks for less motion (the kit does not read it on the web).
fn motion_preference(access: &Accessibility) -> ReduceMotionPreference {
    match access.motion {
        MotionPreference::Full => ReduceMotionPreference::Allow,
        MotionPreference::Reduce => ReduceMotionPreference::Reduce,
        MotionPreference::System if access.reduces_motion() => ReduceMotionPreference::Reduce,
        MotionPreference::System => ReduceMotionPreference::System,
    }
}

/// The color of the focus ring: the accent, or the text color when the user asks for a ring that is always visible,
/// since the accent can land close to the accent's own fills.
fn focus_ring_color(tokens: &Tokens, access: &Accessibility) -> Rgba {
    if access.focus_ring {
        tokens.text
    } else {
        tokens.accent
    }
}

/// The colors a widget built without a context reads: the keyboard focus ring.
#[derive(Clone, Copy)]
pub struct Live {
    pub ring: Rgba,
}

thread_local! {
    static LIVE: std::cell::Cell<Option<Live>> = const { std::cell::Cell::new(None) };
}

/// The [`Live`] colors of the theme [`apply`] installed last, or of the light theme before any.
pub fn live() -> Live {
    LIVE.with(|live| live.get()).unwrap_or_else(|| {
        let tokens = Tokens::light();
        Live {
            ring: tokens.accent,
        }
    })
}

/// Installs `chosen` as the active `gpui_component` theme through [`kit_config`], with the motion, reduced-motion
/// preference and tooltip timing of `access` and the tokens, and refreshes every window.
///
/// Scrollbars are thin overlays that show while scrolling or while the pointer is on them, and then fade, as on every
/// current desktop system.
pub fn apply(chosen: &Tokens, access: &Accessibility, cx: &mut App) {
    set_reduce_motion_preference(motion_preference(access), cx);
    let motion = kit_motion(cx.reduce_motion());
    let config = Rc::new(kit_config(chosen));
    LIVE.with(|live| {
        live.set(Some(Live {
            ring: focus_ring_color(chosen, access),
        }))
    });
    cx.set_global(gpui_component::tab::SegmentedStyle {
        radius: px(Component::Control.radius()),
        item_radius: px(Component::SegmentedItem.radius()),
        item_height: px(crate::ui::Control::SegmentedItem.height()),
        padding: px(tokens::optical::SEGMENTED_INSET),
        item_padding: px(tokens::inset::CONTROL),
        text_size: px(tokens::SEGMENTED_TEXT),
        font_family: UI_FONT,
        font_weight: gpui::FontWeight::MEDIUM,
        raised: None,
    });
    cx.set_global(gpui_component::color_picker::ColorPickerField {
        height: crate::ui::height(crate::ui::Control::Input),
        padding: px(tokens::inset::CONTROL),
        text_size: px(TextRole::Control.style().size),
        line_height: px(TextRole::Control.style().line_height),
        font_family: MONO_FONT,
    });
    // The book's tooltip (`.tip`): the primary ink with the text drawn on it, as tall as a control.
    cx.set_global(gpui_component::tooltip::TooltipLook {
        background: chosen.text.into(),
        foreground: chosen.on_primary.into(),
        height: crate::ui::height(crate::ui::Control::Tooltip),
        radius: px(Component::Tooltip.radius()),
        inset: px(tokens::inset::CONTROL),
        gap: px(tokens::space::RELATED),
        offset: px(tokens::space::RELATED),
        text_size: px(tokens::TOOLTIP_TEXT),
        font_weight: gpui::FontWeight::MEDIUM,
    });
    // The palette is a menu under a search field: the field's text sits on the rows' text edge (the list's inset
    // plus a row's), as far from the field's top and bottom as from that edge, and its rows are menu rows.
    cx.set_global(gpui_component::command::CommandLook {
        field_height: px(TextRole::Body.style().line_height + 2.0 * tokens::inset::PANEL),
        field_inset: px(tokens::inset::PANEL),
        field_text_size: px(TextRole::Body.style().size),
        field_icon_size: px(tokens::Region::Field.icon().px()),
        list_inset: px(tokens::inset::POPOVER),
        row_height: crate::ui::height(crate::ui::Control::MenuItem),
        row_inset: px(tokens::inset::CONTROL),
        row_text_size: px(TextRole::Control.style().size),
        row_weight: gpui::FontWeight::NORMAL,
        row_radius: px(Component::MenuItem.radius()),
    });
    cx.set_global(gpui_component::menu::MenuItemHeight(crate::ui::height(
        crate::ui::Control::MenuItem,
    )));
    Theme::update(cx, |theme| {
        theme.apply_config(&config);
        theme.scrollbar_mode = ScrollbarMode::Scrolling;
        theme.motion = motion;
        theme.ring = focus_ring_color(chosen, access).into();
        // A focused field turns its own edge to the ring color; the wide translucent band around it is only for users
        // who ask for a ring that is always strong.
        theme.focus_ring = access.focus_ring;
    });
    TooltipDefaults::new()
        .with_show_delay(tokens::TOOLTIP_DELAY)
        .with_grace_period(tokens::TOOLTIP_GRACE)
        .install(cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::palette::ColorVision;
    use gpui::Hsla;

    fn ratio(a: Rgba, b: Rgba) -> f32 {
        palette::contrast_ratio(to_color(a), to_color(b))
    }

    #[test]
    fn the_scene_light_palette_is_the_light_theme() {
        assert_eq!(Tokens::light().palette(), cardinal_scene::Palette::light());
    }

    #[test]
    fn the_scene_dark_palette_is_the_dark_theme() {
        assert_eq!(Tokens::dark().palette(), cardinal_scene::Palette::dark());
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
                for surface in [tokens.chrome, tokens.raised] {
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
    fn default_family_carries_the_design_system_values() {
        let light = crate::themes::Appearance {
            mode: crate::themes::Mode::Light,
            ..Default::default()
        }
        .resolve(false);
        let dark = crate::themes::Appearance::default().resolve(true);
        for (tokens, expected) in [
            (
                light,
                [
                    0x0A0A0A, 0x666666, 0x767676, 0xFFFFFF, 0xFAFAFA, 0xF2F2F2, 0xFFFFFF, 0xE3E3E3,
                    0xC9C9C9, 0xEDEDED, 0x27272A, 0xFFFFFF, 0xC41E3A, 0xC2410C, 0xFDEDE5, 0x7A6200,
                    0xFBF5DC, 0xFAFAFA, 0xD4D4D4, 0x858585,
                ],
            ),
            (
                dark,
                [
                    0xEDEDED, 0xA1A1A1, 0x8A8A8A, 0x0A0A0A, 0x111111, 0x1C1C1C, 0x161616, 0x2A2A2A,
                    0x454545, 0x1F1F1F, 0xD4D4D4, 0x0A0A0A, 0xFF5C72, 0xFF7A45, 0x2A160C, 0xE2BE45,
                    0x241F0C, 0x0D0D0D, 0x2A2A2A, 0x7A7A7A,
                ],
            ),
        ] {
            let actual = [
                tokens.text,
                tokens.text_muted,
                tokens.text_faint,
                tokens.chrome,
                tokens.panel,
                tokens.recessed,
                tokens.raised,
                tokens.hairline_strong,
                tokens.border_hover,
                tokens.hairline,
                tokens.primary_hover,
                tokens.on_primary,
                tokens.accent,
                tokens.danger,
                tokens.danger_wash,
                tokens.warning,
                tokens.warning_wash,
                tokens.sheet,
                tokens.grid,
                tokens.edge,
            ];
            assert_eq!(actual, expected.map(rgb));
            assert_eq!(tokens.success, tokens.text);
            assert_eq!(tokens.header_fill, tokens.raised);
            assert_eq!(tokens.shape_fill, tokens.raised);
        }
        assert_eq!(
            [light.hover, light.pressed, light.selected],
            [a(0x000000, 0.04), a(0x000000, 0.08), a(0x000000, 0.06)]
        );
        assert_eq!(
            [dark.hover, dark.pressed, dark.selected],
            [a(0xFFFFFF, 0.05), a(0xFFFFFF, 0.10), a(0xFFFFFF, 0.08)]
        );
        assert_eq!(MONO_FONT, "Ancolia Mono");
        assert_eq!(DISPLAY_FONT, "Geist");
    }

    #[test]
    fn the_kit_takes_its_fonts_and_radii_from_the_tokens() {
        let theme = kit_theme(&Tokens::light());
        let (body, code) = (TextRole::Body.style(), TextRole::Code.style());
        assert_eq!(theme.font_size, gpui::px(body.size));
        assert_eq!(theme.mono_font_size, gpui::px(code.size));
        assert_eq!(theme.font_family.as_ref(), body.family);
        assert_eq!(theme.mono_font_family.as_ref(), code.family);
        assert_eq!(theme.radius, gpui::px(Component::Control.radius()));
        assert_eq!(theme.radius_lg, gpui::px(Component::Dialog.radius()));
    }

    #[test]
    fn the_kit_motion_is_zero_under_reduced_motion() {
        let reduced = kit_motion(true);
        assert_eq!(
            [
                reduced.duration_fast,
                reduced.duration_normal,
                reduced.duration_slow,
                reduced.duration_menu,
                reduced.duration_indicator
            ],
            [std::time::Duration::ZERO; 5]
        );
        let full = kit_motion(false);
        let motion = Motion::new(false);
        assert_eq!(full.duration_normal, motion.normal);
        assert_eq!(full.duration_menu, motion.menu);
        assert_eq!(full.duration_indicator, motion.slide);
    }

    #[gpui::test]
    fn the_motion_setting_drives_the_kits_reduced_motion(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        for (motion, reduced) in [
            (MotionPreference::Reduce, true),
            (MotionPreference::Full, false),
        ] {
            let access = Accessibility {
                motion,
                ..Default::default()
            };
            cx.update(|cx| apply(&Tokens::light(), &access, cx));
            cx.update(|cx| {
                assert_eq!(cx.reduce_motion(), reduced, "{motion:?}");
                assert_eq!(
                    Theme::global(cx).motion.duration_normal.is_zero(),
                    reduced,
                    "{motion:?}"
                );
                assert_eq!(
                    TooltipDefaults::global(cx).show_delay(),
                    tokens::TOOLTIP_DELAY
                );
            });
        }
    }

    #[test]
    fn tooltip_text_meets_aa_on_its_inverted_fill_in_both_themes() {
        for tokens in [Tokens::light(), Tokens::dark()] {
            let contrast = ratio(tokens.on_primary, tokens.text);
            assert!(
                contrast >= palette::AA,
                "dark={} {contrast:.2}",
                tokens.dark
            );
        }
    }

    #[test]
    fn kit_lists_hover_in_the_wash_choose_in_the_neutral_fill_and_the_primary_button_its_hover() {
        for tokens in [Tokens::light(), Tokens::dark()] {
            let theme = kit_theme(&tokens);
            assert_eq!(hex(solid(theme.list_hover)), hex(tokens.hover));
            assert_eq!(
                to_color(solid(theme.list_active)),
                to_color(tokens.selected)
            );
            assert_eq!(
                to_color(solid(theme.list_active_border)),
                to_color(tokens.hairline_strong)
            );
            assert_eq!(
                to_color(solid(theme.button_primary_hover)),
                to_color(tokens.primary_hover)
            );
            assert_eq!(to_color(solid(theme.popover)), to_color(tokens.raised));
        }
    }

    #[test]
    fn a_ghost_button_and_a_list_row_hover_alike_in_both_themes() {
        for tokens in [Tokens::light(), Tokens::dark()] {
            let theme = kit_theme(&tokens);
            let ghost = if tokens.dark {
                theme.accent.opacity(0.5)
            } else {
                theme.accent
            };
            let close = |a: Hsla, b: Rgba| {
                let a: Rgba = a.into();
                (a.a - b.a).abs() < 0.005 && (a.r - b.r).abs() < 0.005
            };
            assert!(close(ghost, tokens.hover), "dark={}", tokens.dark);
            assert!(
                close(theme.list_hover, tokens.hover),
                "dark={}",
                tokens.dark
            );
            assert!(
                close(theme.button_active, tokens.pressed),
                "dark={}",
                tokens.dark
            );
        }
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
    fn switch_tracks_reach_3_to_1_on_every_surface() {
        for (name, tokens) in every_variant() {
            let edge = control_edge(&tokens);
            for surface in [tokens.panel, tokens.raised, tokens.recessed] {
                assert!(ratio(edge, surface) >= 3.0, "{name}");
            }
        }
    }

    #[test]
    fn strong_focus_ring_stands_out_on_every_surface_in_every_theme() {
        for (name, tokens) in every_variant() {
            let access = Accessibility {
                focus_ring: true,
                ..Accessibility::default()
            };
            let ring = focus_ring_color(&tokens, &access);
            for surface in [tokens.panel, tokens.raised, tokens.chrome] {
                assert!(ratio(ring, surface) >= 3.0, "{name}");
            }
            assert_eq!(
                to_color(focus_ring_color(&tokens, &Accessibility::default())),
                to_color(tokens.accent),
                "{name}"
            );
        }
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
                to_color(tokens.on_primary),
                "{name}"
            );
        }
    }

    #[test]
    fn kit_switch_thumb_stays_visible_on_the_ink_track_in_every_theme() {
        for (name, tokens) in every_variant() {
            let theme = kit_theme(&tokens);
            assert_ne!(
                to_color(solid(*theme.tokens.switch_thumb)),
                to_color(tokens.text),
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
