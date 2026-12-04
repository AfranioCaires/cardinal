//! Colour-vision safe palettes and contrast arithmetic.
//!
//! The safe colours come from Okabe and Ito, "Color Universal Design" (2008). Under protanopia and deuteranopia the
//! palette has no green, and success is drawn with the text colour and a check icon instead of a colour.

use crate::geom::Color;
use serde::{Deserialize, Serialize};

/// The kind of colour vision the interface and the diagrams are tuned for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorVision {
    #[default]
    Standard,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

impl ColorVision {
    /// Every mode, in the order they are offered.
    pub const ALL: [ColorVision; 4] = [
        ColorVision::Standard,
        ColorVision::Protanopia,
        ColorVision::Deuteranopia,
        ColorVision::Tritanopia,
    ];

    /// True when colours are left as they are.
    pub fn is_standard(self) -> bool {
        self == ColorVision::Standard
    }
}

const fn rgb(hex: u32) -> Color {
    Color((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

const BLUE: Color = rgb(0x0072B2);
const SKY: Color = rgb(0x56B4E9);
const ORANGE: Color = rgb(0xE69F00);
const YELLOW: Color = rgb(0xF0E442);
const VERMILION: Color = rgb(0xD55E00);
const PINK: Color = rgb(0xCC79A7);
const GREY: Color = rgb(0x6B6B6B);

/// Colours of the diagram palette: six hues that stay apart in `vision`.
pub fn diagram_palette(vision: ColorVision) -> [Color; 6] {
    match vision {
        ColorVision::Standard => [
            rgb(0x2448D8),
            rgb(0xC2410C),
            rgb(0x1F7A3D),
            rgb(0xB45309),
            rgb(0x7C3AED),
            GREY,
        ],
        ColorVision::Protanopia | ColorVision::Deuteranopia => {
            [BLUE, SKY, ORANGE, YELLOW, VERMILION, GREY]
        }
        ColorVision::Tritanopia => [BLUE, VERMILION, PINK, ORANGE, YELLOW, GREY],
    }
}

/// The colours that carry meaning in the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub error: Color,
    pub warning: Color,
    /// `None` draws success in the text colour, with a check icon.
    pub success: Option<Color>,
    /// Canvas selection colour; `None` keeps the accent.
    pub selection: Option<Color>,
}

/// The status colours for `vision` on a light or a dark surface.
pub fn status(vision: ColorVision, dark: bool) -> Status {
    if vision.is_standard() {
        return if dark {
            Status {
                error: rgb(0xF07167),
                warning: rgb(0xE0B252),
                success: Some(rgb(0x5DCB8E)),
                selection: None,
            }
        } else {
            Status {
                error: rgb(0xC2410C),
                warning: rgb(0x7A6200),
                success: Some(rgb(0x1F7A3D)),
                selection: None,
            }
        };
    }
    Status {
        error: VERMILION,
        warning: ORANGE,
        success: None,
        selection: Some(if dark { SKY } else { BLUE }),
    }
}

#[derive(Clone, Copy)]
enum Family {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Violet,
}

/// Saturation below which a colour is a grey and keeps its value.
const NEUTRAL_SATURATION: f32 = 0.18;

fn hue_and_saturation(color: Color) -> (f32, f32) {
    let Color(red, green, blue, _) = color;
    let (r, g, b) = (red as f32, green as f32, blue as f32);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if max <= 0.0 || delta <= 0.0 {
        return (0.0, 0.0);
    }
    let hue = if max == r {
        (g - b) / delta
    } else if max == g {
        2.0 + (b - r) / delta
    } else {
        4.0 + (r - g) / delta
    };
    ((hue * 60.0).rem_euclid(360.0), delta / max)
}

fn family_of(hue: f32) -> Family {
    match hue {
        h if !(20.0..340.0).contains(&h) => Family::Red,
        h if h < 45.0 => Family::Orange,
        h if h < 70.0 => Family::Yellow,
        h if h < 170.0 => Family::Green,
        h if h < 200.0 => Family::Cyan,
        h if h < 260.0 => Family::Blue,
        _ => Family::Violet,
    }
}

/// The colour that stands in for `color` in `vision`. Greys, and every colour in [`ColorVision::Standard`], are kept.
///
/// A colour is sorted by hue into red, orange, yellow, green, cyan, blue or violet and replaced by the safe colour
/// for that family, so two colours that were apart in hue stay apart.
pub fn remap(color: Color, vision: ColorVision) -> Color {
    if vision.is_standard() {
        return color;
    }
    let (hue, saturation) = hue_and_saturation(color);
    if saturation < NEUTRAL_SATURATION {
        return color;
    }
    let family = family_of(hue);
    let safe = match (vision, family) {
        (_, Family::Red) => VERMILION,
        (_, Family::Orange) => ORANGE,
        (_, Family::Yellow) => YELLOW,
        (_, Family::Green | Family::Blue) => BLUE,
        (ColorVision::Tritanopia, Family::Cyan) => BLUE,
        (ColorVision::Tritanopia, Family::Violet) => PINK,
        (_, Family::Cyan | Family::Violet) => SKY,
    };
    Color(safe.0, safe.1, safe.2, color.3)
}

/// Relative luminance of `color`, from 0 (black) to 1 (white), as WCAG 2 defines it.
pub fn luminance(color: Color) -> f32 {
    let linear = |channel: u8| {
        let value = channel as f32 / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.0) + 0.7152 * linear(color.1) + 0.0722 * linear(color.2)
}

/// Contrast ratio of two colours, from 1 to 21.
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// WCAG AA ratio for text.
pub const AA: f32 = 4.5;
/// WCAG AAA ratio for text, used by the high contrast setting.
pub const AAA: f32 = 7.0;

/// `foreground` moved toward black or white, whichever reaches `minimum` against `background` sooner, until the
/// ratio is met; unchanged when it already is.
pub fn with_contrast(foreground: Color, background: Color, minimum: f32) -> Color {
    if contrast_ratio(foreground, background) >= minimum {
        return foreground;
    }
    let target =
        if contrast_ratio(Color::BLACK, background) >= contrast_ratio(Color::WHITE, background) {
            Color::BLACK
        } else {
            Color::WHITE
        };
    let toward = |from: u8, to: u8, amount: f32| {
        (from as f32 + (to as f32 - from as f32) * amount).round() as u8
    };
    (1..=20)
        .map(|step| step as f32 / 20.0)
        .map(|amount| {
            Color(
                toward(foreground.0, target.0, amount),
                toward(foreground.1, target.1, amount),
                toward(foreground.2, target.2, amount),
                foreground.3,
            )
        })
        .find(|candidate| contrast_ratio(*candidate, background) >= minimum)
        .unwrap_or(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VISIONS: [ColorVision; 3] = [
        ColorVision::Protanopia,
        ColorVision::Deuteranopia,
        ColorVision::Tritanopia,
    ];

    fn sweep() -> impl Iterator<Item = Color> {
        (0..360).map(|degrees| {
            let h = degrees as f32 / 60.0;
            let x = 1.0 - (h % 2.0 - 1.0).abs();
            let (r, g, b) = match h as u32 {
                0 => (1.0, x, 0.0),
                1 => (x, 1.0, 0.0),
                2 => (0.0, 1.0, x),
                3 => (0.0, x, 1.0),
                4 => (x, 0.0, 1.0),
                _ => (1.0, 0.0, x),
            };
            Color((r * 220.0) as u8, (g * 220.0) as u8, (b * 220.0) as u8, 255)
        })
    }

    #[test]
    fn every_mode_tells_error_from_success() {
        for vision in ColorVision::ALL {
            for dark in [false, true] {
                let colors = status(vision, dark);
                assert_ne!(Some(colors.error), colors.success);
                assert_ne!(colors.error, colors.warning);
            }
        }
        for vision in VISIONS {
            assert_eq!(status(vision, false).success, None);
        }
    }

    #[test]
    fn colour_vision_modes_use_the_safe_blue_for_selection() {
        assert_eq!(status(ColorVision::Standard, false).selection, None);
        assert_eq!(
            status(ColorVision::Deuteranopia, false).selection,
            Some(rgb(0x0072B2))
        );
        assert_eq!(
            status(ColorVision::Deuteranopia, true).selection,
            Some(rgb(0x56B4E9))
        );
    }

    #[test]
    fn colour_vision_modes_have_no_green() {
        for vision in VISIONS {
            for color in diagram_palette(vision)
                .into_iter()
                .chain(sweep().map(|c| remap(c, vision)))
            {
                let (hue, saturation) = hue_and_saturation(color);
                assert!(
                    saturation < 0.25 || !(70.0..170.0).contains(&hue),
                    "{vision:?} kept the green {color:?}"
                );
            }
        }
    }

    #[test]
    fn remap_lands_in_the_palette_and_keeps_alpha() {
        for vision in VISIONS {
            let palette = diagram_palette(vision);
            for color in sweep() {
                let mapped = remap(Color(color.0, color.1, color.2, 90), vision);
                assert_eq!(mapped.3, 90);
                assert!(palette
                    .iter()
                    .any(|p| (p.0, p.1, p.2) == (mapped.0, mapped.1, mapped.2)));
            }
        }
    }

    #[test]
    fn greys_and_standard_vision_are_left_alone() {
        let grey = Color(120, 122, 121, 255);
        let red = Color(200, 30, 30, 255);
        for vision in VISIONS {
            assert_eq!(remap(grey, vision), grey);
        }
        assert_eq!(remap(red, ColorVision::Standard), red);
    }

    #[test]
    fn red_and_green_do_not_share_a_colour() {
        for vision in VISIONS {
            let red = remap(Color(200, 30, 30, 255), vision);
            let green = remap(Color(30, 160, 60, 255), vision);
            assert_ne!(red, green);
        }
    }

    #[test]
    fn contrast_ratio_matches_the_wcag_extremes() {
        assert!((contrast_ratio(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(Color::WHITE, Color::WHITE) - 1.0).abs() < 0.01);
    }

    #[test]
    fn with_contrast_reaches_the_minimum_on_light_and_dark() {
        let faint = Color(170, 170, 170, 255);
        for background in [Color::WHITE, Color(20, 20, 24, 255)] {
            let fixed = with_contrast(faint, background, AAA);
            assert!(contrast_ratio(fixed, background) >= AAA);
        }
        assert_eq!(with_contrast(Color::BLACK, Color::WHITE, AAA), Color::BLACK);
    }

    #[test]
    fn with_contrast_on_a_mid_tone_moves_toward_the_stronger_extreme() {
        let accent = Color(0x5B, 0x7C, 0xFF, 255);
        let navy = Color(0x0B, 0x10, 0x30, 255);
        let lifted = with_contrast(navy, accent, AAA);
        assert!(contrast_ratio(lifted, accent) >= contrast_ratio(navy, accent));
    }
}
