//! The theme families: each one's light and dark neutrals, the accents that suit them, and how an accent recolours
//! them. The desktop turns [`Colors`] into its tokens, and the web app into its stylesheet's variables.

use crate::accents::{self, Accent, AccentDef};
use crate::color::{rgb, Palette, Rgba};

/// Every colour of one theme variant, as the interface and the canvas read them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub dark: bool,
    pub chrome: Rgba,
    pub panel: Rgba,
    pub raised: Rgba,
    pub recessed: Rgba,
    pub hover: Rgba,
    pub pressed: Rgba,
    pub selected: Rgba,
    pub hairline: Rgba,
    pub hairline_strong: Rgba,
    pub border_hover: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    pub text_faint: Rgba,
    pub primary_hover: Rgba,
    pub on_primary: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_text: Rgba,
    pub on_accent: Rgba,
    pub accent_wash: Rgba,
    pub danger: Rgba,
    pub danger_wash: Rgba,
    pub warning: Rgba,
    pub warning_wash: Rgba,
    pub success: Rgba,
    pub sheet: Rgba,
    pub grid: Rgba,
    pub edge: Rgba,
    pub ink: Rgba,
    pub ink_muted: Rgba,
    pub shape_fill: Rgba,
    pub header_fill: Rgba,
    pub selection: Rgba,
    pub selection_wash: Rgba,
}

fn a(hex: u32, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..rgb(hex)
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

impl Colors {
    /// The default family's light palette (DESIGN.md: pure greys, no tint). Image and PDF exports always use it.
    pub fn cardinal_light() -> Self {
        Self {
            dark: false,
            chrome: rgb(0xFFFFFF),
            panel: rgb(0xFAFAFA),
            raised: rgb(0xFFFFFF),
            recessed: rgb(0xF2F2F2),
            hover: a(0x000000, 0.04),
            pressed: a(0x000000, 0.08),
            selected: a(0x000000, 0.06),
            hairline: rgb(0xEDEDED),
            hairline_strong: rgb(0xE3E3E3),
            border_hover: rgb(0xC9C9C9),
            text: rgb(0x0A0A0A),
            text_muted: rgb(0x666666),
            text_faint: rgb(0x767676),
            primary_hover: rgb(0x27272A),
            on_primary: rgb(0xFFFFFF),
            accent: rgb(0xC41E3A),
            accent_hover: rgb(0xA81832),
            accent_text: rgb(0xC41E3A),
            on_accent: rgb(0xFFFFFF),
            accent_wash: rgb(0xFBE9EC),
            danger: rgb(0xC2410C),
            danger_wash: rgb(0xFDEDE5),
            warning: rgb(0x7A6200),
            warning_wash: rgb(0xFBF5DC),
            success: rgb(0x0A0A0A),
            sheet: rgb(0xFAFAFA),
            grid: rgb(0xD4D4D4),
            edge: rgb(0x858585),
            ink: rgb(0x0A0A0A),
            ink_muted: rgb(0x666666),
            shape_fill: rgb(0xFFFFFF),
            header_fill: rgb(0xFFFFFF),
            selection: rgb(0xC41E3A),
            selection_wash: a(0xC41E3A, 0.08),
        }
    }

    /// The default family's dark palette (DESIGN.md: pure greys, no tint).
    pub fn cardinal_dark() -> Self {
        Self {
            dark: true,
            chrome: rgb(0x0A0A0A),
            panel: rgb(0x111111),
            raised: rgb(0x161616),
            recessed: rgb(0x1C1C1C),
            hover: a(0xFFFFFF, 0.05),
            pressed: a(0xFFFFFF, 0.10),
            selected: a(0xFFFFFF, 0.08),
            hairline: rgb(0x1F1F1F),
            hairline_strong: rgb(0x2A2A2A),
            border_hover: rgb(0x454545),
            text: rgb(0xEDEDED),
            text_muted: rgb(0xA1A1A1),
            text_faint: rgb(0x8A8A8A),
            primary_hover: rgb(0xD4D4D4),
            on_primary: rgb(0x0A0A0A),
            accent: rgb(0xFF5C72),
            accent_hover: rgb(0xFF7A8C),
            accent_text: rgb(0xFF8A99),
            on_accent: rgb(0x2A0A0D),
            accent_wash: rgb(0x2A1218),
            danger: rgb(0xFF7A45),
            danger_wash: rgb(0x2A160C),
            warning: rgb(0xE2BE45),
            warning_wash: rgb(0x241F0C),
            success: rgb(0xEDEDED),
            sheet: rgb(0x0D0D0D),
            grid: rgb(0x2A2A2A),
            edge: rgb(0x7A7A7A),
            ink: rgb(0xEDEDED),
            ink_muted: rgb(0xA1A1A1),
            shape_fill: rgb(0x161616),
            header_fill: rgb(0x161616),
            selection: rgb(0xFF5C72),
            selection_wash: a(0xFF5C72, 0.14),
        }
    }

    /// Solarized light (Solarized by Ethan Schoonover, https://ethanschoonover.com/solarized/); text shades are one
    /// step darker than canonical so small labels stay readable.
    pub fn solarized_light() -> Self {
        Self {
            dark: false,
            chrome: rgb(0xEEE8D5),
            panel: rgb(0xF5EFDC),
            raised: rgb(0xFDF6E3),
            recessed: rgb(0xEEE8D5),
            hover: a(0x586E75, 0.08),
            pressed: a(0x586E75, 0.14),
            selected: a(0x586E75, 0.11),
            hairline: rgb(0xE2DBC4),
            hairline_strong: rgb(0xD0C8AE),
            border_hover: rgb(0xBDB598),
            text: rgb(0x073642),
            text_muted: rgb(0x4E656D),
            text_faint: rgb(0x536970),
            primary_hover: mix(rgb(0x073642), rgb(0xF5EFDC), 0.86),
            on_primary: rgb(0xF5EFDC),
            accent: rgb(0x268BD2),
            accent_hover: rgb(0x1F7ABD),
            accent_text: rgb(0x1D6FA8),
            on_accent: rgb(0xFDF6E3),
            accent_wash: rgb(0xDCE8E6),
            danger: rgb(0xC4271F),
            danger_wash: rgb(0xF8E2D2),
            warning: rgb(0x8F6B00),
            warning_wash: rgb(0xF3EBC9),
            success: rgb(0x5F7000),
            sheet: rgb(0xFDF6E3),
            grid: rgb(0xE4DCC4),
            edge: rgb(0xB7AE92),
            ink: rgb(0x073642),
            ink_muted: rgb(0x586E75),
            shape_fill: rgb(0xFDF6E3),
            header_fill: rgb(0xF1EAD4),
            selection: rgb(0x268BD2),
            selection_wash: a(0x268BD2, 0.10),
        }
    }

    /// Solarized dark; see [`Colors::solarized_light`] for the contrast adjustment.
    pub fn solarized_dark() -> Self {
        Self {
            dark: true,
            chrome: rgb(0x00222B),
            panel: rgb(0x002B36),
            raised: rgb(0x073642),
            recessed: rgb(0x00222B),
            hover: a(0x93A1A1, 0.08),
            pressed: a(0x93A1A1, 0.14),
            selected: a(0x93A1A1, 0.11),
            hairline: rgb(0x0B3B47),
            hairline_strong: rgb(0x184B57),
            border_hover: rgb(0x2B5F6B),
            text: rgb(0xA6B3B3),
            text_muted: rgb(0x96A6A7),
            text_faint: rgb(0x8FA5A9),
            primary_hover: mix(rgb(0xA6B3B3), rgb(0x002B36), 0.86),
            on_primary: rgb(0x002B36),
            accent: rgb(0x268BD2),
            accent_hover: rgb(0x3B9BE0),
            accent_text: rgb(0x4FA7E4),
            on_accent: rgb(0x002B36),
            accent_wash: rgb(0x0A3D56),
            danger: rgb(0xE5534F),
            danger_wash: rgb(0x2E2A30),
            warning: rgb(0xC69A1A),
            warning_wash: rgb(0x2A2E1E),
            success: rgb(0x9BAE1A),
            sheet: rgb(0x002B36),
            grid: rgb(0x0D3C47),
            edge: rgb(0x4F6B72),
            ink: rgb(0xA6B3B3),
            ink_muted: rgb(0x6E8287),
            shape_fill: rgb(0x03303C),
            header_fill: rgb(0x073642),
            selection: rgb(0x268BD2),
            selection_wash: a(0x268BD2, 0.16),
        }
    }

    /// The part of these colours a scene is drawn with.
    pub fn palette(&self) -> Palette {
        Palette {
            dark: self.dark,
            sheet: self.sheet,
            ink: self.ink,
            ink_muted: self.ink_muted,
            shape_fill: self.shape_fill,
            header_fill: self.header_fill,
            hairline_strong: self.hairline_strong,
            recessed: self.recessed,
            accent: self.accent,
            accent_text: self.accent_text,
            warning: self.warning,
            success: self.success,
            edge: self.edge,
        }
    }

    /// These colours recoloured with `accent`, the selection washed at `wash`.
    pub fn with_accent(mut self, accent: Accent, wash: f32) -> Self {
        self.accent = rgb(accent.accent);
        self.accent_hover = rgb(accents::hover(accent.accent, self.dark));
        self.accent_text = rgb(accent.text);
        self.on_accent = rgb(accent.on);
        self.accent_wash = rgb(accent.wash);
        self.selection = rgb(accent.selection);
        self.selection_wash = a(accent.selection, wash);
        if let Some((danger, danger_wash)) = accent.danger {
            self.danger = rgb(danger);
            self.danger_wash = rgb(danger_wash);
        }
        self
    }
}

/// A theme family: neutral palettes plus the accents that suit them.
pub struct Family {
    pub id: &'static str,
    pub name: &'static str,
    light: fn() -> Colors,
    dark: fn() -> Colors,
    /// How strongly the selection colour washes a selected element, in light and in dark.
    wash: [f32; 2],
    pub accents: &'static [AccentDef],
}

impl Family {
    /// The family's palette for the requested mode, before an accent is applied.
    pub fn neutrals(&self, dark: bool) -> Colors {
        if dark {
            (self.dark)()
        } else {
            (self.light)()
        }
    }

    /// Looks up an accent by id, falling back to the family's first accent for unknown ids.
    pub fn accent(&self, id: &str) -> &'static AccentDef {
        let id = accents::canonical_accent(id);
        self.accents
            .iter()
            .find(|accent| accent.id == id)
            .or_else(|| self.accents.first())
            .unwrap_or(&accents::CARDINAL[0])
    }

    /// True when the family offers an accent with this id.
    pub fn has_accent(&self, id: &str) -> bool {
        self.accents.iter().any(|accent| accent.id == id)
    }

    /// The family's palette for the mode, recoloured with accent `id`.
    pub fn resolve(&self, dark: bool, accent: &str) -> Colors {
        let def = self.accent(accent);
        self.neutrals(dark).with_accent(
            if dark { def.dark } else { def.light },
            self.wash[usize::from(dark)],
        )
    }
}

/// Every built-in family. The first one is the default.
pub static FAMILIES: [Family; 2] = [
    Family {
        id: "cardinal",
        name: "Cardinal",
        light: Colors::cardinal_light,
        dark: Colors::cardinal_dark,
        wash: [0.08, 0.14],
        accents: &accents::CARDINAL,
    },
    Family {
        id: "solarized",
        name: "Solarized",
        light: Colors::solarized_light,
        dark: Colors::solarized_dark,
        wash: [0.10, 0.16],
        accents: &accents::SOLARIZED,
    },
];

/// The family with this id, or the default family for unknown ids.
pub fn family(id: &str) -> &'static Family {
    FAMILIES
        .iter()
        .find(|family| family.id == id)
        .unwrap_or(&FAMILIES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_accent_leaves_the_default_palette_as_it_is() {
        let light = family("cardinal").resolve(false, "cardinal");
        assert_eq!(light.accent, Colors::cardinal_light().accent);
        assert_eq!(light.selection, Colors::cardinal_light().selection);
        assert_eq!(family("nothing").id, "cardinal");
    }

    #[test]
    fn solarized_takes_its_own_accents_and_unknown_ones_fall_back_to_the_first() {
        let solarized = family("solarized");
        assert!(!solarized.has_accent("cardinal"));
        assert_eq!(solarized.accent("cardinal").id, solarized.accents[0].id);
        assert_eq!(
            solarized.resolve(true, "nothing").sheet,
            Colors::solarized_dark().sheet
        );
        assert_eq!(
            solarized.resolve(false, "blue").palette().sheet,
            rgb(0xFDF6E3)
        );
    }
}
