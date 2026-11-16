//! What Cardinal does with each UML metaclass, in one table: the shape or line it is drawn as, whether it is an
//! instance, the stereotype its notation implies and which automatic page it goes to. Readers name metaclasses
//! as UML does, without namespace (`Class`, `Pseudostate`, `ControlFlow`).

use cardinal_core::uml::Relation;
use cardinal_core::DiagramKind;

use crate::build;

/// The notation of a metaclass drawn as a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Class,
    /// A UML 1 role: a lifeline on sequence diagrams, a class box elsewhere.
    Role,
    Interface,
    Enumeration,
    Package,
    Component,
    Cube,
    Actor,
    UseCase,
    Lifeline,
    Note,
    Fragment,
    State,
    FinalState,
    Pseudostate,
    Initial,
    ActivityFinal,
    Decision,
    ForkJoin,
    Lane,
    Action,
    Object,
}

impl Node {
    /// The Cardinal shape on a diagram of kind `kind`. `sort` is the pseudostate kind (`initial`, `choice`...).
    pub fn shape(self, kind: DiagramKind, is_abstract: bool, sort: &str) -> &'static str {
        let activity = kind == DiagramKind::Activity;
        let pick = |a: &'static str, s: &'static str| if activity { a } else { s };
        match self {
            Node::Class if is_abstract => "uml_abstract_class",
            Node::Class => "uml_class",
            Node::Role if kind == DiagramKind::Sequence => "uml_lifeline",
            Node::Role => "uml_class",
            Node::Interface => "uml_interface",
            Node::Enumeration => "uml_enumeration",
            Node::Package => "uml_package",
            Node::Component => "free_component",
            Node::Cube => "free_cube",
            Node::Actor => "uml_actor",
            Node::UseCase => "uml_use_case",
            Node::Lifeline => "uml_lifeline",
            Node::Note => build::note_shape(kind),
            Node::Fragment => "uml_fragment",
            Node::State => pick("activity_action", "uml_state"),
            Node::FinalState => pick("activity_final", "uml_final_state"),
            Node::Pseudostate => match sort {
                "" | "initial" | "junction" => pick("activity_initial", "uml_initial_state"),
                "fork" | "join" => pick("activity_fork_join", "uml_fork_join"),
                "choice" | "branch" => pick("activity_decision", "uml_choice"),
                _ => "free_circle",
            },
            Node::Initial => "activity_initial",
            Node::ActivityFinal => "activity_final",
            Node::Decision => "activity_decision",
            Node::ForkJoin => "activity_fork_join",
            Node::Lane => "activity_lane",
            Node::Action => "activity_action",
            Node::Object => "free_rectangle",
        }
    }
}

/// The notation of a metaclass drawn as a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Generalization,
    Realization,
    /// A realization when stereotyped `«realize»`, a dependency otherwise.
    Abstraction,
    Dependency,
    Include,
    Extend,
    Flow,
    Message,
    Association,
}

impl Line {
    /// The relation drawn. `realize` tells whether the element carries `«realize»`; `sort` is the message sort.
    pub fn relation(self, realize: bool, sort: &str) -> Relation {
        match self {
            Line::Generalization => Relation::Generalization,
            Line::Realization => Relation::Realization,
            Line::Abstraction if realize => Relation::Realization,
            Line::Abstraction | Line::Dependency => Relation::Dependency,
            Line::Include => Relation::Include,
            Line::Extend => Relation::Extend,
            Line::Flow => Relation::Transition,
            Line::Message => match sort {
                "reply" => Relation::Reply,
                "asynchCall" | "asynchSignal" | "async" => Relation::AsyncMessage,
                _ => Relation::SyncMessage,
            },
            Line::Association => Relation::Association,
        }
    }
}

/// The page a model with no stored diagrams shows an element on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Classes,
    UseCases,
    /// A member of its state machine's page.
    State,
    /// A member of its activity's page.
    Activity,
    /// A behavior with a page of its own (state machine, activity, interaction).
    Behavior,
}

/// What Cardinal does with one metaclass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Meta {
    pub node: Option<Node>,
    pub line: Option<Line>,
    /// Instances are written `name : Type`.
    pub instance: bool,
    /// The keyword a class box of this metaclass shows (`«interface»`).
    pub stereotype: Option<&'static str>,
    pub group: Option<Group>,
}

impl Meta {
    /// Whether elements of this metaclass are only drawn as lines (an association class is a box too).
    pub fn is_line(&self) -> bool {
        self.line.is_some() && self.node.is_none()
    }
}

const fn node(kind: Node) -> Meta {
    Meta {
        node: Some(kind),
        line: None,
        instance: false,
        stereotype: None,
        group: None,
    }
}

const fn line(kind: Line) -> Meta {
    Meta {
        node: None,
        line: Some(kind),
        instance: false,
        stereotype: None,
        group: None,
    }
}

impl Meta {
    const fn group(mut self, group: Group) -> Meta {
        self.group = Some(group);
        self
    }
    const fn keyword(mut self, text: &'static str) -> Meta {
        self.stereotype = Some(text);
        self
    }
    const fn instance(mut self) -> Meta {
        self.instance = true;
        self
    }
}

/// The table entry of metaclass `name`; unknown metaclasses get an empty entry, drawn with the default shape of
/// their diagram.
pub fn of(name: &str) -> Meta {
    use Group as G;
    use Node as N;
    let meta = match name {
        "Class" => node(N::Class).group(G::Classes),
        "Entity" => node(N::Class),
        "AssociationClass" => Meta {
            line: Some(Line::Association),
            ..node(N::Class).group(G::Classes)
        },
        "Signal" => node(N::Class).group(G::Classes).keyword("signal"),
        "DataType" => node(N::Class).group(G::Classes).keyword("dataType"),
        "PrimitiveType" => node(N::Class).keyword("primitive"),
        "Artifact" => node(N::Class).group(G::Classes).keyword("artifact"),
        "Object" | "InstanceSpecification" => node(N::Class).group(G::Classes).instance(),
        "Instance" => node(N::Class).instance(),
        "ClassifierRole" => node(N::Role).instance(),
        "Interface" => node(N::Interface).group(G::Classes).keyword("interface"),
        "Enumeration" => node(N::Enumeration)
            .group(G::Classes)
            .keyword("enumeration"),
        "Package" | "Model" | "Subsystem" | "Profile" => node(N::Package),
        "Component" => node(N::Component).group(G::Classes),
        "Node" => node(N::Cube).group(G::Classes),
        "Device" | "ExecutionEnvironment" | "NodeInstance" => node(N::Cube),
        "Actor" => node(N::Actor).group(G::UseCases),
        "UseCase" => node(N::UseCase).group(G::UseCases),
        "Lifeline" => node(N::Lifeline).instance(),
        "Comment" => node(N::Note),
        "Interaction" => node(N::Fragment).group(G::Behavior),
        "CombinedFragment" | "InteractionUse" => node(N::Fragment),
        "StateMachine" | "Activity" => Meta::default().group(G::Behavior),
        "State" | "SimpleState" | "CompositeState" => node(N::State).group(G::State),
        "SubmachineState" => node(N::State),
        "FinalState" => node(N::FinalState).group(G::State),
        "Pseudostate" => node(N::Pseudostate).group(G::State),
        "InitialNode" => node(N::Initial),
        "ActivityFinalNode" | "FlowFinalNode" => node(N::ActivityFinal),
        "DecisionNode" | "MergeNode" => node(N::Decision),
        "ForkNode" | "JoinNode" => node(N::ForkJoin),
        "ActivityPartition" | "Partition" => node(N::Lane),
        "ActionState" | "CallState" | "SubactivityState" | "StructuredActivityNode" => {
            node(N::Action)
        }
        "ObjectFlowState" | "CentralBufferNode" => node(N::Object),
        "Generalization" => line(Line::Generalization),
        "InterfaceRealization" | "Realization" | "ComponentRealization" | "Substitution" => {
            line(Line::Realization)
        }
        "Abstraction" => line(Line::Abstraction),
        "Dependency" | "Usage" | "Permission" => line(Line::Dependency),
        "Include" => line(Line::Include),
        "Extend" => line(Line::Extend),
        "Transition" | "ControlFlow" | "ObjectFlow" | "InformationFlow" => line(Line::Flow),
        "Message" => line(Line::Message),
        "Association" | "Link" | "Connector" | "AssociationRole" | "CommunicationPath" => {
            line(Line::Association)
        }
        k if k.ends_with("Action") => node(N::Action),
        k if k.ends_with("Pin") || k.ends_with("ObjectNode") => node(N::Object),
        _ => Meta::default(),
    };
    // Every node of an activity is drawn on its page, whatever its notation.
    if meta.group.is_none() && (name.ends_with("Node") || name.ends_with("Action")) {
        return meta.group(G::Activity);
    }
    meta
}
