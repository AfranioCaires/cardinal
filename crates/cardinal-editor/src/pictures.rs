//! Placing image files in the diagram, with the size their pixels give them.

use cardinal_core::model::picture::{mime_of_path, sniff};
use cardinal_core::{edit, ElementId, Picture, Point};
use cardinal_i18n::tr;

use crate::doc::Document;

/// Longest side, in diagram units, of a newly placed image.
pub const PLACED_MAX: f32 = 480.0;
/// How far each further image of one drop or pick is moved from the one before.
pub const STEP: f32 = 24.0;

/// The picture of image `bytes` named `name`, whose pixels measure `pixels`, with the size it is placed at; `None`
/// when they are not an image this app places.
pub fn read(bytes: &[u8], name: &str, pixels: (f32, f32)) -> Option<(Picture, (f32, f32))> {
    let mime = sniff(bytes).or_else(|| mime_of_path(name))?;
    if pixels.0 <= 0.0 || pixels.1 <= 0.0 {
        return None;
    }
    let size = edit::picture_size(pixels, PLACED_MAX);
    Some((Picture::from_bytes(mime, bytes), size))
}

/// Adds `pictures` around `middle`, each a step from the one before, on the current layer, as one undo step, and
/// selects them.
pub fn insert(
    doc: &mut Document,
    pictures: Vec<(Picture, (f32, f32))>,
    middle: Point,
) -> Vec<ElementId> {
    let layer = doc.layer;
    let mut made = Vec::new();
    doc.edit(tr!("workspace.edit.insert_picture"), |diagram| {
        for (i, (picture, size)) in pictures.into_iter().enumerate() {
            let shift = i as f32 * STEP;
            let id = edit::create_picture(
                diagram,
                picture,
                Point::new(middle.x + shift, middle.y + shift),
                size,
            );
            if let Some(element) = diagram.get_mut(id) {
                element.layer = layer;
            }
            made.push(id);
        }
    });
    doc.select(made.clone());
    made
}

#[cfg(test)]
mod tests;
