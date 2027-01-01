/// A color with straight alpha, each channel from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

/// The opaque color of `hex`, written `0xRRGGBB`.
pub fn rgb(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes().map(|byte| byte as f32 / 255.0);
    Rgba { r, g, b, a: 1.0 }
}

/// The theme colors a scene is drawn with: the part of the app's tokens that the drawing reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// True for dark themes; light colors are toned down and dark ones lifted to stay legible.
    pub dark: bool,
    /// The page the diagram sits on.
    pub sheet: Rgba,
    pub ink: Rgba,
    pub ink_muted: Rgba,
    pub shape_fill: Rgba,
    pub header_fill: Rgba,
    pub hairline_strong: Rgba,
    pub recessed: Rgba,
    pub accent: Rgba,
    pub accent_text: Rgba,
    pub warning: Rgba,
    pub success: Rgba,
    /// Links that have no color of their own, on the live canvas.
    pub edge: Rgba,
}

impl Palette {
    /// The light theme, which image and PDF exports always use.
    pub fn light() -> Self {
        Palette {
            dark: false,
            sheet: rgb(0xFAFAFA),
            ink: rgb(0x0A0A0A),
            ink_muted: rgb(0x666666),
            shape_fill: rgb(0xFFFFFF),
            header_fill: rgb(0xFFFFFF),
            hairline_strong: rgb(0xE3E3E3),
            recessed: rgb(0xF2F2F2),
            accent: rgb(0xC41E3A),
            accent_text: rgb(0xC41E3A),
            warning: rgb(0x7A6200),
            success: rgb(0x0A0A0A),
            edge: rgb(0x858585),
        }
    }

    /// The dark theme, which the canvas uses when the system is dark.
    pub fn dark() -> Self {
        Palette {
            dark: true,
            sheet: rgb(0x0D0D0D),
            ink: rgb(0xEDEDED),
            ink_muted: rgb(0xA1A1A1),
            shape_fill: rgb(0x161616),
            header_fill: rgb(0x161616),
            hairline_strong: rgb(0x2A2A2A),
            recessed: rgb(0x1C1C1C),
            accent: rgb(0xFF5C72),
            accent_text: rgb(0xFF8A99),
            warning: rgb(0xE2BE45),
            success: rgb(0xEDEDED),
            edge: rgb(0x7A7A7A),
        }
    }
}
