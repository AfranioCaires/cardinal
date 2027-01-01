//! The accent colours of the theme families, which the desktop and the web app dress their controls in.

use cardinal_i18n::tr;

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

// One accent per hue family: indigo sat beside violet and red beside cardinal, too close to tell apart.
pub const CARDINAL: [AccentDef; 10] = [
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
        "magenta",
        "Magenta",
        acc(0xC7367E, 0xFDF6E3, 0xF7DBD5, 0xAA3675, 0xD33682),
        acc(0xC7367E, 0xFDF6E3, 0x352E49, 0xE176AA, 0xD33682),
    ),
];

pub const SOLARIZED: [AccentDef; 8] = [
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

/// The accent id for `id`, also accepting the old Portuguese ids.
pub fn canonical_accent(id: &str) -> &str {
    match id {
        "azul" => "blue",
        "violeta" => "violet",
        "indigo" => "violet",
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

/// The hover colour of `accent`: mixed toward white in the dark theme and toward black in the light one, so every
/// accent gets the same shift.
pub fn hover(accent: u32, dark: bool) -> u32 {
    let (base, amount) = if dark {
        (0xFFFFFF, 0.84)
    } else {
        (0x000000, 0.86)
    };
    let channel = |shift: u32| {
        let from = ((accent >> shift) & 0xFF) as f32;
        let to = ((base >> shift) & 0xFF) as f32;
        ((from * amount + to * (1.0 - amount)).round() as u32).min(0xFF) << shift
    };
    channel(16) | channel(8) | channel(0)
}
