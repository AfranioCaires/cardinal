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

/// Whether the concrete class name of `object` contains `part`, ignoring case.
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

/// Whether presentation `object` is a line between other presentations.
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
            Node::Shape(shape) => Some(shape),
            _ => None,
        }
    }
}

/// Whether classifier presentation `object` uses icon notation (`notationType` other than 0): an interface drawn as a
/// lollipop circle, or a stereotyped class drawn as its stereotype's icon. Actors keep the stick figure.
fn is_icon(object: Obj, model_element: Option<Obj>) -> bool {
    object.simple_name() == "ClassifierPresentation"
        && object.int_field("notationType").unwrap_or(0) != 0
        && model_element.is_some_and(|m| !has_stereotype(m, "actor"))
}

/// The name under an icon, as Astah writes it.
fn icon_label(diagram: &mut Diagram, icon: ElementId, model_element: Option<Obj>) {
    let Some(element_id) = model_element.and_then(|m| build::icon_label(diagram, icon, name(m)))
    else {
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

/// Whether `object` is a free drawing (rectangle, ellipse, polygon) rather than a model element.
fn is_drawing(object: Obj) -> bool {
    let text = object.simple_name();
    ["Rect", "Ellipse", "Oval", "Polygon"]
        .iter()
        .any(|k| text.contains(k))
}

/// What node presentation `object` is drawn as in a diagram of kind `kind`.
fn node_for(kind: DiagramKind, object: Obj, model_element: Option<Obj>) -> Node {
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
    if is_icon(object, model_element) {
        return Node::Shape("free_circle");
    }
    shape_for(kind, object, model_element).map_or(Node::Text, Node::Shape)
}

/// The shape a node presentation is drawn as from its model, or `None` for plain text.
fn shape_for(kind: DiagramKind, object: Obj, model_element: Option<Obj>) -> Option<&'static str> {
    let note = || build::note_shape(kind);
    let pres = object.simple_name().to_ascii_lowercase();
    if pres.contains("note") || model_element.is_some_and(|m| meta_has(m, "UComment")) {
        return Some(note());
    }
    let Some(object) = model_element else {
        if pres.contains("text") || pres.contains("label") {
            return None;
        }
        return Some(match pres.as_str() {
            class_name if class_name.contains("ellipse") || class_name.contains("oval") => {
                "free_circle"
            }
            class_name if class_name.contains("rect") => "free_rectangle",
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

/// `«a, b»\n` for the stereotypes of `object`, or empty.
fn stereotype_line(object: Obj) -> String {
    let names = stereotypes(object);
    if names.is_empty() {
        String::new()
    } else {
        format!("«{}»\n", names.join(", "))
    }
}

/// Name of the classifier a lifeline, instance or part stands for, for the `name : Type` form.
fn base_name(model_element: Obj<'_>) -> &str {
    ["base", "represents", "classifier", "classifiers", "type"]
        .iter()
        .find_map(|field| {
            let value = model_element.obj_field(field)?;
            let object = if value.class_name().starts_with("java.util.") {
                model::objs(value).into_iter().next()?
            } else {
                value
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

/// Whether `object` is an instance (an object, a node or component instance) rather than a classifier.
fn is_instance(object: Obj) -> bool {
    meta(object) == "UObject" || meta(object).ends_with("Instance")
}

/// An instance specification as a class box: `name : Type`, then one `attribute = value` line per slot.
fn object_text(model_element: Obj) -> String {
    let mut content = format!(
        "{}{}",
        stereotype_line(model_element),
        instance_text(model_element)
    );
    let slots: Vec<String> = list(model_element, "slots")
        .into_iter()
        .filter_map(|slot| {
            let attr = ["attribute", "definingFeature", "feature"]
                .iter()
                .find_map(|f| slot.obj_field(f))
                .map(name)?;
            let value = ["value", "valueExpression"]
                .iter()
                .find_map(|field| {
                    let object = slot.obj_field(field)?;
                    let body = text(object, "body");
                    Some(if body.is_empty() { name(object) } else { body })
                })
                .unwrap_or("");
            Some(if value.is_empty() {
                attr.to_string()
            } else {
                format!("{attr} = {value}")
            })
        })
        .collect();
    if !slots.is_empty() {
        content.push_str(&format!(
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
    content
}

/// The tab and guards of a combined fragment: the operator (`alt`, `loop`...) then one `[guard]` per operand.
fn fragment_text(presentation: Obj, object: Obj) -> String {
    let op = kind(object, "operator");
    let op = if op.is_empty() { "alt" } else { op };
    let mut lines = vec![op.to_string()];
    for guard in list(presentation, "guardPresentations") {
        let text = guard.str_field("label").unwrap_or("").trim();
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
fn node_text(node: Node, object: Obj, model_element: Option<Obj>, diagram: Obj) -> String {
    if is_icon(object, model_element) {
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
            let topic = object.str_field("text").unwrap_or(label);
            return topic.to_string();
        }
        _ => {}
    }
    let Some(model_element) = model_element else {
        return label.to_string();
    };
    match node {
        Node::Table => return name(model_element).to_string(),
        Node::Shape(shape) if is_unlabelled(shape) => return String::new(),
        _ => {}
    }
    match node.shape() {
        Some(shape) if shape.ends_with("_note") => {
            let body = model::text(model_element, "body");
            if !body.is_empty() {
                return body.to_string();
            }
            let model_name = name(model_element);
            if model_name.is_empty() {
                label.to_string()
            } else {
                model_name.to_string()
            }
        }
        Some(shape) if build::is_class_shape(shape) && !is_instance(model_element) => {
            crate::class::text(model_element, object, diagram)
        }
        Some("uml_lifeline") => instance_text(model_element),
        Some("uml_class") if is_instance(model_element) => object_text(model_element),
        Some("uml_actor") => {
            let st: Vec<&str> = stereotypes(model_element)
                .into_iter()
                .filter(|s| !s.eq_ignore_ascii_case("actor"))
                .collect();
            let model_name = if name(model_element).is_empty() {
                label
            } else {
                name(model_element)
            };
            if st.is_empty() {
                model_name.to_string()
            } else {
                format!(
                    "«{}»
{model_name}",
                    st.join(", ")
                )
            }
        }
        Some("uml_fragment") if meta_has(model_element, "InteractionUse") => {
            let target = model_element
                .obj_field("refersTo")
                .map(name)
                .filter(|n| !n.is_empty())
                .unwrap_or(name(model_element));
            format!("ref\n{target}")
        }
        Some("uml_fragment") => fragment_text(object, model_element),
        _ if matches!(
            object.simple_name(),
            "ObjectPresentation"
                | "PartPresentation"
                | "NodeInstancePresentation"
                | "ComponentInstancePresentation"
                | "ObjectFlowStatePresentation"
        ) =>
        {
            format!(
                "{}{}",
                stereotype_line(model_element),
                instance_text(model_element)
            )
        }
        _ => {
            let model_name = name(model_element);
            let text = if model_name.is_empty() {
                label
            } else {
                model_name
            };
            if flowchart_shape(model_element).is_some() {
                // The shape says it already.
                return text.to_string();
            }
            format!("{}{text}", stereotype_line(model_element))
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
fn annotate(element: &mut Element, object: Obj, model_element: Option<Obj>) {
    element
        .extra
        .insert(keys::PRESENTATION.into(), object.simple_name().into());
    if let Some(id) = object.str_field("id") {
        element
            .extra
            .insert(keys::PRESENTATION_ID.into(), id.into());
    }
    let Some(object) = model_element else { return };
    if let Some(id) = object.str_field("id") {
        element.extra.insert(keys::ID.into(), id.into());
    }
    element
        .extra
        .insert(keys::METACLASS.into(), meta(object).into());
    for (tag, value) in model::tagged_values(object) {
        element
            .extra
            .insert(format!("{}{tag}", keys::TAG), value.into());
    }
    let text = definition(object);
    if !text.is_empty() {
        element.notes = text.to_string();
    }
}

/// The model of presentation `object`, unless it is null.
fn model_of(object: Obj) -> Option<Obj> {
    object.obj_field("model")
}

/// Label of a transition or activity edge: `event [guard] / effect`, any part optional.
fn transition_label(model_element: Obj) -> String {
    let event = ["trigger", "event"]
        .iter()
        .find_map(|field| {
            let value = model_element.obj_field(field)?;
            let names: Vec<&str> = if value.class_name().starts_with("java.util.") {
                model::objs(value)
                    .into_iter()
                    .map(name)
                    .filter(|n| !n.is_empty())
                    .collect()
            } else {
                vec![name(value)]
            };
            let joined = names.join(", ");
            (!joined.is_empty()).then_some(joined)
        })
        .unwrap_or_default();
    let guard = model_element
        .obj_field("guard")
        .map(|guard| {
            let expression = text(guard, "expression");
            if expression.is_empty() {
                text(guard, "body").to_string()
            } else {
                expression.to_string()
            }
        })
        .unwrap_or_default();
    let effect = ["effect", "action"]
        .iter()
        .find_map(|field| {
            let object = model_element.obj_field(field)?;
            let effect = name(object);
            let effect = if effect.is_empty() {
                text(object, "script")
            } else {
                effect
            };
            (!effect.is_empty()).then(|| effect.to_string())
        })
        .unwrap_or_default();
    let text = build::transition_text(&event, guard.trim(), &effect);
    if text.is_empty() {
        name(model_element).to_string()
    } else {
        text.trim().to_string()
    }
}

/// Whether `object` carries stereotype `text`, ignoring case.
fn has_stereotype(object: Obj, text: &str) -> bool {
    stereotypes(object)
        .iter()
        .any(|x| x.eq_ignore_ascii_case(text))
}

/// The relation a line presentation shows, from its model element and presentation class.
fn relation_of(
    kind: DiagramKind,
    presentation: Obj,
    model_element: Option<Obj>,
) -> Option<Relation> {
    let pres = presentation.simple_name().to_ascii_lowercase();
    let object = model_element?;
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
            let reply =
                object
                    .class_data()
                    .iter()
                    .flat_map(|cd| &cd.fields)
                    .any(|(field_name, value)| {
                        let text = field_name.to_ascii_lowercase();
                        (text.contains("return") || text.contains("reply"))
                            && value.as_bool() == Some(true)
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

/// Whether any `label` of an enumeration-like field of `object` (such as a message sort) contains `part`.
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
    let nav = |association_end: Obj| match association_end.str_field("navigableType") {
        Some(navigable_type) => navigable_type == "navigable",
        None => association_end.bool_field("navigable") == Some(true),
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
fn ends_of<'s>(
    presentation: Obj<'s>,
    branch_child: &HashMap<Handle, Obj<'s>>,
) -> [Option<Obj<'s>>; 2] {
    if presentation.simple_name() == "MMEdgePresentation" {
        return [
            presentation.obj_field("parentTopic"),
            branch_child.get(&presentation.handle).copied(),
        ];
    }
    let servers = list(presentation, "servers");
    [servers.first().copied(), servers.get(1).copied()]
}

/// Converts diagram `dg` of the stream.
pub fn convert(dg: Obj) -> (Diagram, Vec<String>) {
    let astah_type = dg.str_field("type").unwrap_or("");
    let kind = kind_of(astah_type);
    let mut diagram = Diagram::new(kind, name(dg));
    let mut warnings = Vec::new();
    diagram
        .extra
        .insert(keys::DIAGRAM_TYPE.into(), astah_type.into());
    if let Some(id) = dg.str_field("id") {
        diagram.extra.insert(keys::ID.into(), id.into());
    }
    let desc = definition(dg);
    if !desc.is_empty() {
        diagram.notes = desc.to_string();
    }
    let pres = list(dg, "presentation");
    let type_name = astah_type.to_ascii_lowercase();
    if type_name.contains("matrix") || type_name.contains("table") {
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
    for (presentation, mut bounds) in nodes {
        let model_element = model_of(presentation);
        if presentation.bool_field("visibility") == Some(false) {
            continue;
        }
        let mut node = node_for(kind, presentation, model_element);
        if backdrops.contains(&presentation.handle)
            && kind == DiagramKind::UseCase
            && presentation.simple_name().contains("Rect")
        {
            node = Node::Shape("uml_system");
        }
        let text = node_text(node, presentation, model_element, dg);
        let ek = match node {
            Node::Shape(id) => ElementKind::Shape {
                shape: id.to_string(),
            },
            Node::Text => ElementKind::Text,
            Node::Table => {
                ElementKind::Table(model_element.map(crate::er::table).unwrap_or_default())
            }
        };
        if node == Node::Text && text.trim().is_empty() {
            continue;
        }
        if is_icon(presentation, model_element) {
            // Astah's height takes in the name under the icon, which is drawn as a separate label.
            bounds.h = bounds.w;
        }
        if let Some(len) = presentation.f64_field("lifelineLength") {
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
        let id = diagram.add(ek, bounds, text);
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        // Boxes must fit their text; Astah's fonts differ, so they only grow.
        if uml::is_class_box(element) {
            let (w, h) = uml::class_size(&element.text);
            element.bounds.w = element.bounds.w.max(w);
            element.bounds.h = element.bounds.h.max(h);
        }
        if let ElementKind::Table(table) = &element.kind {
            // Rows take the height Cardinal needs; the width stays Astah's, since entities often sit edge to edge.
            let (_, h) = cardinal_core::convert::estimate_table_size(&element.text, &table.fields);
            element.bounds.h = element.bounds.h.max(h);
        }
        if node == Node::Text {
            build::fit_text(element);
        }
        if is_container(node) {
            element.container = true;
        }
        if presentation.simple_name() == "ImagePresentation" {
            element.picture = crate::picture::of(presentation);
        }
        if let Some(note) = presentation
            .str_field("note")
            .filter(|n| !n.trim().is_empty())
        {
            element.notes = note.to_string();
        }
        annotate(element, presentation, model_element);
        apply_style(element, presentation);
        let drawn = ["Rect", "Ellipse", "Oval", "Polygon", "Image", "Text"];
        if model_element.is_none()
            && !drawn.iter().any(|n| presentation.simple_name().contains(n))
            && node
                .shape()
                .is_some_and(|s| s.starts_with("free_") || s == "uml_class")
        {
            *unknown
                .entry(presentation.simple_name().to_string())
                .or_default() += 1;
        }
        if node == Node::Table {
            if let Some(model_element) = model_element {
                tables.entry(model_element.handle).or_insert(id);
            }
        }
        if presentation.bool_field("isFolded") == Some(true) {
            folded.push(id);
        }
        ids.insert(presentation.handle, id);
        origin.insert(id, presentation.handle);
        if is_icon(presentation, model_element) {
            icon_label(&mut diagram, id, model_element);
        }
    }
    let model_at = |id: Option<ElementId>| -> Option<Handle> {
        let handle = origin.get(&id?)?;
        dg.stream.obj(*handle).obj_field("model").map(|m| m.handle)
    };

    // Communication messages before the lines, so note anchors on them attach.
    for presentation in pres
        .iter()
        .filter(|p| p.simple_name() == "MessageCLPresentation")
    {
        if let Some(id) = communication_message(&mut diagram, *presentation) {
            ids.insert(presentation.handle, id);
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
    for edge in &edges {
        let id = diagram.add(ElementKind::Line(Line::default()), Rect::default(), "");
        ids.insert(edge.handle, id);
        line_ids.push((*edge, id));
    }
    let mut relationships = Vec::new();
    for (presentation, id) in line_ids {
        let model_element = model_of(presentation);
        let [sa, sb] = ends_of(presentation, &branch_child);
        let mut pts = model::points(presentation, "points");
        if pts.len() < 2 {
            pts = model::points(presentation, "allPoints");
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
        let rel = relation_of(kind, presentation, model_element);
        let mut element = Element::new(id, ElementKind::Line(line.clone()), Rect::default(), "");
        let pres_name = presentation.simple_name().to_ascii_lowercase();
        if pres_name == "mmlinkpresentation" {
            // A link between two topics, apart from the tree: Astah draws it as a dashed arrow.
            line.dashed = true;
            line.line_end.arrow = true;
            text = presentation.str_field("label").unwrap_or("").to_string();
        } else if pres_name.contains("anchor")
            || model_element.is_some_and(|m| meta_has(m, "Comment"))
        {
            line.dashed = true;
            line.open_arrow = true;
        } else if let Some(relation) = rel {
            relation.apply(&mut element);
            if let Some(relation_line) = element.line() {
                let pts = std::mem::take(&mut line.points);
                line = relation_line.clone();
                line.points = pts;
            }
            if let Some(st) = relation.stereotype() {
                text = st.to_string();
            }
        }
        if let Some(object) = model_element {
            if meta_has(object, "ERRelationship") && !meta_has(object, "Subtype") {
                // Crow's feet: each end shows how many rows of the entity it touches take part.
                let conn = list(object, "connection");
                let end_of = |server: Option<Obj>| {
                    let entity = server.and_then(model_of)?.handle;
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
                    line.a.label = end_label(
                        ea,
                        presentation,
                        "roleNameVisibility",
                        "multiplicityVisibility",
                    );
                    line.line_end.label = end_label(
                        eb,
                        presentation,
                        "roleNameVisibility",
                        "multiplicityVisibility",
                    );
                }
                text = name(object).to_string();
            } else if matches!(rel, Some(Relation::Transition)) {
                text = transition_label(object);
            } else if matches!(
                rel,
                Some(Relation::SyncMessage | Relation::AsyncMessage | Relation::Reply)
            ) {
                let message_name = name(object);
                let idx = object.str_field("index").unwrap_or("");
                text = if idx.is_empty() {
                    message_name.to_string()
                } else {
                    format!("{idx}: {message_name}")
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
                let line_name = name(object);
                text = match (st.is_empty(), line_name.is_empty()) {
                    (true, _) => line_name.to_string(),
                    (false, true) => format!("«{}»", st.join(", ")),
                    (false, false) => format!("«{}» {line_name}", st.join(", ")),
                };
            }
        }
        let free = sa.is_none() && sb.is_none();
        if !free && (line.a.element.is_none() || line.line_end.element.is_none()) {
            warnings.push(tr!(
                "astah.warn.loose_line",
                diagram = name(dg),
                line = presentation.str_field("id").unwrap_or("?")
            ));
        }
        element.kind = ElementKind::Line(line);
        element.text = text;
        annotate(&mut element, presentation, model_element);
        if let Some(color) =
            model::style(presentation, "line.color").and_then(|c| build::color(c, &["#000000"]))
        {
            element.style.border = Some(color);
        }
        if kind == DiagramKind::Sequence {
            if let Some(y) = pts.first().map(|p| p.y) {
                uml::set_message_height(&mut element, y);
            }
        }
        if let Some(slot) = diagram.get_mut(id) {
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
            if let Some(ElementKind::Table(table)) = diagram.get_mut(*id).map(|e| &mut e.kind) {
                for field_index in &constraint.fields {
                    if let Some(field) = table.fields.get_mut(*field_index) {
                        field.foreign_key = true;
                    }
                }
                table.constraints.push(constraint);
            }
        }
    }
    for id in folded {
        cardinal_core::mind::set_collapsed(&mut diagram, id, true);
    }
    for (text, count) in unknown {
        warnings.push(tr!(
            "astah.warn.plain_shape",
            diagram = name(dg),
            count = count,
            presentation = text
        ));
    }
    (diagram, warnings)
}

/// A message of a communication diagram: its label, and a short arrow beside the link pointing from the
/// sender to the receiver. Returns the element notes attach to: the label, or the arrow when there is none.
fn communication_message(diagram: &mut Diagram, presentation: Obj) -> Option<ElementId> {
    let model_element = model_of(presentation);
    let label = presentation
        .obj_field("namePresentation")
        .and_then(|l| l.str_field("label"))
        .map(str::to_string)
        .or_else(|| {
            let object = model_element?;
            let idx = object.str_field("index").unwrap_or("");
            Some(if idx.is_empty() {
                name(object).to_string()
            } else {
                format!("{idx}: {}", name(object))
            })
        })
        .unwrap_or_default();
    let at = area(presentation)?;
    // Direction: from the end of the link that shows the sender to the other end.
    let link = list(presentation, "servers").into_iter().next();
    let dir = link.and_then(|link_presentation| {
        let ends = list(link_presentation, "servers");
        let (first, second) = (ends.first()?, ends.get(1)?);
        let center = |o: &Obj| area(*o).map(|r| r.center());
        let (ca, cb) = (center(first)?, center(second)?);
        let sender = model_element
            .and_then(|m| m.obj_field("sender"))
            .map(|s| s.handle);
        let from_b = sender.is_some() && model_of(*second).map(|x| x.handle) == sender;
        let (from, to) = if from_b { (cb, ca) } else { (ca, cb) };
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let len = (dx * dx + dy * dy).sqrt();
        (len > 0.0).then_some((dx / len, dy / len))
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
        open_arrow: model_element.is_some_and(|m| kind_label_has(m, "asynch")),
        ..Line::default()
    };
    let arrow_id = diagram.add(ElementKind::Line(arrow), Rect::default(), "");
    if let Some(element) = diagram.get_mut(arrow_id) {
        annotate(element, presentation, model_element);
    }
    if label.trim().is_empty() {
        return Some(arrow_id);
    }
    let lr = presentation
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
        annotate(element, presentation, model_element);
        element.extra.remove(keys::ID);
    }
    Some(element_id)
}

/// Whether `object` is a label owned by another presentation (a role name, a multiplicity), which Cardinal draws
/// itself.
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
