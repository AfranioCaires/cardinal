//! The diagram data model.
//!
//! [`Diagram`] owns a list of [`Element`]s; each element's [`ElementKind`] picks one of
//! the conceptual ([`conceptual`]), logical ([`logical`]) or generic variants. [`Style`]
//! holds optional overrides and [`extra`] the free-form settings. Everything here is
//! plain serde data with no behaviour beyond small queries, so it doubles as the saved
//! file format; fields that older files lack carry `#[serde(default)]`. Geometry
//! and routing are in [`crate::layout`], edits in [`crate::edit`].

mod complement;
mod conceptual;
/// The part of an image an element shows.
mod crop;
mod diagram;
mod element;
/// The kinds of diagram; what each kind means is the table in [`crate::kinds`].
mod kind;
pub mod extra;
pub(crate) mod index;
/// Adding, removing and reordering layers.
mod layering;
mod logical;
/// Images embedded in elements, kept as `data:` URLs shared between copies.
pub mod picture;
pub use crop::Crop;
/// Groups, containers and layers: which element holds which, and what is shown.
mod owner;
/// Styled stretches of element text and the edits that keep them in step with it.
mod rich;
mod style;

pub use complement::{referencing_type, Complement};
pub use conceptual::*;
pub use diagram::*;
pub use element::*;
pub use kind::*;
pub use logical::*;
pub use owner::*;
pub use picture::Picture;
pub use rich::*;
pub use style::*;

use serde::{Deserialize, Serialize};

/// Identifier of an element, unique within one [`Diagram`]. Serialized as a bare number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ElementId(pub u32);

pub(super) fn one() -> f32 {
    1.0
}

pub(super) fn yes() -> bool {
    true
}
