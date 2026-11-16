//! One Astah diagram (`UDiagramImp`) converted into a Cardinal [`Diagram`].
//!
//! Every presentation of the diagram becomes one element at Astah's position and size. Presentations
//! with an area (`location`, `width`, `height`) become shapes; presentations joining two others
//! (`servers` and a point list) become lines. The shape and the line look are chosen from the model element
//! the presentation shows, so a class becomes a class box, a generalization a line with a hollow triangle, a
//! transition an arrow labelled `event [guard] / effect`, an ER entity a table. Presentations Cardinal has no
//! notation for keep their geometry and label as a generic shape or line, and every element keeps the Astah
//! id, the metaclass names and the tagged values in [`Element::extra`], so nothing of the model is dropped.

use std::collections::HashMap;

use cardinal_core::uml::{self, Relation};
use cardinal_core::{
    Diagram, DiagramKind, Element, ElementId, ElementKind, Line, LineEnd, Marker, Point, Rect,
};
use cardinal_i18n::tr;
use cardinal_readers::javaser::{Handle, Obj};
use cardinal_uml::build::{self, is_unlabelled};

use crate::keys;
use crate::model::{self, definition, kind, list, multiplicity, name, stereotypes, text};

/// The Cardinal kind for an Astah diagram type such as `Class Diagram` or `Statechart Diagram`.
fn kind_of(astah_type: &str) -> DiagramKind {
    build::kind_from_name(astah_type).unwrap_or(DiagramKind::Free)
}

/// Simple class name without the `Imp` suffix Astah's implementation classes carry, such as `UClassifier`.
fn meta(object: Obj<'_>) -> &str {
    let text = object.simple_name();
    text.strip_suffix("Imp").unwrap_or(text)
}

/// Whether the concrete class name of `o` contains `part`, ignoring case.
///
/// Only the concrete class is searched: Astah's superclasses have names such as `UModelElementImp` and
/// `UNamespaceImp` that would match almost anything. Use [`Obj::is_a`] for exact superclass checks.
fn meta_has(object: Obj, part: &str) -> bool {
    object
        .simple_name()
        .to_ascii_lowercase()
        .contains(&part.to_ascii_lowercase())
}

/// Area of a presentation that has one: `location` is its top-left corner, in diagram units.
fn area(object: Obj) -> Option<Rect> {
    let at = model::point(object.obj_field("location")?)?;
    let w = object.f64_field("width")? as f32;
    let h = object.f64_field("height")? as f32;
    Some(Rect::new(at.x, at.y, w, h))
}

/// Presentations that have `servers` and points but are drawn as boxes or labels of their own.
const NOT_EDGES: [&str; 2] = ["AssociationClassPresentation", "MessageCLPresentation"];

/// Whether presentation `p` is a line between other presentations.
fn is_edge(object: Obj) -> bool {
    object.field("servers").is_some()
        && (object.field("points").is_some() || object.field("allPoints").is_some())
        && !NOT_EDGES.contains(&object.simple_name())
}

/// Presentations that are the frame of the diagram, a table cell or a grouping marker, which Cardinal draws
/// itself or has no notation for.
fn is_skipped(object: Obj) -> bool {
    let text = object.simple_name();
    text.contains("Frame")
        || text.contains("Cell")
        || text == "MMBoundaryPresentation"
        || text == "GeneralizationGroupPresentation"
        || text == "ContainmentGroupPresentation"
        || text == "UTableRowPresentation"
}

/// What a node presentation becomes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Node {
    Shape(&'static str),
    /// Plain text, such as a text box or a destruction mark.
    Text,
    /// A logical table, for an ER entity.
    Table,
}

impl Node {
    fn shape(self) -> Option<&'static str> {
        match self {
            Node::Shape(s) => Some(s),
            _ => None,
        }
    }
}

/// Whether classifier presentation `p` uses icon notation (`notationType` other than 0): an interface drawn as a
/// lollipop circle, or a stereotyped class drawn as its stereotype's icon. Actors keep the stick figure.
fn is_icon(object: Obj, m: Option<Obj>) -> bool {
    object.simple_name() == "ClassifierPresentation"
        && object.int_field("notationType").unwrap_or(0) != 0
        && m.is_some_and(|m| !has_stereotype(m, "actor"))
}

/// The name under an icon, as Astah writes it.
fn icon_label(diagram: &mut Diagram, icon: ElementId, m: Option<Obj>) {
    let Some(element_id) = m.and_then(|m| build::icon_label(diagram, icon, name(m))) else {
        return;
    };
    if let Some(element) = diagram.get_mut(element_id) {
        element
            .extra
            .insert(keys::PRESENTATION.into(), "IconLabel".into());
    }
}

/// The flowchart symbol of an action Astah stereotypes with one (its flowchart diagrams are activity diagrams
/// whose actions carry `document`, `database`, `data`... stereotypes).
fn flowchart_shape(object: Obj) -> Option<&'static str> {
    if !meta_has(object, "ActionState") {
        return None;
    }
    stereotypes(object)
        .iter()
        .find_map(|s| match s.to_ascii_lowercase().as_str() {
            "document" => Some("flow_document"),
            "documents" | "multi document" | "multidocument" => Some("flow_documents"),
            "database" | "stored data" => Some("free_cylinder"),
            "terminator" => Some("flow_terminator"),
            "decision" => Some("flow_decision"),
            "process" => Some("flow_process"),
            "connector" => Some("flow_connector"),
            _ => None,
        })
}

/// Whether `p` is a free drawing (rectangle, ellipse, polygon) rather than a model element.
fn is_drawing(object: Obj) -> bool {
    let text = object.simple_name();
    ["Rect", "Ellipse", "Oval", "Polygon"]
        .iter()
        .any(|k| text.contains(k))
}

/// What node presentation `p` is drawn as in a diagram of kind `kind`.
fn node_for(kind: DiagramKind, object: Obj, m: Option<Obj>) -> Node {
    let pres = object.simple_name();
    match pres {
        "EREntityPresentation" => return Node::Table,
        "ImagePresentation" => return Node::Shape(cardinal_core::shapes::IMAGE),
        "ActivationPresentation" => return Node::Shape("uml_activation"),
        "TerminationPresentation" | "TerminatePresentation" => return Node::Text,
        "InteractionUsePresentation" => return Node::Shape("uml_fragment"),
        "DeepHistoryPresentation"
        | "ShallowHistoryPresentation"
        | "EntryPointPresentation"
        | "ExitPointPresentation" => return Node::Shape("free_circle"),
        "JunctionPointPresentation" => {
            return Node::Shape(if kind == DiagramKind::Activity {
                "activity_initial"
            } else {
                "uml_initial_state"
            });
        }
        "ChoicePresentation" => return Node::Shape("uml_choice"),
        "MMTopicPresentation" => {
            let root = object
                .obj_field("diagram")
                .and_then(|d| d.obj_field("rootTopic"))
                .is_some_and(|r| r.handle == object.handle);
            return Node::Shape(if root { "mind_root" } else { "mind_topic" });
        }
        "ComponentPresentation" | "ComponentInstancePresentation" => {
            return Node::Shape("free_component");
        }
        "NodePresentation" | "NodeInstancePresentation" => return Node::Shape("free_cube"),
        "PortPresentation"
        | "PartPresentation"
        | "ObjectFlowStatePresentation"
        | "InputPinPresentation"
        | "OutputPinPresentation"
        | "ActivityParameterNodePresentation" => {
            return Node::Shape("free_rectangle");
        }
        // A role in a communication diagram is a box with `name : Type`, not a lifeline.
        "ObjectPresentation" => return Node::Shape("free_rectangle"),
        "AssociationClassPresentation" => return Node::Shape("uml_class"),
        _ => {}
    }
    if is_icon(object, m) {
        return Node::Shape("free_circle");
    }
    shape_for(kind, object, m).map_or(Node::Text, Node::Shape)
}

/// The shape a node presentation is drawn as from its model, or `None` for plain text.
fn shape_for(kind: DiagramKind, object: Obj, m: Option<Obj>) -> Option<&'static str> {
    let note = || build::note_shape(kind);
    let pres = object.simple_name().to_ascii_lowercase();
    if pres.contains("note") || m.is_some_and(|m| meta_has(m, "UComment")) {
        return Some(note());
    }
    let Some(object) = m else {
        if pres.contains("text") || pres.contains("label") {
            return None;
        }
        return Some(match pres.as_str() {
            s if s.contains("ellipse") || s.contains("oval") => "free_circle",
            s if s.contains("rect") => "free_rectangle",
            _ if kind == DiagramKind::Class => "uml_class",
            _ => "free_rectangle",
        });
    };
    let st: Vec<String> = stereotypes(object)
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let has_st = |s: &str| st.iter().any(|x| x == s);
    let activity = kind == DiagramKind::Activity;
    let pick = |a: &'static str, s: &'static str| if activity { a } else { s };
    if meta_has(object, "Pseudostate") {
        let text = model::kind(object, "kind").to_ascii_lowercase();
        return Some(match text.as_str() {
            "initial" => pick("activity_initial", "uml_initial_state"),
            "fork" | "join" => pick("activity_fork_join", "uml_fork_join"),
            "final" | "terminate" => pick("activity_final", "uml_final_state"),
            _ => pick("activity_decision", "uml_choice"),
        });
    }
    if meta_has(object, "FinalState")
        || meta_has(object, "ActivityFinal")
        || meta_has(object, "FlowFinal")
    {
        return Some(pick("activity_final", "uml_final_state"));
    }
    if meta_has(object, "InitialNode") {
        return Some(pick("activity_initial", "uml_initial_state"));
    }
    if meta_has(object, "DecisionNode") || meta_has(object, "MergeNode") {
        return Some(pick("activity_decision", "uml_choice"));
    }
    if meta_has(object, "ForkNode") || meta_has(object, "JoinNode") {
        return Some(pick("activity_fork_join", "uml_fork_join"));
    }
    if meta_has(object, "Partition") {
        return Some("activity_lane");
    }
    if let Some(text) = flowchart_shape(object) {
        return Some(text);
    }
    if meta_has(object, "ActionState")
        || meta_has(object, "Action")
        || (activity && meta_has(object, "State"))
    {
        return Some("activity_action");
    }
    if meta_has(object, "StateInvariant") || meta_has(object, "State") {
        return Some("uml_state");
    }
    if meta_has(object, "UseCase") {
        return Some("uml_use_case");
    }
    if meta_has(object, "Actor") || has_st("actor") {
        return Some("uml_actor");
    }
    if meta_has(object, "ClassifierRole")
        || meta_has(object, "Lifeline")
        || pres.contains("lifeline")
    {
        return Some("uml_lifeline");
    }
    if meta_has(object, "CombinedFragment")
        || meta_has(object, "InteractionUse")
        || meta_has(object, "Interaction")
    {
        return Some("uml_fragment");
    }
    if meta_has(object, "Subsystem") && kind == DiagramKind::UseCase {
        return Some("uml_system");
    }
    if meta_has(object, "Package")
        || object.simple_name() == "UModelImp"
        || meta_has(object, "Subsystem")
    {
        return Some("uml_package");
    }
    if kind == DiagramKind::UseCase && pres.contains("system") {
        return Some("uml_system");
    }
    if object.is_a("UClassifierImp")
        || [
            "Class",
            "Interface",
            "Component",
            "Node",
            "Instance",
            "Object",
            "Artifact",
        ]
        .iter()
        .any(|n| meta_has(object, n))
    {
        if has_st("interface") || meta_has(object, "Interface") {
            return Some("uml_interface");
        }
        if crate::class::is_enumeration(object) {
            return Some("uml_enumeration");
        }
        if object.bool_field("abst") == Some(true) {
            return Some("uml_abstract_class");
        }
        return Some(match kind {
            DiagramKind::UseCase => "uml_actor",
            DiagramKind::Sequence => "uml_lifeline",
            DiagramKind::State => "uml_state",
            DiagramKind::Activity => "activity_action",
            _ => "uml_class",
        });
    }
    Some(match kind {
        DiagramKind::Class => "uml_class",
        DiagramKind::UseCase => "uml_use_case",
        DiagramKind::Sequence => "uml_lifeline",
        DiagramKind::State => "uml_state",
        DiagramKind::Activity => "activity_action",
        DiagramKind::Flowchart => "flow_process",
        DiagramKind::MindMap => "mind_topic",
        DiagramKind::Dfd => "dfd_process",
        _ => "free_rectangle",
    })
}

/// `«a, b»\n` for the stereotypes of `m`, or empty.
fn stereotype_line(object: Obj) -> String {
    let s = stereotypes(object);
    if s.is_empty() {
        String::new()
    } else {
        format!("«{}»\n", s.join(", "))
    }
}

/// Name of the classifier a lifeline, instance or part stands for, for the `name : Type` form.
fn base_name(m: Obj<'_>) -> &str {
    ["base", "represents", "classifier", "classifiers", "type"]
        .iter()
        .find_map(|f| {
            let o = m.obj_field(f)?;
            let object = if o.class_name().starts_with("java.util.") {
                model::objs(o).into_iter().next()?
            } else {
                o
            };
            let text = name(object);
            (!text.is_empty()).then_some(text)
        })
        .unwrap_or("")
}

/// `name : Type`, `name` or `: Type`, as UML writes instances and roles.
fn instance_text(object: Obj) -> String {
    build::instance_text(name(object), base_name(object))
}

/// Whether `m` is an instance (an object, a node or component instance) rather than a classifier.
fn is_instance(object: Obj) -> bool {
    meta(object) == "UObject" || meta(object).ends_with("Instance")
}

/// An instance specification as a class box: `name : Type`, then one `attribute = value` line per slot.
fn object_text(m: Obj) -> String {
    let mut s = format!("{}{}", stereotype_line(m), instance_text(m));
    let slots: Vec<String> = list(m, "slots")
        .into_iter()
        .filter_map(|l| {
            let attr = ["attribute", "definingFeature", "feature"]
                .iter()
                .find_map(|f| l.obj_field(f))
                .map(name)?;
            let v = ["value", "valueExpression"]
                .iter()
                .find_map(|f| {
                    let object = l.obj_field(f)?;
                    let t = text(object, "body");
                    Some(if t.is_empty() { name(object) } else { t })
                })
                .unwrap_or("");
            Some(if v.is_empty() {
                attr.to_string()
            } else {
                format!("{attr} = {v}")
            })
        })
        .collect();
    if !slots.is_empty() {
        s.push_str(&format!(
            "
{}
{}",
            uml::SEPARATOR,
            slots.join(
                "
"
            )
        ));
    }
    s
}

/// The tab and guards of a combined fragment: the operator (`alt`, `loop`...) then one `[guard]` per operand.
fn fragment_text(p: Obj, object: Obj) -> String {
    let op = kind(object, "operator");
    let op = if op.is_empty() { "alt" } else { op };
    let mut lines = vec![op.to_string()];
    for g in list(p, "guardPresentations") {
        let text = g.str_field("label").unwrap_or("").trim();
        if !text.is_empty() {
            lines.push(if text.starts_with('[') {
                text.to_string()
            } else {
                format!("[{text}]")
            });
        }
    }
    lines.join("\n")
}

/// Text of a node presentation.
fn node_text(node: Node, object: Obj, m: Option<Obj>, diagram: Obj) -> String {
    if is_icon(object, m) {
        // The name goes under the icon, see [`icon_label`].
        return String::new();
    }
    let label = object.str_field("label").unwrap_or("");
    match object.simple_name() {
        "TerminationPresentation" | "TerminatePresentation" => return "X".into(),
        "DeepHistoryPresentation" => return "H*".into(),
        "ShallowHistoryPresentation" => return "H".into(),
        "ExitPointPresentation" => return "X".into(),
        "EntryPointPresentation" | "ImagePresentation" => return String::new(),
        "MMTopicPresentation" => {
            let t = object.str_field("text").unwrap_or(label);
            return t.to_string();
        }
        _ => {}
    }
    let Some(m) = m else {
        return label.to_string();
    };
    match node {
        Node::Table => return name(m).to_string(),
        Node::Shape(s) if is_unlabelled(s) => return String::new(),
        _ => {}
    }
    match node.shape() {
        Some(s) if s.ends_with("_note") => {
            let body = model::text(m, "body");
            if !body.is_empty() {
                return body.to_string();
            }
            let n = name(m);
            if n.is_empty() {
                label.to_string()
            } else {
                n.to_string()
            }
        }
        Some(s) if build::is_class_shape(s) && !is_instance(m) => {
            crate::class::text(m, object, diagram)
        }
        Some("uml_lifeline") => instance_text(m),
        Some("uml_class") if is_instance(m) => object_text(m),
        Some("uml_actor") => {
            let st: Vec<&str> = stereotypes(m)
                .into_iter()
                .filter(|s| !s.eq_ignore_ascii_case("actor"))
                .collect();
            let n = if name(m).is_empty() { label } else { name(m) };
            if st.is_empty() {
                n.to_string()
            } else {
                format!(
                    "«{}»
{n}",
                    st.join(", ")
                )
            }
        }
        Some("uml_fragment") if meta_has(m, "InteractionUse") => {
            let target = m
                .obj_field("refersTo")
                .map(name)
                .filter(|n| !n.is_empty())
                .unwrap_or(name(m));
            format!("ref\n{target}")
        }
        Some("uml_fragment") => fragment_text(object, m),
        _ if matches!(
            object.simple_name(),
            "ObjectPresentation"
                | "PartPresentation"
                | "NodeInstancePresentation"
                | "ComponentInstancePresentation"
                | "ObjectFlowStatePresentation"
        ) =>
        {
            format!("{}{}", stereotype_line(m), instance_text(m))
        }
        _ => {
            let n = name(m);
            let text = if n.is_empty() { label } else { n };
            if flowchart_shape(m).is_some() {
                // The shape says it already.
                return text.to_string();
            }
            format!("{}{text}", stereotype_line(m))
        }
    }
}

/// Copies explicitly chosen colors from the presentation's `styleMap`.
fn apply_style(element: &mut Element, object: Obj) {
    let style = |key: &str, defaults: &[&str]| {
        model::style(object, key).and_then(|c| build::color(c, defaults))
    };
    element.style.fill = style("fill.color", &build::ASTAH_DEFAULT_FILLS);
    element.style.text_color = style("font.color", &["#000000"]);
    element.style.border = style("line.color", &["#000000"]);
}

/// Records where an element came from and what the model says beyond its text.
fn annotate(element: &mut Element, object: Obj, m: Option<Obj>) {
    element
        .extra
        .insert(keys::PRESENTATION.into(), object.simple_name().into());
    if let Some(id) = object.str_field("id") {
        element
            .extra
            .insert(keys::PRESENTATION_ID.into(), id.into());
    }
    let Some(object) = m else { return };
    if let Some(id) = object.str_field("id") {
        element.extra.insert(keys::ID.into(), id.into());
    }
    element
        .extra
        .insert(keys::METACLASS.into(), meta(object).into());
    for (t, v) in model::tagged_values(object) {
        element.extra.insert(format!("{}{t}", keys::TAG), v.into());
    }
    let text = definition(object);
    if !text.is_empty() {
        element.notes = text.to_string();
    }
}

/// The model of presentation `p`, unless it is null.
fn model_of(object: Obj) -> Option<Obj> {
    object.obj_field("model")
}

/// Label of a transition or activity edge: `event [guard] / effect`, any part optional.
fn transition_label(m: Obj) -> String {
    let event = ["trigger", "event"]
        .iter()
        .find_map(|f| {
            let o = m.obj_field(f)?;
            let names: Vec<&str> = if o.class_name().starts_with("java.util.") {
                model::objs(o)
                    .into_iter()
                    .map(name)
                    .filter(|n| !n.is_empty())
                    .collect()
            } else {
                vec![name(o)]
            };
            let s = names.join(", ");
            (!s.is_empty()).then_some(s)
        })
        .unwrap_or_default();
    let guard = m
        .obj_field("guard")
        .map(|g| {
            let t = text(g, "expression");
            if t.is_empty() {
                text(g, "body").to_string()
            } else {
                t.to_string()
            }
        })
        .unwrap_or_default();
    let effect = ["effect", "action"]
        .iter()
        .find_map(|f| {
            let object = m.obj_field(f)?;
            let t = name(object);
            let t = if t.is_empty() {
                text(object, "script")
            } else {
                t
            };
            (!t.is_empty()).then(|| t.to_string())
        })
        .unwrap_or_default();
    let text = build::transition_text(&event, guard.trim(), &effect);
    if text.is_empty() {
        name(m).to_string()
    } else {
        text.trim().to_string()
    }
}

/// Whether `m` carries stereotype `s`, ignoring case.
fn has_stereotype(object: Obj, text: &str) -> bool {
    stereotypes(object)
        .iter()
        .any(|x| x.eq_ignore_ascii_case(text))
}

/// The relation a line presentation shows, from its model element and presentation class.
fn relation_of(kind: DiagramKind, p: Obj, m: Option<Obj>) -> Option<Relation> {
    let pres = p.simple_name().to_ascii_lowercase();
    let object = m?;
    Some(
        if meta_has(object, "Generalization") || meta_has(object, "SubtypeRelationship") {
            Relation::Generalization
        } else if meta_has(object, "Include") {
            Relation::Include
        } else if meta_has(object, "Extend") {
            Relation::Extend
        } else if meta_has(object, "Realization") || has_stereotype(object, "realize") {
            // Astah keeps interface realization as a usage or abstraction stereotyped «realize».
            Relation::Realization
        } else if meta_has(object, "Abstraction") {
            Relation::Realization
        } else if meta_has(object, "Dependency") || meta_has(object, "Usage") {
            Relation::Dependency
        } else if meta_has(object, "Message") || meta_has(object, "Stimulus") {
            let async_ = object
                .class_data()
                .iter()
                .flat_map(|cd| &cd.fields)
                .any(|(n, v)| {
                    n.to_ascii_lowercase().contains("async") && v.as_bool() == Some(true)
                })
                || kind_label_has(object, "asynch");
            let reply = object
                .class_data()
                .iter()
                .flat_map(|cd| &cd.fields)
                .any(|(n, v)| {
                    let text = n.to_ascii_lowercase();
                    (text.contains("return") || text.contains("reply")) && v.as_bool() == Some(true)
                })
                || kind_label_has(object, "reply")
                || pres.contains("return");
            if reply {
                Relation::Reply
            } else if async_ {
                Relation::AsyncMessage
            } else {
                Relation::SyncMessage
            }
        } else if meta_has(object, "Transition")
            || meta_has(object, "ControlFlow")
            || meta_has(object, "ObjectFlow")
            || meta_has(object, "Flow")
        {
            Relation::Transition
        } else if meta_has(object, "Association") {
            Relation::Association
        } else {
            return match kind {
                DiagramKind::State | DiagramKind::Activity | DiagramKind::Flowchart => {
                    Some(Relation::Transition)
                }
                _ => None,
            };
        },
    )
}

/// Whether any `label` of an enumeration-like field of `m` (such as a message sort) contains `part`.
fn kind_label_has(object: Obj, part: &str) -> bool {
    object
        .class_data()
        .iter()
        .flat_map(|cd| &cd.fields)
        .any(|(n, _)| model::kind(object, n).to_ascii_lowercase().contains(part))
}

/// Arrowhead and end marker of association end `end`, drawn at the end that touches its own classifier.
///
/// UML puts the aggregation diamond at the whole, which is the end whose `aggregation` is set, and the
/// navigability arrow at the end the association can be navigated to.
fn end_look(end: Obj, other: Obj) -> (bool, Marker) {
    let nav = |e: Obj| match e.str_field("navigableType") {
        Some(t) => t == "navigable",
        None => e.bool_field("navigable") == Some(true),
    };
    build::end_look(kind(end, "aggregation"), nav(end), nav(other))
}

/// The label drawn at an association end: the role name, then the multiplicity.
fn end_label(end: Obj, object: Obj, show_role: &str, show_mult: &str) -> String {
    let role = object.bool_field(show_role) != Some(false);
    let mult = object.bool_field(show_mult) != Some(false);
    build::end_label(
        model::visibility(end),
        if role { name(end) } else { "" },
        &if mult {
            multiplicity(end)
        } else {
            String::new()
        },
    )
}

/// The presentations a line joins: its `servers`, or for a mind map branch the parent topic and the topic
/// whose `edge` it is.
fn ends_of<'s>(p: Obj<'s>, branch_child: &HashMap<Handle, Obj<'s>>) -> [Option<Obj<'s>>; 2] {
    if p.simple_name() == "MMEdgePresentation" {
        return [
            p.obj_field("parentTopic"),
            branch_child.get(&p.handle).copied(),
        ];
    }
    let servers = list(p, "servers");
    [servers.first().copied(), servers.get(1).copied()]
}

/// Converts diagram `dg` of the stream.
pub fn convert(dg: Obj) -> (Diagram, Vec<String>) {
    let astah_type = dg.str_field("type").unwrap_or("");
    let kind = kind_of(astah_type);
    let mut d = Diagram::new(kind, name(dg));
    let mut warnings = Vec::new();
    d.extra.insert(keys::DIAGRAM_TYPE.into(), astah_type.into());
    if let Some(id) = dg.str_field("id") {
        d.extra.insert(keys::ID.into(), id.into());
    }
    let desc = definition(dg);
    if !desc.is_empty() {
        d.notes = desc.to_string();
    }
    let pres = list(dg, "presentation");
    let t = astah_type.to_ascii_lowercase();
    if t.contains("matrix") || t.contains("table") {
        warnings.push(tr!(
            "astah.warn.table_view",
            diagram = name(dg),
            kind = astah_type
        ));
    }
    let mut ids: HashMap<Handle, ElementId> = HashMap::new();
    let mut origin: HashMap<ElementId, Handle> = HashMap::new();
    let mut unknown: HashMap<String, usize> = HashMap::new();
    // Model element of each table, for foreign keys.
    let mut tables: HashMap<Handle, ElementId> = HashMap::new();
    let mut folded = Vec::new();
    let branch_child: HashMap<Handle, Obj> = pres
        .iter()
        .filter_map(|t| Some((t.obj_field("edge")?.handle, *t)))
        .filter(|(_, t)| t.simple_name() == "MMTopicPresentation")
        .collect();

    // Nodes, back to front: containers first, then by Astah depth (more negative is nearer the front).
    let mut nodes: Vec<(Obj, Rect)> = pres
        .iter()
        .copied()
        .filter(|p| !is_edge(*p) && !is_skipped(*p) && !is_label(*p))
        .filter(|p| p.simple_name() != "MessageCLPresentation")
        .filter_map(|p| Some((p, area(p)?)))
        .collect();
    let is_container = |n: Node| n.shape().is_some_and(build::is_container);
    // A rectangle or ellipse drawn around other nodes (a hand-drawn system boundary or group) goes behind them.
    let encloses = |r: Rect| {
        nodes.iter().any(|(_, o)| {
            *o != r
                && o.x >= r.x
                && o.y >= r.y
                && o.right() <= r.right()
                && o.bottom() <= r.bottom()
        })
    };
    let backdrops: std::collections::HashSet<Handle> = nodes
        .iter()
        .filter(|(p, r)| model_of(*p).is_none() && is_drawing(*p) && encloses(*r))
        .map(|(p, _)| p.handle)
        .collect();
    nodes.sort_by_key(|(p, _)| {
        (
            !(is_container(node_for(kind, *p, model_of(*p))) || backdrops.contains(&p.handle)),
            -p.int_field("depth").unwrap_or(0),
        )
    });
    for (p, mut bounds) in nodes {
        let m = model_of(p);
        if p.bool_field("visibility") == Some(false) {
            continue;
        }
        let mut node = node_for(kind, p, m);
        if backdrops.contains(&p.handle)
            && kind == DiagramKind::UseCase
            && p.simple_name().contains("Rect")
        {
            node = Node::Shape("uml_system");
        }
        let text = node_text(node, p, m, dg);
        let ek = match node {
            Node::Shape(id) => ElementKind::Shape {
                shape: id.to_string(),
            },
            Node::Text => ElementKind::Text,
            Node::Table => ElementKind::Table(m.map(crate::er::table).unwrap_or_default()),
        };
        if node == Node::Text && text.trim().is_empty() {
            continue;
        }
        if is_icon(p, m) {
            // Astah's height takes in the name under the icon, which is drawn as a separate label.
            bounds.h = bounds.w;
        }
        if let Some(len) = p.f64_field("lifelineLength") {
            bounds.h += len as f32;
        }
        if bounds.w <= 0.0 || bounds.h <= 0.0 {
            let (w, h) = node
                .shape()
                .and_then(cardinal_core::shapes::def)
                .map_or((80.0, 20.0), |d| d.size);
            bounds.w = bounds.w.max(w);
            bounds.h = bounds.h.max(h);
        }
        let id = d.add(ek, bounds, text);
        let Some(e) = d.get_mut(id) else { continue };
        // Boxes must fit their text; Astah's fonts differ, so they only grow.
        if uml::is_class_box(e) {
            let (w, h) = uml::class_size(&e.text);
            e.bounds.w = e.bounds.w.max(w);
            e.bounds.h = e.bounds.h.max(h);
        }
        if let ElementKind::Table(t) = &e.kind {
            // Rows take the height Cardinal needs; the width stays Astah's, since entities often sit edge to edge.
            let (_, h) = cardinal_core::convert::estimate_table_size(&e.text, &t.fields);
            e.bounds.h = e.bounds.h.max(h);
        }
        if node == Node::Text {
            build::fit_text(e);
        }
        if is_container(node) {
            e.container = true;
        }
        if p.simple_name() == "ImagePresentation" {
            e.picture = crate::picture::of(p);
        }
        if let Some(n) = p.str_field("note").filter(|n| !n.trim().is_empty()) {
            e.notes = n.to_string();
        }
        annotate(e, p, m);
        apply_style(e, p);
        let drawn = ["Rect", "Ellipse", "Oval", "Polygon", "Image", "Text"];
        if m.is_none()
            && !drawn.iter().any(|n| p.simple_name().contains(n))
            && node
                .shape()
                .is_some_and(|s| s.starts_with("free_") || s == "uml_class")
        {
            *unknown.entry(p.simple_name().to_string()).or_default() += 1;
        }
        if node == Node::Table {
            if let Some(m) = m {
                tables.entry(m.handle).or_insert(id);
            }
        }
        if p.bool_field("isFolded") == Some(true) {
            folded.push(id);
        }
        ids.insert(p.handle, id);
        origin.insert(id, p.handle);
        if is_icon(p, m) {
            icon_label(&mut d, id, m);
        }
    }
    let model_at = |id: Option<ElementId>| -> Option<Handle> {
        let handle = origin.get(&id?)?;
        dg.stream.obj(*handle).obj_field("model").map(|m| m.handle)
    };

    // Communication messages before the lines, so note anchors on them attach.
    for p in pres
        .iter()
        .filter(|p| p.simple_name() == "MessageCLPresentation")
    {
        if let Some(id) = communication_message(&mut d, *p) {
            ids.insert(p.handle, id);
        }
    }

    // Lines, after every node so their ends resolve; a line may end on another line (note anchors,
    // association classes), so lines are created in two passes.
    let edges: Vec<Obj> = pres
        .iter()
        .copied()
        .filter(|p| is_edge(*p) && p.bool_field("visibility") != Some(false))
        .collect();
    let mut line_ids = Vec::new();
    for p in &edges {
        let id = d.add(ElementKind::Line(Line::default()), Rect::default(), "");
        ids.insert(p.handle, id);
        line_ids.push((*p, id));
    }
    let mut relationships = Vec::new();
    for (p, id) in line_ids {
        let m = model_of(p);
        let [sa, sb] = ends_of(p, &branch_child);
        let mut pts = model::points(p, "points");
        if pts.len() < 2 {
            pts = model::points(p, "allPoints");
        }
        let end = |s: Option<Obj>| s.and_then(|o| ids.get(&o.handle)).copied();
        let mut line = Line {
            a: LineEnd {
                element: end(sa),
                ..LineEnd::default()
            },
            line_end: LineEnd {
                element: end(sb),
                ..LineEnd::default()
            },
            smart: pts.len() <= 2,
            points: pts.clone(),
            ..Line::default()
        };
        let mut text = String::new();
        let rel = relation_of(kind, p, m);
        let mut element = Element::new(id, ElementKind::Line(line.clone()), Rect::default(), "");
        let pres_name = p.simple_name().to_ascii_lowercase();
        if pres_name == "mmlinkpresentation" {
            // A link between two topics, apart from the tree: Astah draws it as a dashed arrow.
            line.dashed = true;
            line.line_end.arrow = true;
            text = p.str_field("label").unwrap_or("").to_string();
        } else if pres_name.contains("anchor") || m.is_some_and(|m| meta_has(m, "Comment")) {
            line.dashed = true;
            line.open_arrow = true;
        } else if let Some(relation) = rel {
            relation.apply(&mut element);
            if let Some(l) = element.line() {
                let pts = std::mem::take(&mut line.points);
                line = l.clone();
                line.points = pts;
            }
            if let Some(st) = relation.stereotype() {
                text = st.to_string();
            }
        }
        if let Some(object) = m {
            if meta_has(object, "ERRelationship") && !meta_has(object, "Subtype") {
                // Crow's feet: each end shows how many rows of the entity it touches take part.
                let conn = list(object, "connection");
                let end_of = |s: Option<Obj>| {
                    let entity = s.and_then(model_of)?.handle;
                    conn.iter()
                        .copied()
                        .find(|c| c.obj_field("type").map(|t| t.handle) == Some(entity))
                };
                if let (Some(ea), Some(eb)) = (end_of(sa), end_of(sb)) {
                    line.a.marker = build::crow(&multiplicity(ea));
                    line.line_end.marker = build::crow(&multiplicity(eb));
                }
                line.dashed = object.bool_field("isIdentifying") == Some(false);
                text = name(object).to_string();
                relationships.push((object, id));
            } else if meta_has(object, "Association") && !meta_has(object, "AssociationRole") {
                let conn = list(object, "connection");
                if conn.len() >= 2 {
                    // Match each end to the server showing its classifier, so the markers land on the right side.
                    let a_model = model_at(line.a.element);
                    let (ea, eb) = if a_model.is_some()
                        && conn[1].obj_field("type").map(|t| t.handle) == a_model
                        && conn[0].obj_field("type").map(|t| t.handle) != a_model
                    {
                        (conn[1], conn[0])
                    } else {
                        (conn[0], conn[1])
                    };
                    let (aa, am) = end_look(ea, eb);
                    let (ba, bm) = end_look(eb, ea);
                    line.a.arrow = aa;
                    line.a.marker = am;
                    line.line_end.arrow = ba;
                    line.line_end.marker = bm;
                    line.dashed = false;
                    line.open_arrow = true;
                    line.a.label = end_label(ea, p, "roleNameVisibility", "multiplicityVisibility");
                    line.line_end.label =
                        end_label(eb, p, "roleNameVisibility", "multiplicityVisibility");
                }
                text = name(object).to_string();
            } else if matches!(rel, Some(Relation::Transition)) {
                text = transition_label(object);
            } else if matches!(
                rel,
                Some(Relation::SyncMessage | Relation::AsyncMessage | Relation::Reply)
            ) {
                let n = name(object);
                let idx = object.str_field("index").unwrap_or("");
                text = if idx.is_empty() {
                    n.to_string()
                } else {
                    format!("{idx}: {n}")
                };
            } else if matches!(rel, Some(Relation::Include | Relation::Extend)) {
                // The stereotype is the text already.
            } else {
                let st: Vec<&str> = stereotypes(object)
                    .into_iter()
                    .filter(|s| {
                        !(rel == Some(Relation::Realization) && s.eq_ignore_ascii_case("realize"))
                    })
                    .collect();
                let n = name(object);
                text = match (st.is_empty(), n.is_empty()) {
                    (true, _) => n.to_string(),
                    (false, true) => format!("«{}»", st.join(", ")),
                    (false, false) => format!("«{}» {n}", st.join(", ")),
                };
            }
        }
        let free = sa.is_none() && sb.is_none();
        if !free && (line.a.element.is_none() || line.line_end.element.is_none()) {
            warnings.push(tr!(
                "astah.warn.loose_line",
                diagram = name(dg),
                line = p.str_field("id").unwrap_or("?")
            ));
        }
        element.kind = ElementKind::Line(line);
        element.text = text;
        annotate(&mut element, p, m);
        if let Some(color) =
            model::style(p, "line.color").and_then(|c| build::color(c, &["#000000"]))
        {
            element.style.border = Some(color);
        }
        if kind == DiagramKind::Sequence {
            if let Some(y) = pts.first().map(|p| p.y) {
                uml::set_message_height(&mut element, y);
            }
        }
        if let Some(slot) = d.get_mut(id) {
            *slot = element;
        }
    }

    for (rel, line) in relationships {
        if let Some((child, constraint)) = crate::er::foreign_key(rel, &tables, Some(line)) {
            let Some(id) = tables.get(&child) else {
                continue;
            };
            if constraint.references.is_none() {
                continue;
            }
            if let Some(ElementKind::Table(table)) = d.get_mut(*id).map(|e| &mut e.kind) {
                for f in &constraint.fields {
                    if let Some(field) = table.fields.get_mut(*f) {
                        field.foreign_key = true;
                    }
                }
                table.constraints.push(constraint);
            }
        }
    }
    for id in folded {
        cardinal_core::mind::set_collapsed(&mut d, id, true);
    }
    for (text, c) in unknown {
        warnings.push(tr!(
            "astah.warn.plain_shape",
            diagram = name(dg),
            count = c,
            presentation = text
        ));
    }
    (d, warnings)
}

/// A message of a communication diagram: its label, and a short arrow beside the link pointing from the
/// sender to the receiver. Returns the element notes attach to: the label, or the arrow when there is none.
fn communication_message(diagram: &mut Diagram, p: Obj) -> Option<ElementId> {
    let m = model_of(p);
    let label = p
        .obj_field("namePresentation")
        .and_then(|l| l.str_field("label"))
        .map(str::to_string)
        .or_else(|| {
            let object = m?;
            let idx = object.str_field("index").unwrap_or("");
            Some(if idx.is_empty() {
                name(object).to_string()
            } else {
                format!("{idx}: {}", name(object))
            })
        })
        .unwrap_or_default();
    let at = area(p)?;
    // Direction: from the end of the link that shows the sender to the other end.
    let link = list(p, "servers").into_iter().next();
    let dir = link.and_then(|l| {
        let ends = list(l, "servers");
        let (a, object) = (ends.first()?, ends.get(1)?);
        let center = |o: &Obj| area(*o).map(|r| r.center());
        let (ca, cb) = (center(a)?, center(object)?);
        let sender = m.and_then(|m| m.obj_field("sender")).map(|s| s.handle);
        let from_b = sender.is_some() && model_of(*object).map(|x| x.handle) == sender;
        let (from, to) = if from_b { (cb, ca) } else { (ca, cb) };
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let len = (dx * dx + dy * dy).sqrt();
        (len > 0.0).then(|| (dx / len, dy / len))
    });
    let point = at.center();
    let (dx, dy) = dir.unwrap_or((1.0, 0.0));
    let half = 16.0;
    let arrow = Line {
        line_end: LineEnd {
            arrow: true,
            ..LineEnd::default()
        },
        points: vec![
            Point::new(point.x - dx * half, point.y - dy * half),
            Point::new(point.x + dx * half, point.y + dy * half),
        ],
        open_arrow: m.is_some_and(|m| kind_label_has(m, "asynch")),
        ..Line::default()
    };
    let arrow_id = diagram.add(ElementKind::Line(arrow), Rect::default(), "");
    if let Some(e) = diagram.get_mut(arrow_id) {
        annotate(e, p, m);
    }
    if label.trim().is_empty() {
        return Some(arrow_id);
    }
    let lr = p
        .obj_field("namePresentation")
        .and_then(area)
        .filter(|r| r.w > 0.0)
        .unwrap_or(Rect::new(
            point.x + 6.0,
            point.y - 18.0,
            8.0 * label.chars().count() as f32,
            16.0,
        ));
    let element_id = diagram.add(ElementKind::Text, lr, label);
    if let Some(element) = diagram.get_mut(element_id) {
        build::fit_text(element);
        annotate(element, p, m);
        element.extra.remove(keys::ID);
    }
    Some(element_id)
}

/// Whether `p` is a label owned by another presentation (a role name, a multiplicity), which Cardinal draws itself.
fn is_label(object: Obj) -> bool {
    let text = object.simple_name();
    text == "LabelPresentation" || text == "QualifierBoxPresentation"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagram_types_map_to_kinds() {
        assert_eq!(kind_of("Class Diagram"), DiagramKind::Class);
        assert_eq!(kind_of("UseCase Diagram"), DiagramKind::UseCase);
        assert_eq!(kind_of("StateChart Diagram"), DiagramKind::State);
        assert_eq!(kind_of("Sequence Diagram"), DiagramKind::Sequence);
        assert_eq!(kind_of("Activity Diagram"), DiagramKind::Activity);
        assert_eq!(kind_of("Component Diagram"), DiagramKind::Class);
        assert_eq!(kind_of("MindMap"), DiagramKind::MindMap);
        assert_eq!(kind_of("ER Diagram"), DiagramKind::Logical);
        assert_eq!(kind_of("Requirement Diagram"), DiagramKind::Class);
        assert_eq!(kind_of("Requirement Table"), DiagramKind::Free);
        assert_eq!(kind_of("Matrix"), DiagramKind::Free);
    }
}
