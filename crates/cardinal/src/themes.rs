//! Theme families, accent colors and the user's appearance choice.
//!
//! A [`Family`] bundles a light and a dark neutral palette (from [`Tokens`]) with
//! a list of accents. [`Appearance`] is what the user picks: family, light/dark/system
//! mode and accent id. [`Appearance::resolve`] combines them into the [`Tokens`] the UI
//! renders with. Ids are stable strings persisted in `Settings`; older Portuguese ids
//! and the pre-family `theme`/`dark` settings are still understood.

use crate::theme::Tokens;
use cardinal_i18n::tr;
use cardinal_scene::accents::{canonical_accent, CARDINAL, SOLARIZED};
pub use cardinal_scene::accents::{Accent, AccentDef};
use gpui::{rgb, Rgba};

/// A theme family: neutral palettes plus the accents that suit them.
pub struct Family {
    pub id: &'static str,
    pub name: &'static str,
    light: fn() -> Tokens,
    dark: fn() -> Tokens,
    wash: [f32; 2],
    pub accents: &'static [AccentDef],
}

impl Family {
    /// The family's base palette for the requested mode, before an accent is applied.
    pub fn neutrals(&self, dark: bool) -> Tokens {
        if dark {
            (self.dark)()
        } else {
            (self.light)()
        }
    }

    /// Looks up an accent by id, falling back to the family's first accent for unknown ids.
    pub fn accent(&self, id: &str) -> &'static AccentDef {
        self.accents
            .iter()
            .find(|a| a.id == id)
            .unwrap_or(&self.accents[0])
    }

    /// True when the family offers an accent with this id.
    pub fn has_accent(&self, id: &str) -> bool {
        self.accents.iter().any(|a| a.id == id)
    }
}

/// Every built-in family. The first one is the default.
pub static FAMILIES: [Family; 2] = [
    Family {
        id: "cardinal",
        name: "Cardinal",
        light: Tokens::light,
        dark: Tokens::dark,
        wash: [0.08, 0.14],
        accents: &CARDINAL,
    },
    Family {
        id: "solarized",
        name: "Solarized",
        light: Tokens::solarized_light,
        dark: Tokens::solarized_dark,
        wash: [0.10, 0.16],
        accents: &SOLARIZED,
    },
];

/// Returns the family with this id, or the default family for unknown ids.
pub fn family(id: &str) -> &'static Family {
    FAMILIES.iter().find(|f| f.id == id).unwrap_or(&FAMILIES[0])
}

impl Family {
    /// Localized name of the family in its light or dark variant, as the theme list shows it.
    pub fn theme_name(&self, dark: bool) -> String {
        if dark {
            tr!("settings.theme_dark", name = self.name)
        } else {
            self.name.to_string()
        }
    }
}

/// Whether to render light, dark, or follow the operating system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
    System,
}

impl Mode {
    /// Every mode in menu order.
    pub const ALL: [Mode; 3] = [Mode::Light, Mode::Dark, Mode::System];

    /// Stable id saved in settings.
    pub fn id(self) -> &'static str {
        match self {
            Mode::Light => "light",
            Mode::Dark => "dark",
            Mode::System => "system",
        }
    }

    /// Localized display name.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Light => tr!("themes.mode.light"),
            Mode::Dark => tr!("themes.mode.dark"),
            Mode::System => tr!("themes.mode.system"),
        }
    }

    /// Parses a saved id, also accepting the old Portuguese ids (`claro`, `escuro`, `sistema`). Returns `None` for anything else.
    pub fn from_id(id: &str) -> Option<Mode> {
        let id = match id {
            "claro" => "light",
            "escuro" => "dark",
            "sistema" => "system",
            other => other,
        };
        Mode::ALL.into_iter().find(|m| m.id() == id)
    }
}

/// The user's theme choice. Holds ids rather than palettes, so it is cheap to copy, compare and persist.
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub family: &'static str,
    pub mode: Mode,
    pub accent: &'static str,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            family: FAMILIES[0].id,
            mode: Mode::System,
            accent: FAMILIES[0].accents[0].id,
        }
    }
}

impl Appearance {
    /// Builds the appearance from saved settings, migrating the older layout.
    ///
    /// Before theme families existed settings stored `theme` (a Solarized id) and a `dark`
    /// flag; these are used when the newer `family` and `mode` are absent. Unknown ids
    /// fall back to the defaults.
    pub fn from_settings(settings: &crate::settings::Settings) -> Self {
        let old = settings.theme.as_deref().unwrap_or("");
        let fam = family(settings.family.as_deref().unwrap_or_else(|| {
            if old.starts_with("solarized") {
                "solarized"
            } else {
                "cardinal"
            }
        }));
        let old_mode = match settings.dark {
            Some(true) => Mode::Dark,
            Some(false) => Mode::Light,
            None => Mode::System,
        };
        let mode = settings
            .mode
            .as_deref()
            .and_then(Mode::from_id)
            .unwrap_or(old_mode);
        let accent = fam
            .accent(canonical_accent(settings.accent.as_deref().unwrap_or("")))
            .id;
        Self {
            family: fam.id,
            mode,
            accent,
        }
    }

    /// Writes the appearance into `settings` and clears the obsolete `theme` and `dark` fields. The caller still has to call `Settings::save`.
    pub fn save(&self, settings: &mut crate::settings::Settings) {
        settings.family = Some(self.family.to_string());
        settings.mode = Some(self.mode.id().to_string());
        settings.accent = Some(self.accent.to_string());
        settings.theme = None;
        settings.dark = None;
    }

    /// The resolved [`Family`].
    pub fn family(&self) -> &'static Family {
        family(self.family)
    }

    /// The resolved accent definition.
    pub fn accent_def(&self) -> &'static AccentDef {
        self.family().accent(self.accent)
    }

    /// Whether the effective mode is dark, given what the OS currently reports for `Mode::System`.
    pub fn is_dark(&self, os_dark: bool) -> bool {
        match self.mode {
            Mode::Light => false,
            Mode::Dark => true,
            Mode::System => os_dark,
        }
    }

    /// Returns a copy that uses family `id`, keeping the accent if the new family has one of the same id and otherwise taking its first.
    pub fn with_family(&self, id: &str) -> Self {
        let fam = family(id);
        let accent = if fam.has_accent(self.accent) {
            self.accent
        } else {
            fam.accents[0].id
        };
        Self {
            family: fam.id,
            mode: self.mode,
            accent,
        }
    }

    /// [`Appearance::resolve`], then adjusted for the colour vision and contrast of `access`.
    pub fn resolve_with(&self, os_dark: bool, access: &crate::settings::Accessibility) -> Tokens {
        self.resolve(os_dark).with_accessibility(access)
    }

    /// Produces the final palette: the family's neutrals for the effective mode, recolored with the accent.
    ///
    /// The accent hover color is derived by mixing toward white (dark) or black (light) rather
    /// than stored, so every accent gets a consistent hover shift.
    pub fn resolve(&self, os_dark: bool) -> Tokens {
        let fam = self.family();
        let dark = self.is_dark(os_dark);
        let def = self.accent_def();
        compose(
            fam.neutrals(dark),
            if dark { def.dark } else { def.light },
            fam.wash[usize::from(dark)],
        )
    }
}

fn mix(color: u32, base: u32, amount: f32) -> Rgba {
    let (from, to) = (rgb(color), rgb(base));
    Rgba {
        r: from.r * amount + to.r * (1.0 - amount),
        g: from.g * amount + to.g * (1.0 - amount),
        b: from.b * amount + to.b * (1.0 - amount),
        a: 1.0,
    }
}

fn compose(mut tokens: Tokens, accent: Accent, wash: f32) -> Tokens {
    tokens.accent = rgb(accent.accent);
    tokens.accent_hover = if tokens.dark {
        mix(accent.accent, 0xFFFFFF, 0.84)
    } else {
        mix(accent.accent, 0x000000, 0.86)
    };
    tokens.accent_text = rgb(accent.text);
    tokens.on_accent = rgb(accent.on);
    tokens.accent_wash = rgb(accent.wash);
    tokens.selection = rgb(accent.selection);
    tokens.selection_wash = Rgba {
        a: wash,
        ..rgb(accent.selection)
    };
    if let Some((danger, danger_wash)) = accent.danger {
        tokens.danger = rgb(danger);
        tokens.danger_wash = rgb(danger_wash);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn old_settings_carry_over() {
        let settings = Settings {
            theme: Some("solarized-escuro".into()),
            dark: Some(true),
            ..Default::default()
        };
        let appearance = Appearance::from_settings(&settings);
        assert_eq!(
            (appearance.family, appearance.mode, appearance.accent),
            ("solarized", Mode::Dark, "blue")
        );
        let fresh = Appearance::from_settings(&Settings::default());
        assert_eq!(fresh, Appearance::default());
    }

    #[test]
    fn the_orange_and_violet_accents_bring_their_own_error_red() {
        let dress = |accent: &'static str, mode: Mode| {
            Appearance {
                accent,
                mode,
                ..Default::default()
            }
            .resolve(false)
        };
        assert_eq!(dress("orange", Mode::Light).danger, rgb(0xC0291E));
        assert_eq!(dress("orange", Mode::Dark).danger, rgb(0xFF6B5E));
        assert_eq!(dress("violet", Mode::Light).danger_wash, rgb(0xFCEBEA));
        assert_eq!(
            dress("cardinal", Mode::Light).danger,
            Tokens::light().danger
        );
    }

    #[test]
    fn family_switch_keeps_the_accent_by_name() {
        let violet = Appearance {
            accent: "violet",
            ..Default::default()
        };
        assert_eq!(violet.with_family("solarized").accent, "violet");
        let appearance = Appearance {
            accent: "teal",
            ..Default::default()
        };
        assert_eq!(appearance.with_family("solarized").accent, "blue");
    }

    #[test]
    fn system_mode_follows_the_os() {
        let appearance = Appearance::default();
        assert!(appearance.resolve(true).dark);
        assert!(!appearance.resolve(false).dark);
        let light = Appearance {
            mode: Mode::Light,
            accent: "teal",
            ..Default::default()
        };
        let tokens = light.resolve(true);
        assert!(!tokens.dark);
        assert_eq!(tokens.accent, light.resolve(false).accent);
        let dark = Appearance {
            mode: Mode::Dark,
            ..light
        };
        assert_ne!(tokens.accent, dark.resolve(false).accent);
    }

    #[test]
    fn old_portuguese_ids_still_load() {
        let settings = Settings {
            family: Some("cardinal".into()),
            mode: Some("escuro".into()),
            accent: Some("petroleo".into()),
            ..Default::default()
        };
        let appearance = Appearance::from_settings(&settings);
        assert_eq!((appearance.mode, appearance.accent), (Mode::Dark, "teal"));
        assert_eq!(Mode::from_id("sistema"), Some(Mode::System));
        assert_eq!(Mode::from_id("claro"), Some(Mode::Light));
    }
}
