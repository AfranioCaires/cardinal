//! Per-element visual overrides.
//!
//! Every [`Style`] field is optional: `None` means "use the theme default", so a
//! default style serializes to nothing. The brModelo converters map brModelo 3 fonts
//! and colors onto these types.

use serde::{Deserialize, Serialize};

use crate::geom::Color;

/// Font description. Default is bold Arial 12, matching brModelo 3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Font {
    pub family: String,
    /// Size in diagram units (points at 100% zoom).
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: "Arial".into(),
            size: 12.0,
            bold: true,
            italic: false,
        }
    }
}

impl Font {
    /// Excalidraw's hand-drawn family, shipped with the app.
    pub const HAND_FAMILY: &'static str = "Excalifont";
    /// The plain sans-serif family shipped with the app, Excalidraw's "normal" text.
    pub const SANS_FAMILY: &'static str = "Inter";
    /// The monospace family shipped with the app, Excalidraw's "code" text.
    pub const CODE_FAMILY: &'static str = "Fira Mono";

    /// Builds a font from brModelo 3 values; `style` is a `java.awt.Font` bitmask (1 bold, 2 italic).
    pub fn from_brmodelo(family: &str, size: f32, style: i32) -> Self {
        Self {
            family: family.to_string(),
            size,
            bold: style & 1 != 0,
            italic: style & 2 != 0,
        }
    }
    /// Inverse of [`Font::from_brmodelo`] for the style bitmask.
    pub fn brmodelo_style(&self) -> i32 {
        (self.bold as i32) | ((self.italic as i32) << 1)
    }
}

/// Optional overrides of font, colors and shape rendering for one element.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Style {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<Font>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    /// Fill opacity from `0.0` to `1.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f32>,
    /// Corner radius in diagram units for rectangular shapes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<f32>,
    /// Which sides of a rectangle get a border; `None` borders all four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<Sides>,
    /// How the lines of a shape's or text box's label sit across it; `None` is the kind's own alignment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    /// `Some(false)` breaks a shape's or text box's label only at its own line breaks; `None` wraps it to the width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
}

/// Horizontal placement of label lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// The sides of a rectangle that are bordered, such as the cells of a table that only draw the lines between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sides {
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
    pub left: bool,
}

impl Sides {
    /// All four sides.
    pub const ALL: Sides = Sides {
        top: true,
        right: true,
        bottom: true,
        left: true,
    };

    /// Each side bordered by either `self` or `other`.
    pub fn union(self, other: Sides) -> Sides {
        Sides {
            top: self.top || other.top,
            right: self.right || other.right,
            bottom: self.bottom || other.bottom,
            left: self.left || other.left,
        }
    }
}

/// Two-color fill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    pub start: Color,
    pub end: Color,
    /// Gradient axis code inherited from brModelo 3.
    pub direction: u8,
}
