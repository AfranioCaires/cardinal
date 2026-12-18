//! Theme families, accent colors and the user's appearance choice.
//!
//! A [`Family`] bundles a light and a dark neutral palette (from [`Tokens`]) with
//! a list of accents. [`Appearance`] is what the user picks: family, light/dark/system
//! mode and accent id. [`Appearance::resolve`] combines them into the [`Tokens`] the UI
//! renders with. Ids are stable strings persisted in `Settings`; older Portuguese ids
//! and the pre-family `theme`/`dark` settings are still understood.

use crate::theme::Tokens;
use cardinal_i18n::tr;
use gpui::{rgb, Rgba};

/// One accent color set for either light or dark, as `0xRRGGBB` values.
#[derive(Clone, Copy, Debug)]
pub struct Accent {
    pub accent: u32,
    /// Text color on top of the accent.
    pub on: u32,
    /// Pale tint used as the active-control background.
    pub wash: u32,
    /// Variant of the accent that stays readable as text.
    pub text: u32,
    /// Color of canvas selection outlines, which may differ from the accent for contrast.
    pub selection: u32,
    /// The error color and its wash for an accent close to the family's own error color, which takes them instead.
    pub danger: Option<(u32, u32)>,
}

/// An accent offered by a family, with separate colors for each mode.
#[derive(Clone, Copy, Debug)]
pub struct AccentDef {
    /// Stable id saved in settings.
    pub id: &'static str,
    /// English fallback name, used when there is no translation for the id.
    pub name: &'static str,
    pub light: Accent,
    pub dark: Accent,
}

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

const fn acc(accent: u32, on: u32, wash: u32, text: u32, selection: u32) -> Accent {
    Accent {
        accent,
        on,
        wash,
        text,
        selection,
        danger: None,
    }
}

impl Accent {
    const fn with_danger(self, danger: u32, wash: u32) -> Accent {
        Accent {
            danger: Some((danger, wash)),
            ..self
        }
    }
}

impl AccentDef {
    /// Localized accent name, or the English `name` for ids without a translation.
    pub fn label(&self) -> &'static str {
        match self.id {
            "blue" => tr!("themes.accent.blue"),
            "indigo" => tr!("themes.accent.indigo"),
            "violet" => tr!("themes.accent.violet"),
            "teal" => tr!("themes.accent.teal"),
            "graphite" => tr!("themes.accent.graphite"),
            "cardinal" => tr!("themes.accent.cardinal"),
            "orange" => tr!("themes.accent.orange"),
            "cyan" => tr!("themes.accent.cyan"),
            "green" => tr!("themes.accent.green"),
            "yellow" => tr!("themes.accent.yellow"),
            "red" => tr!("themes.accent.red"),
            "magenta" => tr!("themes.accent.magenta"),
            _ => self.name,
        }
    }
}

const fn def(id: &'static str, name: &'static str, light: Accent, dark: Accent) -> AccentDef {
    AccentDef {
        id,
        name,
        light,
        dark,
    }
}

const CARDINAL: [AccentDef; 12] = [
    def(
        "cardinal",
        "Cardinal",
        acc(0xC41E3A, 0xFFFFFF, 0xFBE9EC, 0xC41E3A, 0xC41E3A),
        acc(0xFF5C72, 0x2A0A0D, 0x2A1218, 0xFF8A99, 0xFF5C72),
    ),
    def(
        "blue",
        "Blue",
        acc(0x2448D8, 0xFFFFFF, 0xE5EBFD, 0x1F40C8, 0x2448D8),
        acc(0x5B7CFF, 0x0B1030, 0x222C4F, 0x8EA5FF, 0x6F8CFF),
    ),
    def(
        "indigo",
        "Indigo",
        acc(0x4F46E5, 0xFFFFFF, 0xEAE8FD, 0x4338CA, 0x4F46E5),
        acc(0x818CF8, 0x12103A, 0x27264F, 0xA5B4FC, 0x8F98F9),
    ),
    def(
        "violet",
        "Violet",
        acc(0x4D41D2, 0xFFFFFF, 0xEEEDFC, 0x4D41D2, 0x4D41D2).with_danger(0xC0291E, 0xFCEBEA),
        acc(0x8C82FF, 0x12103A, 0x1E1B3A, 0xA79FFF, 0x8C82FF).with_danger(0xFF6B5E, 0x2A1513),
    ),
    def(
        "teal",
        "Teal",
        acc(0x0F766E, 0xFFFFFF, 0xE0F2F0, 0x0D6B64, 0x0F766E),
        acc(0x2DD4BF, 0x042F2B, 0x133A37, 0x5EEAD4, 0x2DD4BF),
    ),
    def(
        "graphite",
        "Graphite",
        acc(0x171717, 0xFFFFFF, 0xEFEFEF, 0x171717, 0x2448D8),
        acc(0xEDEDED, 0x0A0A0A, 0x2A2A2A, 0xEDEDED, 0x6F8CFF),
    ),
    def(
        "orange",
        "Orange",
        acc(0xF25C05, 0x1A0A00, 0xFEEFE6, 0xB84500, 0xF25C05).with_danger(0xC0291E, 0xFCEBEA),
        acc(0xFF7B2E, 0x2E1203, 0x2A1A10, 0xFF9D5C, 0xFF7B2E).with_danger(0xFF6B5E, 0x2A1513),
    ),
    def(
        "cyan",
        "Cyan",
        acc(0x2AA198, 0x002B36, 0xDFEAD8, 0x1B7272, 0x2AA198),
        acc(0x2AA198, 0x002B36, 0x0A484E, 0x66BBB5, 0x2AA198),
    ),
    def(
        "green",
        "Green",
        acc(0x859900, 0x002B36, 0xECE9C3, 0x53711A, 0x859900),
        acc(0x859900, 0x002B36, 0x214628, 0xA2B13D, 0x859900),
    ),
    def(
        "yellow",
        "Yellow",
        acc(0xB58900, 0x002B36, 0xF3E7C3, 0x736919, 0xB58900),
        acc(0xB58900, 0x002B36, 0x2D4228, 0xC5A338, 0xB58900),
    ),
    def(
        "red",
        "Red",
        acc(0xD33230, 0xFDF6E3, 0xF8DBCA, 0xB63332, 0xDC322F),
        acc(0xD33230, 0xFDF6E3, 0x372D34, 0xE87876, 0xDC322F),
    ),
    def(
        "magenta",
        "Magenta",
        acc(0xC7367E, 0xFDF6E3, 0xF7DBD5, 0xAA3675, 0xD33682),
        acc(0xC7367E, 0xFDF6E3, 0x352E49, 0xE176AA, 0xD33682),
    ),
];

const SOLARIZED: [AccentDef; 8] = [
    def(
        "blue",
        "Blue",
        acc(0x3794D6, 0x002B36, 0xDFE7E1, 0x1B6C9E, 0x268BD2),
        acc(0x3794D6, 0x002B36, 0x0A435D, 0x6BB0E0, 0x268BD2),
    ),
    def(
        "cyan",
        "Cyan",
        acc(0x2AA198, 0x002B36, 0xDFEAD8, 0x1B7272, 0x2AA198),
        acc(0x2AA198, 0x002B36, 0x0A484E, 0x66BBB5, 0x2AA198),
    ),
    def(
        "green",
        "Green",
        acc(0x859900, 0x002B36, 0xECE9C3, 0x53711A, 0x859900),
        acc(0x859900, 0x002B36, 0x214628, 0xA2B13D, 0x859900),
    ),
    def(
        "yellow",
        "Yellow",
        acc(0xB58900, 0x002B36, 0xF3E7C3, 0x736919, 0xB58900),
        acc(0xB58900, 0x002B36, 0x2D4228, 0xC5A338, 0xB58900),
    ),
    def(
        "orange",
        "Orange",
        acc(0xC34A18, 0xFDF6E3, 0xF6DEC6, 0xA8471E, 0xCB4B16),
        acc(0xC34A18, 0xFDF6E3, 0x33332E, 0xDC8561, 0xCB4B16),
    ),
    def(
        "red",
        "Red",
        acc(0xD33230, 0xFDF6E3, 0xF8DBCA, 0xB63332, 0xDC322F),
        acc(0xD33230, 0xFDF6E3, 0x372D34, 0xE87876, 0xDC322F),
    ),
    def(
        "magenta",
        "Magenta",
        acc(0xC7367E, 0xFDF6E3, 0xF7DBD5, 0xAA3675, 0xD33682),
        acc(0xC7367E, 0xFDF6E3, 0x352E49, 0xE176AA, 0xD33682),
    ),
    def(
        "violet",
        "Violet",
        acc(0x626BB7, 0xFDF6E3, 0xE9E3DF, 0x5262A2, 0x6C71C4),
        acc(0x626BB7, 0xFDF6E3, 0x1B3C5A, 0x9EA1D8, 0x6C71C4),
    ),
];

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

fn canonical_accent(id: &str) -> &str {
    match id {
        "azul" => "blue",
        "violeta" => "violet",
        "petroleo" => "teal",
        "grafite" => "graphite",
        "cardeal" => "cardinal",
        "laranja" => "orange",
        "ciano" => "cyan",
        "verde" => "green",
        "amarelo" => "yellow",
        "vermelho" => "red",
        other => other,
    }
}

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
    pub fn from_settings(settings: &crate::io::Settings) -> Self {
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
    pub fn save(&self, settings: &mut crate::io::Settings) {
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
    pub fn resolve_with(&self, os_dark: bool, access: &crate::io::Accessibility) -> Tokens {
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
    use crate::io::Settings;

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
