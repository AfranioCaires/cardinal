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
pub(crate) mod index;
pub mod extra;
/// Adding, removing and reordering layers.
mod layering;
mod logical;
/// Images embedded in elements, kept as `data:` URLs shared between copies.
pub mod picture;
/// The part of an image an element shows.
mod crop;
pub use crop::Crop;
/// Groups, containers and layers: which element holds which, and what is shown.
mod owner;
/// Styled stretches of element text and the edits that keep them in step with it.
mod rich;
mod style;

pub use conceptual::*;
pub use diagram::*;
pub use element::*;
pub use logical::*;
pub use owner::*;
pub use picture::Picture;
pub use rich::*;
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
    /// Document database (NoSQL): collections whose fields nest objects and arrays, linked by reference or embedding.
    Document,
    Flowchart,
    Activity,
    #[serde(alias = "eap")]
    Wbs,
    Free,
    /// UML class diagram.
    Class,
    /// UML use case diagram.
    UseCase,
    /// UML sequence diagram.
    Sequence,
    /// UML state machine diagram.
    State,
    /// Software architecture: clients, services, stores and the traffic between them.
    SystemDesign,
    /// A hand-drawn whiteboard with Excalidraw's tools and look, read from and saved to `.excalidraw` files.
    Excalidraw,
    /// Screen sketches: windows, browsers and phones holding buttons, fields, tabs and tables.
    Wireframe,
    /// People and areas of an organization, as a tree laid out automatically.
    OrgChart,
    /// Decision trees (questions, answers on the branches, outcomes) and feature trees (product, modules,
    /// features with a status), laid out automatically.
    Tree,
    /// A central topic with branches of topics around it, laid out automatically and colored per branch.
    MindMap,
    /// Network topology: devices, the cables between them and the VLANs or subnets that hold them.
    Network,
    /// C4 architecture: people, software systems, containers and components, one zoom level per diagram.
    C4,
    /// Data flow: external entities, numbered processes, data stores and the flows between them.
    Dfd,
    /// Event Storming: sticky notes in the method's colors along a timeline, in bounded context lanes.
    EventStorming,
    /// BPMN 2.0 business processes: events, tasks, gateways and data in pools and lanes.
    Bpmn,
}

impl DiagramKind {
    /// Every kind, in menu order.
    pub const ALL: [DiagramKind; 22] = [
        DiagramKind::Conceptual,
        DiagramKind::Logical,
        DiagramKind::Document,
        DiagramKind::Flowchart,
        DiagramKind::Activity,
        DiagramKind::Wbs,
        DiagramKind::Free,
        DiagramKind::Excalidraw,
        DiagramKind::SystemDesign,
        DiagramKind::Wireframe,
        DiagramKind::OrgChart,
        DiagramKind::Tree,
        DiagramKind::MindMap,
        DiagramKind::Network,
        DiagramKind::C4,
        DiagramKind::Dfd,
        DiagramKind::EventStorming,
        DiagramKind::Bpmn,
        DiagramKind::Class,
        DiagramKind::UseCase,
        DiagramKind::Sequence,
        DiagramKind::State,
    ];

    /// The kinds drawn with the shape catalogue rather than the data-modeling tools, in menu order.
    pub const SHAPE_KINDS: [DiagramKind; 19] = [
        DiagramKind::Flowchart,
        DiagramKind::Activity,
        DiagramKind::Wbs,
        DiagramKind::Free,
        DiagramKind::Excalidraw,
        DiagramKind::SystemDesign,
        DiagramKind::Wireframe,
        DiagramKind::OrgChart,
        DiagramKind::Tree,
        DiagramKind::MindMap,
        DiagramKind::Network,
        DiagramKind::C4,
        DiagramKind::Dfd,
        DiagramKind::EventStorming,
        DiagramKind::Bpmn,
        DiagramKind::Class,
        DiagramKind::UseCase,
        DiagramKind::Sequence,
        DiagramKind::State,
    ];

    /// Whether this is one of the UML kinds, which draw line labels and offer relationship presets.
    pub fn is_uml(self) -> bool {
        matches!(
            self,
            DiagramKind::Class | DiagramKind::UseCase | DiagramKind::Sequence | DiagramKind::State
        )
    }

    /// Localized display name.
    pub fn label(self) -> &'static str {
        match self {
            DiagramKind::Conceptual => tr!("core.diagram_kind.conceptual"),
            DiagramKind::Logical => tr!("core.diagram_kind.logical"),
            DiagramKind::Document => tr!("core.diagram_kind.document"),
            DiagramKind::Flowchart => tr!("core.diagram_kind.flowchart"),
            DiagramKind::Activity => tr!("core.diagram_kind.activity"),
            DiagramKind::Wbs => tr!("core.diagram_kind.wbs"),
            DiagramKind::Free => tr!("core.diagram_kind.free"),
            DiagramKind::Class => tr!("core.diagram_kind.class"),
            DiagramKind::UseCase => tr!("core.diagram_kind.use_case"),
            DiagramKind::Sequence => tr!("core.diagram_kind.sequence"),
            DiagramKind::State => tr!("core.diagram_kind.state"),
            DiagramKind::SystemDesign => tr!("core.diagram_kind.system_design"),
            DiagramKind::Excalidraw => tr!("core.diagram_kind.excalidraw"),
            DiagramKind::Wireframe => tr!("core.diagram_kind.wireframe"),
            DiagramKind::OrgChart => tr!("core.diagram_kind.org_chart"),
            DiagramKind::Tree => tr!("core.diagram_kind.tree"),
            DiagramKind::MindMap => tr!("core.diagram_kind.mind_map"),
            DiagramKind::Network => tr!("core.diagram_kind.network"),
            DiagramKind::C4 => tr!("core.diagram_kind.c4"),
            DiagramKind::Dfd => tr!("core.diagram_kind.dfd"),
            DiagramKind::EventStorming => tr!("core.diagram_kind.event_storming"),
            DiagramKind::Bpmn => tr!("core.diagram_kind.bpmn"),
        }
    }

    /// Name of the kind in brModelo 3 files, such as `tpConceitual`.
    ///
    /// brModelo 3 has no UML diagrams, so the UML kinds are written as free-form diagrams.
    pub fn legacy_name(self) -> &'static str {
        match self {
            DiagramKind::Conceptual => "tpConceitual",
            DiagramKind::Logical | DiagramKind::Document => "tpLogico",
            DiagramKind::Flowchart => "tpFluxo",
            DiagramKind::Activity => "tpAtividade",
            DiagramKind::Wbs => "tpEap",
            DiagramKind::Free
            | DiagramKind::Class
            | DiagramKind::UseCase
            | DiagramKind::Sequence
            | DiagramKind::State
            | DiagramKind::SystemDesign
            | DiagramKind::Excalidraw
            | DiagramKind::Wireframe
            | DiagramKind::OrgChart
            | DiagramKind::Tree
            | DiagramKind::MindMap
            | DiagramKind::Network
            | DiagramKind::C4
            | DiagramKind::Dfd
            | DiagramKind::EventStorming
            | DiagramKind::Bpmn => "tpLivre",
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
