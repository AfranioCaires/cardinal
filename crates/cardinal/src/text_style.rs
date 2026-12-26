//! Changes to the whole text of an element, made the same way from the desktop's format bar and the phone's sheet.

use cardinal_core::{Element, ElementKind, Font};

use crate::render::scene::label_is_bold;

/// Font sizes the size buttons step through, within what the canvas draws.
const SIZES: [f32; 14] = [
    8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0,
];

/// Whether the alignment buttons apply to `element`: free shapes and text boxes.
pub(crate) fn alignable(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Text | ElementKind::Shape { .. })
}

/// The size of the text of `element`, in diagram units.
pub(crate) fn font_size(element: &Element) -> f32 {
    element.style.font.as_ref().map_or(12.0, |f| f.size)
}

/// Makes the text of `element` one size step bigger, or smaller unless `up`; at either end it stays.
pub(crate) fn step_font_size(element: &mut Element, up: bool) {
    let now = font_size(element);
    let next = if up {
        SIZES.iter().copied().find(|s| *s > now + 0.1)
    } else {
        SIZES.iter().rev().copied().find(|s| *s < now - 0.1)
    };
    let Some(size) = next else { return };
    let bold = label_is_bold(element);
    element
        .style
        .font
        .get_or_insert_with(|| Font {
            family: Font::default().family,
            size,
            bold,
            italic: false,
        })
        .size = size;
}
