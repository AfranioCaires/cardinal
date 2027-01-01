//! What the phone's sheet of properties offers and the changes its fields make: the colours, widths and arrow ends
//! it lists, and place and size typed as numbers.

use cardinal_core::{layout, Color, Element};
use cardinal_i18n::tr;

use crate::doc::Document;
use crate::geometry::LEAST_SIDE;

/// The outline widths offered, in diagram units.
pub const WIDTHS: [f32; 4] = [1.0, 1.5, 2.0, 3.0];

/// The ends of a line that carry an arrow, the start and the end, for each option offered.
pub const HEADS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// A color offered: the one an element keeps, or `None` for the theme's own, and how its swatch looks on a light and
/// on a dark screen.
pub struct Offer {
    pub keeps: Option<Color>,
    pub light: u32,
    pub dark: u32,
}

const fn offer(light: u32, dark: u32) -> Offer {
    let [_, red, green, blue] = light.to_be_bytes();
    Offer {
        keeps: Some(Color(red, green, blue, 255)),
        light,
        dark,
    }
}

/// The fills, after no fill at all.
pub const FILLS: [Offer; 7] = [
    Offer {
        keeps: None,
        light: 0xFFFFFF,
        dark: 0x161616,
    },
    offer(0xEDEDED, 0x2A2A2A),
    offer(0xFCE4E6, 0x43202A),
    offer(0xFFEBD6, 0x43301A),
    offer(0xFFF6C7, 0x3D3714),
    offer(0xDFF3E4, 0x183A26),
    offer(0xDDEBFD, 0x1B3150),
];

pub const LINES: [Offer; 8] = [
    Offer {
        keeps: None,
        light: 0x0A0A0A,
        dark: 0xEDEDED,
    },
    offer(0x666666, 0xA1A1A1),
    offer(0xC41E3A, 0xFF5C72),
    offer(0xC2410C, 0xFF7A45),
    offer(0xB08900, 0xE2BE45),
    offer(0x1D7046, 0x5DCB8E),
    offer(0x2563EB, 0x6B9BFF),
    offer(0x7C3AED, 0xA78BFA),
];

/// What a shape without a fill keeps.
pub const NO_FILL: Color = Color(0, 0, 0, 0);

/// One of the numeric fields of place and size.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    X,
    Y,
    Width,
    Height,
}

impl Measure {
    pub const ALL: [Measure; 4] = [Measure::X, Measure::Y, Measure::Width, Measure::Height];

    pub fn of(self, element: &Element) -> f32 {
        let bounds = element.bounds;
        match self {
            Measure::X => bounds.x,
            Measure::Y => bounds.y,
            Measure::Width => bounds.w,
            Measure::Height => bounds.h,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Measure::X => tr!("phone.x"),
            Measure::Y => tr!("phone.y"),
            Measure::Width => tr!("phone.w"),
            Measure::Height => tr!("phone.h"),
        }
    }
}

/// `text` as a number, taking a comma as the decimal mark as Portuguese, Spanish and Italian write it.
pub fn parse_number(text: &str) -> Option<f32> {
    text.trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

/// `v` without trailing zeros, with the decimal mark of the language.
pub fn show_number(v: f32) -> String {
    let text = format!("{}", (v * 10.0).round() / 10.0);
    if cardinal_i18n::language() == "en" {
        text
    } else {
        text.replace('.', ",")
    }
}

/// Moves or sizes the one selected shape to `v` along `measure`, typing into the same undo step as the number before.
/// Returns whether it changed anything.
pub fn set_measure(doc: &mut Document, measure: Measure, v: f32) -> bool {
    let [only] = doc.selection.as_slice() else {
        return false;
    };
    let Some(element) = doc.diagram.get(*only).filter(|e| e.line().is_none()) else {
        return false;
    };
    let (id, now) = (element.id, measure.of(element));
    let v = match measure {
        Measure::Width | Measure::Height => v.max(LEAST_SIDE),
        Measure::X | Measure::Y => v,
    };
    if (v - now).abs() < 0.05 {
        return false;
    }
    let label = match measure {
        Measure::X | Measure::Y => tr!("canvas.edit.move_element"),
        Measure::Width | Measure::Height => tr!("canvas.edit.resize"),
    };
    doc.edit_coalesced(
        &format!("phone-measure-{}", id.0),
        label,
        |diagram| match measure {
            Measure::X => layout::move_elements(diagram, &[id], v - now, 0.0),
            Measure::Y => layout::move_elements(diagram, &[id], 0.0, v - now),
            Measure::Width | Measure::Height => {
                if let Some(element) = diagram.get_mut(id) {
                    match measure {
                        Measure::Width => element.bounds.w = v,
                        _ => element.bounds.h = v,
                    }
                }
            }
        },
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_offered_is_kept_once() {
        for offers in [FILLS.as_slice(), LINES.as_slice()] {
            for (i, offer) in offers.iter().enumerate() {
                assert_eq!(offers.iter().position(|o| o.keeps == offer.keeps), Some(i));
            }
        }
    }

    #[test]
    fn numbers_are_read_with_either_decimal_mark() {
        assert_eq!(parse_number(" 1,5 "), Some(1.5));
        assert_eq!(parse_number("234"), Some(234.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("inf"), None);
    }
}
