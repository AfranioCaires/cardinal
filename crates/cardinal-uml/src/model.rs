//! A UML model independent of the file it came from, and how its diagrams are drawn.
//!
//! The XMI readers fill a [`Model`]: one [`El`] per model element, keyed by the tool's id, with references to
//! other elements kept as ids. A diagram is then a list of [`NodeView`]s and [`EdgeView`]s (where the tool drew
//! each element) that [`draw`] turns into a Cardinal diagram, writing each element with its UML notation.
//! When a file holds no diagrams, [`auto_pages`] lays the model out instead.

use std::collections::HashMap;

use cardinal_core::uml::{self, Relation};
use cardinal_core::{
    Color, Diagram, DiagramKind, Element, ElementId, ElementKind, Line, Marker, Point, Rect,
};

use crate::build::{self, class_text, visibility};
use crate::{keys, Page};

/// A model element. `kind` is the UML metaclass without namespace (`Class`, `Association`, `Pseudostate`...).
#[derive(Clone, Debug, Default)]
pub struct El {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub stereotypes: Vec<String>,
    pub is_abstract: bool,
    pub attributes: Vec<Feature>,
    pub operations: Vec<Feature>,
    pub literals: Vec<String>,
    /// Association ends, in order.
    pub ends: Vec<End>,
    /// Directed relations: the child, client, extension or sender; messages: the sending lifeline.
    pub source: Option<String>,
    /// Directed relations: the parent, supplier or base; messages: the receiving lifeline.
    pub target: Option<String>,
    /// Lifelines, objects and parts: the classifier they are an instance of.
    pub classifier: Option<String>,
    /// Message sort (`synchCall`, `reply`...) or pseudostate kind (`initial`, `choice`...).
    pub sort: String,
    pub guard: String,
    pub trigger: String,
    pub effect: String,
    /// Comments: their body. Other elements: documentation.
    pub doc: String,
    /// The element that owns this one (package, class, interaction).
    pub owner: Option<String>,
    /// Slot values of an instance, as `name = value`.
    pub slots: Vec<String>,
    /// Elements a comment is attached to.
    pub annotated: Vec<String>,
}

/// An attribute or operation.
#[derive(Clone, Debug, Default)]
pub struct Feature {
    pub id: String,
    pub visibility: String,
    pub name: String,
    pub type_ref: Option<String>,
    pub type_name: String,
    pub multiplicity: String,
    pub default: String,
    pub is_static: bool,
    pub is_abstract: bool,
    pub params: Vec<Param>,
}

#[derive(Clone, Debug, Default)]
pub struct Param {
    /// `in`, `out`, `inout` or `return`.
    pub direction: String,
    pub name: String,
    pub type_ref: Option<String>,
    pub type_name: String,
}

/// An association end.
#[derive(Clone, Debug, Default)]
pub struct End {
    pub participant: Option<String>,
    pub name: String,
    pub multiplicity: String,
    /// `none`, `shared` or `composite`.
    pub aggregation: String,
    pub navigable: Option<bool>,
    pub visibility: String,
}

/// The elements of a model by id, in file order.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub elems: HashMap<String, El>,
    pub order: Vec<String>,
}

impl Model {
    pub fn add(&mut self, e: El) {
        if !self.elems.contains_key(&e.id) {
            self.order.push(e.id.clone());
        }
        self.elems.insert(e.id.clone(), e);
    }

    pub fn get(&self, id: &str) -> Option<&El> {
        self.elems.get(id)
    }

    /// The name of the type `r` refers to, or `name` when it is not in the model.
    pub fn type_text(&self, r: Option<&String>, name: &str) -> String {
        r.and_then(|r| self.get(r))
            .map(|e| e.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| name.to_string())
    }

    fn attribute(&self, a: &Feature) -> String {
        let mut out = String::new();
        let v = visibility(&a.visibility);
        if !v.is_empty() {
            out += v;
            out.push(' ');
        }
        out += &a.name;
        let t = self.type_text(a.type_ref.as_ref(), &a.type_name);
        if !t.is_empty() {
            out += &format!(": {t}");
        }
        if !a.multiplicity.is_empty() && a.multiplicity != "1" && a.multiplicity != "1..1" {
            out += &format!(" [{}]", a.multiplicity);
        }
        if !a.default.is_empty() {
            out += &format!(" = {}", a.default);
        }
        if a.is_static {
            out += " {static}";
        }
        out
    }

    fn operation(&self, o: &Feature) -> String {
        let mut out = String::new();
        let v = visibility(&o.visibility);
        if !v.is_empty() {
            out += v;
            out.push(' ');
        }
        out += &o.name;
        let args: Vec<String> = o
            .params
            .iter()
            .filter(|p| p.direction != "return")
            .map(|p| {
                let dir = match p.direction.as_str() {
                    "out" | "inout" => format!("{} ", p.direction),
                    _ => String::new(),
                };
                let t = self.type_text(p.type_ref.as_ref(), &p.type_name);
                if t.is_empty() {
                    format!("{dir}{}", p.name)
                } else {
                    format!("{dir}{}: {t}", p.name)
                }
            })
            .collect();
        out += &format!("({})", args.join(", "));
        if let Some(r) = o.params.iter().find(|p| p.direction == "return") {
            let t = self.type_text(r.type_ref.as_ref(), &r.type_name);
            if !t.is_empty() {
                out += &format!(": {t}");
            }
        }
        if o.is_abstract {
            out += " {abstract}";
        }
        if o.is_static {
            out += " {static}";
        }
        out
    }

    /// The class box text of a classifier.
    pub fn classifier_text(&self, e: &El) -> String {
        let mut stereos: Vec<&str> = Vec::new();
        let implied = match e.kind.as_str() {
            "Interface" => Some("interface"),
            "Enumeration" => Some("enumeration"),
            "DataType" => Some("dataType"),
            "PrimitiveType" => Some("primitive"),
            "Signal" => Some("signal"),
            "Artifact" => Some("artifact"),
            _ => None,
        };
        stereos.extend(implied);
        for s in &e.stereotypes {
            if !stereos.iter().any(|x| x.eq_ignore_ascii_case(s)) {
                stereos.push(s);
            }
        }
        let name = if is_instance(&e.kind) {
            instance_name(self, e)
        } else {
            e.name.clone()
        };
        let mut comps = Vec::new();
        if is_instance(&e.kind) {
            if !e.slots.is_empty() {
                comps.push(Some(e.slots.clone()));
            }
            return class_text(&stereos, &name, &comps);
        }
        if e.kind == "Enumeration" {
            comps.push(Some(e.literals.clone()));
        }
        let attrs: Vec<String> = e.attributes.iter().map(|a| self.attribute(a)).collect();
        let ops: Vec<String> = e.operations.iter().map(|o| self.operation(o)).collect();
        if e.kind != "Enumeration" || !attrs.is_empty() || !ops.is_empty() {
            comps.push(Some(attrs));
            comps.push(Some(ops));
        }
        class_text(&stereos, &name, &comps)
    }

    /// The text drawn for element `e` in a node of shape `shape`.
    fn node_text(&self, e: &El, shape: &str) -> String {
        if build::is_unlabelled(shape) {
            return String::new();
        }
        if shape.ends_with("_note") {
            return if e.doc.is_empty() {
                e.name.clone()
            } else {
                e.doc.clone()
            };
        }
        if uml_class_like(shape) {
            return self.classifier_text(e);
        }
        if shape == "uml_lifeline" {
            return instance_name(self, e);
        }
        let st = e.stereotypes.join(", ");
        build::with_stereotype(&st, &e.name)
    }
}

fn uml_class_like(shape: &str) -> bool {
    shape.starts_with("uml_class") && !shape.ends_with("_note")
        || matches!(
            shape,
            "uml_interface" | "uml_abstract_class" | "uml_enumeration"
        )
}

fn is_instance(kind: &str) -> bool {
    matches!(
        kind,
        "Object" | "InstanceSpecification" | "Instance" | "ClassifierRole" | "Lifeline"
    )
}

/// `name : Type` of an instance or lifeline.
fn instance_name(m: &Model, e: &El) -> String {
    let t = e
        .classifier
        .as_ref()
        .and_then(|c| m.get(c))
        .map(|c| c.name.clone())
        .unwrap_or_default();
    match (e.name.is_empty(), t.is_empty()) {
        (_, true) => e.name.clone(),
        (true, false) => format!(": {t}"),
        (false, false) => format!("{} : {t}", e.name),
    }
}

/// The Cardinal shape for model element `e` on a diagram of kind `kind`.
pub fn shape_for(kind: DiagramKind, e: &El) -> &'static str {
    let activity = kind == DiagramKind::Activity;
    let pick = |a: &'static str, s: &'static str| if activity { a } else { s };
    match e.kind.as_str() {
        "Class"
        | "AssociationClass"
        | "Signal"
        | "DataType"
        | "PrimitiveType"
        | "Artifact"
        | "Object"
        | "InstanceSpecification"
        | "Instance"
        | "Entity" => {
            if e.is_abstract {
                "uml_abstract_class"
            } else {
                "uml_class"
            }
        }
        "ClassifierRole" if kind == DiagramKind::Sequence => "uml_lifeline",
        "ClassifierRole" => "uml_class",
        "Interface" => "uml_interface",
        "Enumeration" => "uml_enumeration",
        "Package" | "Model" | "Subsystem" | "Profile" => "uml_package",
        "Component" => "free_component",
        "Node" | "Device" | "ExecutionEnvironment" | "NodeInstance" => "free_cube",
        "Actor" => "uml_actor",
        "UseCase" => "uml_use_case",
        "Lifeline" => "uml_lifeline",
        "Comment" => build::note_shape(kind),
        "CombinedFragment" | "InteractionUse" | "Interaction" => "uml_fragment",
        "State" | "SimpleState" | "CompositeState" | "SubmachineState" => {
            pick("activity_action", "uml_state")
        }
        "FinalState" => pick("activity_final", "uml_final_state"),
        "Pseudostate" => match e.sort.as_str() {
            "" | "initial" | "junction" => pick("activity_initial", "uml_initial_state"),
            "fork" | "join" => pick("activity_fork_join", "uml_fork_join"),
            "choice" | "branch" => pick("activity_decision", "uml_choice"),
            _ => "free_circle",
        },
        "InitialNode" => "activity_initial",
        "ActivityFinalNode" | "FlowFinalNode" => "activity_final",
        "DecisionNode" | "MergeNode" => "activity_decision",
        "ForkNode" | "JoinNode" => "activity_fork_join",
        "ActivityPartition" | "Partition" => "activity_lane",
        k if k.ends_with("Action")
            || k == "ActionState"
            || k == "CallState"
            || k == "SubactivityState" =>
        {
            "activity_action"
        }
        k if k.ends_with("Pin") || k.ends_with("ObjectNode") || k == "ObjectFlowState" => {
            "free_rectangle"
        }
        _ => match kind {
            DiagramKind::UseCase => "uml_use_case",
            DiagramKind::State => "uml_state",
            DiagramKind::Activity => "activity_action",
            _ => "uml_class",
        },
    }
}

/// The UML relation drawn for a relationship element.
fn relation_of(e: &El) -> Option<Relation> {
    Some(match e.kind.as_str() {
        "Generalization" => Relation::Generalization,
        "InterfaceRealization" | "Realization" | "ComponentRealization" | "Substitution" => {
            Relation::Realization
        }
        "Abstraction"
            if e.stereotypes
                .iter()
                .any(|s| s.eq_ignore_ascii_case("realize")) =>
        {
            Relation::Realization
        }
        "Dependency" | "Usage" | "Abstraction" | "Permission" => Relation::Dependency,
        "Include" => Relation::Include,
        "Extend" => Relation::Extend,
        "Transition" | "ControlFlow" | "ObjectFlow" | "InformationFlow" => Relation::Transition,
        "Message" => match e.sort.as_str() {
            "reply" => Relation::Reply,
            "asynchCall" | "asynchSignal" | "async" => Relation::AsyncMessage,
            _ => Relation::SyncMessage,
        },
        "Association" | "AssociationClass" | "Link" | "Connector" | "AssociationRole"
        | "CommunicationPath" => Relation::Association,
        _ => return None,
    })
}

/// Whether model elements of this kind are drawn as lines.
pub fn is_relation(kind: &str) -> bool {
    matches!(
        kind,
        "Generalization"
            | "InterfaceRealization"
            | "Realization"
            | "ComponentRealization"
            | "Substitution"
            | "Abstraction"
            | "Dependency"
            | "Usage"
            | "Permission"
            | "Include"
            | "Extend"
            | "Transition"
            | "ControlFlow"
            | "ObjectFlow"
            | "InformationFlow"
            | "Message"
            | "Association"
            | "Link"
            | "Connector"
            | "AssociationRole"
            | "CommunicationPath"
    )
}

/// Where a tool drew an element.
#[derive(Clone, Debug, Default)]
pub struct NodeView {
    /// The model element, if the view shows one.
    pub model: Option<String>,
    pub rect: Rect,
    /// Text of a view without a model element (free text, notes kept in the diagram).
    pub text: String,
    /// The shape to use instead of the one the model element suggests.
    pub shape: Option<&'static str>,
    pub fill: Option<Color>,
    pub border: Option<Color>,
    pub text_color: Option<Color>,
}

/// Where a tool drew a line.
#[derive(Clone, Debug, Default)]
pub struct EdgeView {
    pub model: Option<String>,
    /// Indexes into the node views; `None` leaves that end free.
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub points: Vec<Point>,
    pub color: Option<Color>,
    /// A note anchor or other line with no model element.
    pub dashed: bool,
    /// For a message with no model element: its sort (`synchCall`, `reply`...) and text.
    pub sort: Option<&'static str>,
    pub text: String,
}

/// Arrowhead and marker at association end `end`, the other end being `other`.
fn end_look(end: &End, other: &End) -> (bool, Marker) {
    let marker = match end.aggregation.as_str() {
        "shared" | "aggregate" => Marker::Diamond,
        "composite" => Marker::FilledDiamond,
        _ => Marker::None,
    };
    let nav = |e: &End| e.navigable == Some(true);
    (nav(end) && !nav(other) && marker == Marker::None, marker)
}

fn end_label(end: &End) -> String {
    let mut parts = Vec::new();
    if !end.name.is_empty() {
        parts.push(end.name.clone());
    }
    if !end.multiplicity.is_empty() {
        parts.push(end.multiplicity.clone());
    }
    parts.join(" ")
}

/// Transition text: `trigger [guard] / effect`.
fn transition_text(e: &El) -> String {
    let mut t = if e.trigger.is_empty() {
        e.name.clone()
    } else {
        e.trigger.clone()
    };
    if !e.guard.is_empty() {
        if !t.is_empty() {
            t.push(' ');
        }
        t += &format!("[{}]", e.guard.trim_matches(['[', ']']));
    }
    if !e.effect.is_empty() {
        t += &format!(" / {}", e.effect);
    }
    t
}

/// Draws a diagram from the views a tool stored for it.
pub fn draw(
    m: &Model,
    kind: DiagramKind,
    name: &str,
    nodes: &[NodeView],
    edges: &[EdgeView],
    warnings: &mut Vec<String>,
) -> Diagram {
    let mut d = Diagram::new(kind, name);
    let mut ids: Vec<Option<ElementId>> = vec![None; nodes.len()];
    let mut by_model: HashMap<&str, ElementId> = HashMap::new();
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    let shape_of = |v: &NodeView| -> Option<&'static str> {
        v.shape.or_else(|| {
            v.model
                .as_ref()
                .and_then(|id| m.get(id))
                .map(|e| shape_for(kind, e))
        })
    };
    // Containers first, so they are drawn behind what they hold; otherwise file order.
    order.sort_by_key(|&i| !shape_of(&nodes[i]).is_some_and(build::is_container));
    let mut grown = 1.0f32;
    for i in order {
        let v = &nodes[i];
        let el = v.model.as_ref().and_then(|id| m.get(id));
        let Some(shape) = shape_of(v).or(Some("free_text")) else {
            continue;
        };
        let text = match el {
            Some(e) => m.node_text(e, shape),
            None => v.text.clone(),
        };
        let ek = if shape == "free_text" {
            ElementKind::Text
        } else {
            ElementKind::Shape {
                shape: shape.into(),
            }
        };
        if matches!(ek, ElementKind::Text) && text.trim().is_empty() {
            continue;
        }
        let mut r = v.rect;
        if build::is_unlabelled(shape) && !shape.contains("fork_join") {
            let side = r.w.min(r.h).max(10.0);
            r = Rect::new(
                r.center().x - side / 2.0,
                r.center().y - side / 2.0,
                side,
                side,
            );
        }
        let id = d.add(ek, r, text);
        let e = d.get_mut(id).expect("just added");
        let before = e.bounds.h;
        build::fit(e);
        if uml_class_like(shape) && before > 0.0 {
            grown = grown.max((e.bounds.h / before).min(2.0));
        }
        if build::is_container(shape) {
            e.container = true;
        }
        e.style.fill = v.fill;
        e.style.border = v.border;
        e.style.text_color = v.text_color;
        if let Some(el) = el {
            e.extra.insert(keys::ID.into(), el.id.clone().into());
            e.extra
                .insert(keys::METACLASS.into(), el.kind.clone().into());
            if !el.doc.is_empty() && el.kind != "Comment" {
                e.notes = el.doc.clone();
            }
            by_model.entry(el.id.as_str()).or_insert(id);
        }
        ids[i] = Some(id);
    }
    let mut loose = 0;
    for v in edges {
        let synthetic = v.sort.map(|s| El {
            kind: "Message".into(),
            sort: s.into(),
            name: v.text.clone(),
            ..El::default()
        });
        let el = v
            .model
            .as_ref()
            .and_then(|id| m.get(id))
            .or(synthetic.as_ref());
        let mut from = v.from.and_then(|i| ids.get(i).copied().flatten());
        let mut to = v.to.and_then(|i| ids.get(i).copied().flatten());
        let mut points = v.points.clone();
        let lid = d.add(ElementKind::Line(Line::default()), Rect::default(), "");
        let mut e = Element::new(lid, ElementKind::Line(Line::default()), Rect::default(), "");
        let mut text = String::new();
        let model_of = |x: Option<ElementId>, d: &Diagram| -> Option<String> {
            x.and_then(|x| d.get(x))
                .and_then(|e| e.extra.get(keys::ID))
                .map(|v| v.to_string().trim_matches('"').to_string())
        };
        let rel = el.and_then(relation_of);
        if let Some(r) = rel {
            r.apply(&mut e);
            if let Some(st) = r.stereotype() {
                text = st.to_string();
            }
        }
        let mut line = e.line().cloned().unwrap_or_default();
        match el {
            None => {
                line.dashed = v.dashed;
                line.a.arrow = false;
                line.b.arrow = false;
            }
            Some(el) if !el.ends.is_empty() => {
                let (mut ea, mut eb) = (
                    el.ends[0].clone(),
                    el.ends.get(1).cloned().unwrap_or_default(),
                );
                let fm = model_of(from, &d);
                if fm.is_some() && eb.participant == fm && ea.participant != fm {
                    std::mem::swap(&mut ea, &mut eb);
                }
                let (aa, am) = end_look(&ea, &eb);
                let (ba, bm) = end_look(&eb, &ea);
                line.a.arrow = aa;
                line.a.marker = am;
                line.b.arrow = ba;
                line.b.marker = bm;
                line.dashed = false;
                line.open_arrow = true;
                line.a.label = end_label(&ea);
                line.b.label = end_label(&eb);
                text = el.name.clone();
            }
            Some(el) => {
                // Directed relations point from source to target, whichever way the tool stored the view.
                let fm = model_of(from, &d);
                let tm = model_of(to, &d);
                if el.source.is_some()
                    && fm.is_some()
                    && fm == el.target
                    && tm == el.source
                    && el.source != el.target
                {
                    std::mem::swap(&mut from, &mut to);
                    points.reverse();
                }
                match rel {
                    Some(Relation::Transition) => text = transition_text(el),
                    Some(Relation::SyncMessage | Relation::AsyncMessage | Relation::Reply) => {
                        text = el.name.clone();
                    }
                    Some(Relation::Include | Relation::Extend) => {}
                    _ => {
                        let st = el
                            .stereotypes
                            .iter()
                            .filter(|s| !s.eq_ignore_ascii_case("realize"))
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ");
                        text = match (st.is_empty(), el.name.is_empty()) {
                            (true, _) => el.name.clone(),
                            (false, true) => format!("«{st}»"),
                            (false, false) => format!("«{st}» {}", el.name),
                        };
                    }
                }
            }
        }
        line.a.element = from;
        line.b.element = to;
        line.smart = points.len() <= 2;
        line.points = points.clone();
        if from.is_none() || to.is_none() {
            loose += 1;
        }
        e.kind = ElementKind::Line(line);
        e.text = text;
        e.style.border = v.color;
        if let Some(el) = el.filter(|el| !el.id.is_empty()) {
            e.extra.insert(keys::ID.into(), el.id.clone().into());
            e.extra
                .insert(keys::METACLASS.into(), el.kind.clone().into());
        }
        if kind == DiagramKind::Sequence {
            if let Some(y) = points.first().map(|p| p.y) {
                uml::set_message_height(&mut e, y);
            }
        }
        *d.get_mut(lid).expect("just added") = e;
    }
    if loose > 0 {
        warnings.push(format!(
            "{name}: {loose} line(s) with an end Cardinal could not attach"
        ));
    }
    build::spread(&mut d, grown);
    d
}

/// Pages for a model with no stored diagrams: its classes, its use cases, and each interaction, state machine
/// and activity, laid out automatically.
pub fn auto_pages(m: &Model) -> Vec<Page> {
    let mut pages = Vec::new();
    let by_kind = |pred: &dyn Fn(&El) -> bool| -> Vec<&El> {
        m.order
            .iter()
            .filter_map(|id| m.get(id))
            .filter(|e| pred(e))
            .collect()
    };
    let classes = by_kind(&|e| {
        matches!(
            e.kind.as_str(),
            "Class"
                | "Interface"
                | "Enumeration"
                | "AssociationClass"
                | "Signal"
                | "Component"
                | "Node"
                | "Artifact"
                | "InstanceSpecification"
                | "Object"
        ) || (e.kind == "DataType" && !e.attributes.is_empty())
    });
    if !classes.is_empty() {
        pages.push(laid_out(m, DiagramKind::Class, "Classes", &classes));
    }
    let use_cases = by_kind(&|e| matches!(e.kind.as_str(), "Actor" | "UseCase"));
    if !use_cases.is_empty() {
        pages.push(laid_out(m, DiagramKind::UseCase, "Use cases", &use_cases));
    }
    for owner in m.order.iter().filter_map(|id| m.get(id)) {
        let (kind, members): (DiagramKind, Vec<&El>) = match owner.kind.as_str() {
            "StateMachine" => (
                DiagramKind::State,
                by_kind(&|e| {
                    matches!(
                        e.kind.as_str(),
                        "State" | "SimpleState" | "CompositeState" | "FinalState" | "Pseudostate"
                    ) && owned_by(m, e, &owner.id)
                }),
            ),
            "Activity" => (
                DiagramKind::Activity,
                by_kind(&|e| {
                    (e.kind.ends_with("Node") || e.kind.ends_with("Action"))
                        && owned_by(m, e, &owner.id)
                }),
            ),
            "Interaction" => {
                pages.push(sequence_page(m, owner));
                continue;
            }
            _ => continue,
        };
        if !members.is_empty() {
            pages.push(laid_out(m, kind, &owner.name, &members));
        }
    }
    pages
}

/// One page holding every element of `m` that is drawn as a node, laid out automatically: for text formats
/// where one diagram mixes classes, components, actors and use cases.
pub fn single_page(m: &Model, kind: DiagramKind, name: &str) -> Option<Page> {
    let members: Vec<&El> = m
        .order
        .iter()
        .filter_map(|id| m.get(id))
        .filter(|e| {
            !is_relation(&e.kind)
                && !matches!(
                    e.kind.as_str(),
                    "Comment" | "Interaction" | "StateMachine" | "Activity"
                )
        })
        .collect();
    (!members.is_empty()).then(|| laid_out(m, kind, name, &members))
}

/// Whether `e` is owned, directly or through regions, by `owner`.
fn owned_by(m: &Model, e: &El, owner: &str) -> bool {
    let mut at = e.owner.clone();
    for _ in 0..32 {
        match at {
            Some(ref o) if o == owner => return true,
            Some(ref o) => at = m.get(o).and_then(|x| x.owner.clone()),
            None => return false,
        }
    }
    false
}

/// The nodes `members` and the relations between them, placed by the layered layout.
fn laid_out(m: &Model, kind: DiagramKind, name: &str, members: &[&El]) -> Page {
    let index: HashMap<&str, usize> = members
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();
    let mut nodes: Vec<NodeView> = members
        .iter()
        .map(|e| {
            let shape = shape_for(kind, e);
            let text = m.node_text(e, shape);
            let (w, h) = match shape {
                s if uml_class_like(s) => {
                    let (w, h) = uml::class_size(&text);
                    (w.max(120.0), h)
                }
                "uml_actor" => (40.0, 70.0),
                "uml_use_case" => (
                    (e.name.chars().count() as f32 * 7.5 + 40.0).max(120.0),
                    50.0,
                ),
                s if build::is_unlabelled(s) => (24.0, 24.0),
                _ => (
                    (e.name.chars().count() as f32 * 7.5 + 30.0).max(100.0),
                    50.0,
                ),
            };
            NodeView {
                model: Some(e.id.clone()),
                rect: Rect::new(0.0, 0.0, w, h),
                ..NodeView::default()
            }
        })
        .collect();
    let mut edges = Vec::new();
    let mut graph = Vec::new();
    for e in m
        .order
        .iter()
        .filter_map(|id| m.get(id))
        .filter(|e| is_relation(&e.kind))
    {
        let (a, b) = if e.ends.len() >= 2 {
            (e.ends[0].participant.clone(), e.ends[1].participant.clone())
        } else {
            (e.source.clone(), e.target.clone())
        };
        let (Some(a), Some(b)) = (
            a.as_deref().and_then(|x| index.get(x)).copied(),
            b.as_deref().and_then(|x| index.get(x)).copied(),
        ) else {
            continue;
        };
        // Parents above children: generalizations and realizations point up.
        let up = matches!(
            e.kind.as_str(),
            "Generalization" | "InterfaceRealization" | "Realization"
        );
        graph.push(if up { (b, a) } else { (a, b) });
        edges.push(EdgeView {
            model: Some(e.id.clone()),
            from: Some(a),
            to: Some(b),
            ..EdgeView::default()
        });
    }
    let sizes: Vec<(f32, f32)> = nodes.iter().map(|n| (n.rect.w, n.rect.h)).collect();
    let pos = cardinal_layout::sugiyama::layout(
        &sizes,
        &graph,
        &cardinal_layout::sugiyama::Params {
            h_gap: 50.0,
            v_gap: 70.0,
            comp_gap: 60.0,
            align_top: true,
            horizontal: false,
        },
    );
    for (n, p) in nodes.iter_mut().zip(pos) {
        n.rect.x = p.x + 40.0;
        n.rect.y = p.y + 40.0;
    }
    let mut w = Vec::new();
    let diagram = draw(m, kind, name, &nodes, &edges, &mut w);
    Page {
        name: name.to_string(),
        diagram,
    }
}

/// An interaction as a sequence diagram: its lifelines side by side and its messages one under another.
fn sequence_page(m: &Model, inter: &El) -> Page {
    let lifelines: Vec<&El> = m
        .order
        .iter()
        .filter_map(|id| m.get(id))
        .filter(|e| {
            matches!(e.kind.as_str(), "Lifeline" | "ClassifierRole")
                && e.owner.as_deref() == Some(&inter.id)
        })
        .collect();
    let messages: Vec<&El> = m
        .order
        .iter()
        .filter_map(|id| m.get(id))
        .filter(|e| e.kind == "Message" && e.owner.as_deref() == Some(&inter.id))
        .collect();
    let index: HashMap<&str, usize> = lifelines
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();
    let height = 120.0 + messages.len() as f32 * 40.0;
    let nodes: Vec<NodeView> = lifelines
        .iter()
        .enumerate()
        .map(|(i, e)| NodeView {
            model: Some(e.id.clone()),
            rect: Rect::new(40.0 + i as f32 * 180.0, 40.0, 140.0, height),
            shape: Some("uml_lifeline"),
            ..NodeView::default()
        })
        .collect();
    let edges: Vec<EdgeView> = messages
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let y = 110.0 + i as f32 * 40.0;
            let from = e.source.as_deref().and_then(|s| index.get(s)).copied();
            let to = e.target.as_deref().and_then(|s| index.get(s)).copied();
            let x = |n: Option<usize>| n.map(|n| nodes[n].rect.center().x).unwrap_or(20.0);
            EdgeView {
                model: Some(e.id.clone()),
                from,
                to,
                points: vec![Point::new(x(from), y), Point::new(x(to), y)],
                ..EdgeView::default()
            }
        })
        .collect();
    let mut w = Vec::new();
    Page {
        name: inter.name.clone(),
        diagram: draw(
            m,
            DiagramKind::Sequence,
            &inter.name,
            &nodes,
            &edges,
            &mut w,
        ),
    }
}
