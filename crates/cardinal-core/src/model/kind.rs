use serde::{Deserialize, Serialize};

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

}
