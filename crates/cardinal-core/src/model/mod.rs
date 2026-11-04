//! The diagram data model.
//!
//! [`Diagram`] owns a list of [`Element`]s; each element's [`ElementKind`] picks one of
//! the conceptual ([`conceptual`]), logical ([`logical`]) or generic variants. [`Style`]
//! holds optional overrides and [`extra`] the free-form settings. Everything here is
//! plain serde data with no behaviour beyond small queries, so it doubles as the saved
//! file format; fields that older files lack carry `#[serde(default)]`. Geometry
//! and routing are in [`crate::layout`], edits in [`crate::edit`].

mod conceptual;
mod diagram;
mod element;
pub mod extra;
mod logical;
mod style;

pub use conceptual::*;
pub use diagram::*;
pub use element::*;
pub use logical::*;
pub use style::*;

use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

/// Identifier of an element, unique within one [`Diagram`]. Serialized as a bare number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ElementId(pub u32);

/// Which notation a diagram uses, which decides the palette, conversion and export options.
///
/// `Wbs` accepts the older name `eap` when reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagramKind {
    Conceptual,
    Logical,
    Flowchart,
    Activity,
    #[serde(alias = "eap")]
    Wbs,
    Free,
}

impl DiagramKind {
    /// Every kind, in menu order.
    pub const ALL: [DiagramKind; 6] = [
        DiagramKind::Conceptual,
        DiagramKind::Logical,
        DiagramKind::Flowchart,
        DiagramKind::Activity,
        DiagramKind::Wbs,
        DiagramKind::Free,
    ];

    /// Localized display name.
    pub fn label(self) -> &'static str {
        match self {
            DiagramKind::Conceptual => tr!("core.diagram_kind.conceptual"),
            DiagramKind::Logical => tr!("core.diagram_kind.logical"),
            DiagramKind::Flowchart => tr!("core.diagram_kind.flowchart"),
            DiagramKind::Activity => tr!("core.diagram_kind.activity"),
            DiagramKind::Wbs => tr!("core.diagram_kind.wbs"),
            DiagramKind::Free => tr!("core.diagram_kind.free"),
        }
    }

    /// Name of the kind in brModelo 3 files, such as `tpConceitual`.
    pub fn legacy_name(self) -> &'static str {
        match self {
            DiagramKind::Conceptual => "tpConceitual",
            DiagramKind::Logical => "tpLogico",
            DiagramKind::Flowchart => "tpFluxo",
            DiagramKind::Activity => "tpAtividade",
            DiagramKind::Wbs => "tpEap",
            DiagramKind::Free => "tpLivre",
        }
    }

    /// Parses a brModelo 3 kind name, ignoring ASCII case.
    pub fn from_legacy(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.legacy_name().eq_ignore_ascii_case(s))
    }
}

pub(super) fn one() -> f32 {
    1.0
}

pub(super) fn yes() -> bool {
    true
}
