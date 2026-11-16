//! StarUML projects (`.mdj`).
//!
//! An `.mdj` file is the JSON of the whole project tree. Model elements (`UMLClass`, `UMLAssociation`,
//! `ERDEntity`...) and diagrams (`UMLClassDiagram`...) are objects with a `_type` and an `_id`; references
//! between them are `{"$ref": id}`. A diagram's `ownedViews` are the views drawn on it: node views carry
//! `left`, `top`, `width` and `height`, edge views `tail` and `head` (the views they join, tail first) and
//! `points` as `x:y;x:y`. Views point to their element through `model`. Labels and compartments are
//! sub-views, which Cardinal rebuilds from the model instead.
//!
//! StarUML leaves out every property that has its default value: visibility `public`, aggregation `none`,
//! message sort `synchCall`, pseudostate kind `initial`, colors and so on.

use std::collections::HashMap;

use cardinal_core::uml::{self, Relation};
use cardinal_core::{
    Constraint, ConstraintKind, Diagram, DiagramKind, Element, ElementId, ElementKind, Field, Line,
    Marker, Point, Rect, Table,
};
use cardinal_i18n::tr;
use serde_json::Value;

use crate::build::{self, class_text, crow, visibility, with_stereotype};
use crate::{keys, Error, Import, Page};

/// Whether `bytes` is a StarUML project: JSON whose root is a `Project`.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = cardinal_readers::text::head(bytes, 400);
    let text = head.trim_start_matches('\u{feff}').trim_start();
    text.starts_with('{') && head.contains("\"_type\"") && head.contains("\"Project\"")
}

/// Reads a StarUML project: one page per diagram.
pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let mut warnings = Vec::new();
    let text = String::from_utf8_lossy(bytes);
    if matches!(text, std::borrow::Cow::Owned(_)) {
        warnings.push(tr!("uml.warn.invalid_utf8").to_string());
    }
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let mut doc = Doc {
        by_id: HashMap::new(),
    };
    let mut diagrams = Vec::new();
    index(&root, &mut doc.by_id, &mut diagrams);
    let pages = diagrams
        .into_iter()
        .map(|dg| {
            let diagram = convert(&doc, dg, &mut warnings);
            Page {
                name: s(dg, "name").to_string(),
                diagram,
            }
        })
        .collect();
    Import::of(pages, warnings)
}

struct Doc<'a> {
    by_id: HashMap<&'a str, &'a Value>,
}

impl<'a> Doc<'a> {
    /// The object a value stands for: the target of a `{"$ref": id}`, or the value itself when it is an object.
    fn resolve(&self, value: &'a Value) -> Option<&'a Value> {
        match value.get("$ref").and_then(Value::as_str) {
            Some(id) => self.by_id.get(id).copied(),
            None => value.is_object().then_some(value),
        }
    }

    /// The object in field `text` of `value`, following a reference.
    fn get(&self, value: &'a Value, text: &str) -> Option<&'a Value> {
        self.resolve(value.get(text)?)
    }

    /// The objects in array field `text` of `value`, following references.
    fn list(&self, value: &'a Value, text: &str) -> Vec<&'a Value> {
        value
            .get(text)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| self.resolve(v)).collect())
            .unwrap_or_default()
    }
}

/// Records every object with an `_id`, and every diagram in document order.
fn index<'a>(
    value: &'a Value,
    by_id: &mut HashMap<&'a str, &'a Value>,
    diagrams: &mut Vec<&'a Value>,
) {
    match value {
        Value::Object(map) => {
            if let Some(id) = map.get("_id").and_then(Value::as_str) {
                by_id.insert(id, value);
            }
            if ty(value).ends_with("Diagram") && map.get("ownedViews").is_some() {
                diagrams.push(value);
            }
            for child in map.values() {
                index(child, by_id, diagrams);
            }
        }
        Value::Array(items) => items.iter().for_each(|x| index(x, by_id, diagrams)),
        _ => {}
    }
}

fn s<'a>(value: &'a Value, text: &str) -> &'a str {
    value.get(text).and_then(Value::as_str).unwrap_or("")
}

fn ty(value: &Value) -> &str {
    s(value, "_type")
}

fn num(value: &Value, text: &str) -> Option<f32> {
    value.get(text).and_then(Value::as_f64).map(|v| v as f32)
}

fn flag(value: &Value, text: &str) -> Option<bool> {
    value.get(text).and_then(Value::as_bool)
}

/// The text of a field that holds either a string or a reference to a named element (types, stereotypes).
fn named(doc: &Doc, value: &Value, text: &str) -> String {
    match value.get(text) {
        Some(Value::String(string)) => string.clone(),
        Some(other) => doc
            .resolve(other)
            .map(|x| s(x, "name").to_string())
            .unwrap_or_default(),
        None => String::new(),
    }
}

fn kind_of(diagram_type: &str) -> DiagramKind {
    if ["UML", "ERD", "DFD", "FC"]
        .iter()
        .any(|p| diagram_type.starts_with(p))
    {
        build::kind_from_name(diagram_type).unwrap_or(DiagramKind::Class)
    } else {
        DiagramKind::Free
    }
}

/// `left`, `top`, `width`, `height` of a node view.
fn area(value: &Value) -> Option<Rect> {
    Some(Rect::new(
        num(value, "left")?,
        num(value, "top")?,
        num(value, "width")?,
        num(value, "height")?,
    ))
}

/// The points of an edge view, from `x:y;x:y`.
fn points(value: &Value) -> Vec<Point> {
    s(value, "points")
        .split(';')
        .filter_map(|p| {
            let (x, text) = p.split_once(':')?;
            Some(Point::new(
                x.trim().parse().ok()?,
                text.trim().parse().ok()?,
            ))
        })
        .collect()
}

fn is_edge(value: &Value) -> bool {
    value.get("head").is_some() && value.get("tail").is_some()
}

/// Views that are parts of another view or the diagram frame.
fn is_part(text: &str) -> bool {
    text.ends_with("LabelView")
        || text.ends_with("CompartmentView")
        || text == "UMLFrameView"
        || text == "UMLLinePartView"
        || text.ends_with("AttributeView")
        || text.ends_with("OperationView")
        || text.ends_with("LiteralView")
        || text.ends_with("ColumnView")
}

/// What a node view becomes.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Node {
    Shape(&'static str),
    Text,
    Table,
    /// An interface drawn as a lollipop, with its name under it.
    Icon,
}

fn node_for(kind: DiagramKind, view: &Value, model: Option<&Value>) -> Node {
    let vt = ty(view);
    let mt = model.map(ty).unwrap_or("");
    let activity = kind == DiagramKind::Activity;
    let pick = |a: &'static str, s: &'static str| Node::Shape(if activity { a } else { s });
    match (vt, mt) {
        ("UMLNoteView", _) => Node::Shape(build::note_shape(kind)),
        ("UMLTextView", _) | ("UMLTextBoxView", _) => Node::Text,
        ("UMLInterfaceView", _) => {
            let display = s(view, "stereotypeDisplay");
            let small = num(view, "width").is_some_and(|w| w <= 50.0);
            if display == "icon" || (display.is_empty() && small) {
                Node::Icon
            } else {
                Node::Shape("uml_interface")
            }
        }
        (_, "UMLClass") if model.and_then(|m| flag(m, "isAbstract")) == Some(true) => {
            Node::Shape("uml_abstract_class")
        }
        (
            _,
            "UMLClass"
            | "UMLDataType"
            | "UMLPrimitiveType"
            | "UMLSignal"
            | "UMLObject"
            | "UMLAssociationClass",
        ) => Node::Shape("uml_class"),
        (_, "UMLInterface") => Node::Shape("uml_interface"),
        (_, "UMLEnumeration") => Node::Shape("uml_enumeration"),
        (_, "UMLPackage" | "UMLModel" | "UMLSubsystem" | "UMLProfile") => {
            Node::Shape("uml_package")
        }
        (_, "UMLComponent" | "UMLComponentInstance") => Node::Shape("free_component"),
        (_, "UMLNode" | "UMLNodeInstance") => Node::Shape("free_cube"),
        (_, "UMLArtifact" | "UMLArtifactInstance") => Node::Shape("uml_class"),
        (_, "UMLActor") => Node::Shape("uml_actor"),
        (_, "UMLUseCase") => Node::Shape("uml_use_case"),
        ("UMLUseCaseSubjectView", _) | (_, "UMLUseCaseSubject") => Node::Shape("uml_system"),
        (_, "UMLLifeline") => Node::Shape("uml_lifeline"),
        ("UMLActivationView", _) => Node::Shape("uml_activation"),
        (_, "UMLCombinedFragment" | "UMLInteractionUse") => Node::Shape("uml_fragment"),
        (_, "UMLState" | "UMLSubmachineState") => Node::Shape("uml_state"),
        (_, "UMLFinalState") => Node::Shape("uml_final_state"),
        (_, "UMLPseudostate") => match model.map(|m| s(m, "kind")).unwrap_or("") {
            "" | "initial" => pick("activity_initial", "uml_initial_state"),
            "fork" | "join" => pick("activity_fork_join", "uml_fork_join"),
            "junction" => pick("activity_initial", "uml_initial_state"),
            "terminate" => Node::Text,
            "choice" => pick("activity_decision", "uml_choice"),
            _ => Node::Shape("free_circle"),
        },
        (_, "UMLInitialNode") => Node::Shape("activity_initial"),
        (_, "UMLActivityFinalNode" | "UMLFlowFinalNode") => Node::Shape("activity_final"),
        (_, "UMLDecisionNode" | "UMLMergeNode") => Node::Shape("activity_decision"),
        (_, "UMLForkNode" | "UMLJoinNode") => Node::Shape("activity_fork_join"),
        (_, "UMLActivityPartition") | ("UMLSwimlaneView", _) => Node::Shape("activity_lane"),
        (
            _,
            "UMLAction"
            | "UMLCallBehaviorAction"
            | "UMLOpaqueAction"
            | "UMLSendSignalAction"
            | "UMLAcceptEventAction"
            | "UMLStructuredActivityNode",
        ) => Node::Shape("activity_action"),
        (_, model_type)
            if model_type.contains("Pin")
                || model_type.ends_with("ObjectNode")
                || model_type == "UMLCentralBufferNode" =>
        {
            Node::Shape("free_rectangle")
        }
        (_, "ERDEntity") => Node::Table,
        (_, "DFDProcess") => Node::Shape("dfd_process"),
        (_, "DFDExternalEntity") => Node::Shape("dfd_entity"),
        (_, "DFDDataStore") => Node::Shape("dfd_store"),
        (
            _,
            "FCProcess"
            | "FCPredefinedProcess"
            | "FCAlternateProcess"
            | "FCPreparation"
            | "FCManualOperation",
        ) => Node::Shape("flow_process"),
        (_, "FCTerminator") => Node::Shape("flow_terminator"),
        (_, "FCDecision") => Node::Shape("flow_decision"),
        (_, "FCDocument") => Node::Shape("flow_document"),
        (_, "FCMultiDocument") => Node::Shape("flow_documents"),
        (_, "FCConnector" | "FCOffPageConnector") => Node::Shape("flow_connector"),
        (_, "FCStoredData" | "FCDatabase" | "FCDirectAccessStorage" | "FCInternalStorage") => {
            Node::Shape("free_cylinder")
        }
        (_, model_type) if model_type.starts_with("FC") => Node::Shape("flow_process"),
        _ => Node::Shape(match kind {
            DiagramKind::UseCase => "uml_use_case",
            DiagramKind::State => "uml_state",
            DiagramKind::Activity => "activity_action",
            DiagramKind::Flowchart => "flow_process",
            DiagramKind::Dfd => "dfd_process",
            DiagramKind::Class => "uml_class",
            _ => "free_rectangle",
        }),
    }
}

/// The visibility symbol of a feature, which StarUML leaves out when public.
fn feature_visibility(value: &Value, shown: bool) -> &'static str {
    if shown {
        visibility(
            value
                .get("visibility")
                .and_then(Value::as_str)
                .unwrap_or("public"),
        )
    } else {
        ""
    }
}

fn attribute(doc: &Doc, value: &Value, show_visibility: bool) -> String {
    build::attribute_text(&build::Attribute {
        stereotypes: &named(doc, value, "stereotype"),
        visibility: feature_visibility(value, show_visibility),
        derived: flag(value, "isDerived") == Some(true),
        name: s(value, "name"),
        type_name: &named(doc, value, "type"),
        multiplicity: s(value, "multiplicity"),
        default: s(value, "defaultValue"),
        is_static: flag(value, "isStatic") == Some(true),
        read_only: flag(value, "isReadOnly") == Some(true),
    })
}

/// An operation line; without `signature`, just `name()`.
fn operation(doc: &Doc, value: &Value, show_visibility: bool, signature: bool) -> String {
    let (ret, args): (Vec<&Value>, Vec<&Value>) = doc
        .list(value, "parameters")
        .into_iter()
        .partition(|p| s(p, "direction") == "return");
    let types: Vec<String> = args.iter().map(|p| named(doc, p, "type")).collect();
    let return_type = match ret.first() {
        Some(returned) if signature => named(doc, returned, "type"),
        _ => String::new(),
    };
    let parameters = if signature {
        args.iter()
            .zip(&types)
            .map(|(p, t)| build::Parameter {
                direction: s(p, "direction"),
                name: s(p, "name"),
                type_name: t,
            })
            .collect()
    } else {
        Vec::new()
    };
    build::operation_text(&build::Operation {
        stereotypes: &named(doc, value, "stereotype"),
        visibility: feature_visibility(value, show_visibility),
        name: s(value, "name"),
        parameters,
        return_type: &return_type,
        is_abstract: flag(value, "isAbstract") == Some(true),
        is_static: flag(value, "isStatic") == Some(true),
    })
}

/// The text of a class-like view: stereotype, name, then attributes (or literals) and operations, each
/// compartment honoring the view's `suppress…` options.
fn classifier_text(doc: &Doc, view: &Value, model: &Value) -> String {
    let show_vis = flag(view, "showVisibility").unwrap_or(true);
    let signature = flag(view, "showOperationSignature").unwrap_or(true);
    let st = named(doc, model, "stereotype");
    let mut stereos: Vec<&str> = Vec::new();
    match ty(model) {
        "UMLInterface" => stereos.push("interface"),
        "UMLEnumeration" => stereos.push("enumeration"),
        "UMLDataType" => stereos.push("dataType"),
        "UMLPrimitiveType" => stereos.push("primitive"),
        "UMLSignal" => stereos.push("signal"),
        "UMLArtifact" => stereos.push("artifact"),
        _ => {}
    }
    if !st.is_empty() && !stereos.iter().any(|x| x.eq_ignore_ascii_case(&st)) {
        stereos.push(&st);
    }
    let name = if ty(model) == "UMLObject" {
        let classifier = named(doc, model, "classifier");
        if classifier.is_empty() {
            s(model, "name").to_string()
        } else {
            format!("{} : {classifier}", s(model, "name"))
        }
    } else {
        s(model, "name").to_string()
    };
    let mut comps = Vec::new();
    if ty(model) == "UMLEnumeration" {
        let lits = doc
            .list(model, "literals")
            .iter()
            .map(|l| s(l, "name").to_string())
            .collect();
        comps.push((flag(view, "suppressLiterals") != Some(true)).then_some(lits));
    }
    if ty(model) == "UMLObject" {
        let slots = doc
            .list(model, "slots")
            .iter()
            .map(|l| {
                let text = s(l, "value");
                if text.is_empty() {
                    s(l, "name").to_string()
                } else {
                    format!("{} = {text}", s(l, "name"))
                }
            })
            .collect();
        comps.push(Some(slots));
    } else {
        let attrs = doc
            .list(model, "attributes")
            .iter()
            .map(|a| attribute(doc, a, show_vis))
            .collect();
        comps.push((flag(view, "suppressAttributes") != Some(true)).then_some(attrs));
        let ops = doc
            .list(model, "operations")
            .iter()
            .map(|o| operation(doc, o, show_vis, signature))
            .collect();
        comps.push((flag(view, "suppressOperations") != Some(true)).then_some(ops));
    }
    // An enumeration without attributes or operations shows just its literals.
    if ty(model) == "UMLEnumeration" {
        while comps.len() > 1
            && comps
                .last()
                .is_some_and(|c| c.as_ref().is_some_and(Vec::is_empty))
        {
            comps.pop();
        }
    }
    class_text(&stereos, &name, &comps)
}

/// The columns and keys of an ERD entity.
fn table(doc: &Doc, entity: &Value) -> Table {
    let cols = doc.list(entity, "columns");
    let fields: Vec<Field> = cols
        .iter()
        .map(|column| {
            let pk = flag(column, "primaryKey") == Some(true);
            let len = column.get("length").and_then(|l| match l {
                Value::Number(number) => {
                    number.as_f64().filter(|n| *n > 0.0).map(|n| n.to_string())
                }
                Value::String(string) if !string.trim().is_empty() && string.trim() != "0" => {
                    Some(string.clone())
                }
                _ => None,
            });
            let text = s(column, "type");
            let data_type = match len {
                Some(length) if !text.is_empty() && !text.contains('(') => {
                    format!("{text}({length})")
                }
                _ => text.to_string(),
            };
            let mut complement = Vec::new();
            if flag(column, "nullable") != Some(true) && !pk && column.get("nullable").is_some() {
                complement.push("NOT NULL".to_string());
            }
            Field {
                name: s(column, "name").to_string(),
                data_type,
                complement: complement.join(" "),
                primary_key: pk,
                foreign_key: flag(column, "foreignKey") == Some(true)
                    || column.get("referenceTo").is_some(),
                unique: flag(column, "unique") == Some(true),
                notes: s(column, "documentation").to_string(),
                ..Field::default()
            }
        })
        .collect();
    let pk: Vec<usize> = (0..fields.len())
        .filter(|i| fields[*i].primary_key)
        .collect();
    let mut constraints = Vec::new();
    if !pk.is_empty() {
        constraints.push(Constraint {
            kind: ConstraintKind::PrimaryKey,
            fields: pk,
            ..Constraint::default()
        });
    }
    Table {
        fields,
        constraints,
        show_constraints: false,
    }
}

/// `name(arguments)`, `target = name(arguments)` for a message.
fn message_text(value: &Value) -> String {
    let mut text = s(value, "name").to_string();
    let args = s(value, "arguments");
    if !args.is_empty() && !text.contains('(') {
        text += &format!("({args})");
    }
    let target = s(value, "assignmentTarget");
    if !target.is_empty() {
        text = format!("{target} = {text}");
    }
    text
}

/// `event [guard] / effect` for a transition or flow; the name stands in for missing triggers.
fn transition_text(doc: &Doc, value: &Value) -> String {
    let names = |k: &str| -> String {
        doc.list(value, k)
            .iter()
            .map(|t| s(t, "name"))
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let triggers = names("triggers");
    let event = if triggers.is_empty() {
        s(value, "name")
    } else {
        &triggers
    };
    build::transition_text(event, s(value, "guard"), &names("effects"))
}

fn relation_of(model_type: &str, value: &Value) -> Option<Relation> {
    Some(match model_type {
        "UMLGeneralization" => Relation::Generalization,
        "UMLInterfaceRealization"
        | "UMLComponentRealization"
        | "UMLAbstraction"
        | "UMLRealization" => Relation::Realization,
        "UMLDependency" => Relation::Dependency,
        "UMLInclude" => Relation::Include,
        "UMLExtend" => Relation::Extend,
        "UMLTransition" | "UMLControlFlow" | "UMLObjectFlow" | "FCFlow" | "DFDDataFlow" => {
            Relation::Transition
        }
        "UMLMessage" => match s(value, "messageSort") {
            "reply" => Relation::Reply,
            "asynchCall" | "asynchSignal" => Relation::AsyncMessage,
            _ => Relation::SyncMessage,
        },
        "UMLAssociation" | "UMLLink" | "UMLConnector" | "UMLCommunicationPath" => {
            Relation::Association
        }
        _ => return None,
    })
}

/// Arrowhead and marker at association end `end`, the other being `other`.
fn end_look(end: &Value, other: &Value) -> (bool, Marker) {
    let nav = |e: &Value| match e.get("navigable") {
        Some(Value::String(text)) => text == "navigable",
        Some(Value::Bool(navigable)) => *navigable,
        _ => false,
    };
    build::end_look(s(end, "aggregation"), nav(end), nav(other))
}

fn end_label(end: &Value) -> String {
    build::end_label(
        visibility(s(end, "visibility")),
        s(end, "name"),
        s(end, "multiplicity"),
    )
}

fn style(element: &mut Element, view: &Value) {
    element.style.fill = build::color(s(view, "fillColor"), &["#ffffff"]);
    element.style.border = build::color(s(view, "lineColor"), &["#000000"]);
    element.style.text_color = build::color(s(view, "fontColor"), &["#000000"]);
}

fn annotate(element: &mut Element, view: &Value, model: Option<&Value>) {
    if let Some(id) = view.get("_id").and_then(Value::as_str) {
        element.extra.insert(keys::VIEW_ID.into(), id.into());
    }
    let Some(value) = model else { return };
    if let Some(id) = value.get("_id").and_then(Value::as_str) {
        element.extra.insert(keys::ID.into(), id.into());
    }
    element
        .extra
        .insert(keys::METACLASS.into(), ty(value).into());
    let doc = s(value, "documentation");
    if !doc.is_empty() {
        element.notes = doc.to_string();
    }
}

/// Every view id under `value` (itself and its sub-views), so a line that ends on a part of a view (a lifeline's
/// line part, a compartment) resolves to the element drawn for the whole view.
fn view_ids<'a>(doc: &Doc<'a>, value: &'a Value, out: &mut Vec<&'a str>) {
    if let Some(id) = value.get("_id").and_then(Value::as_str) {
        out.push(id);
    }
    for child in doc.list(value, "subViews") {
        view_ids(doc, child, out);
    }
}

fn convert(doc: &Doc, dg: &Value, warnings: &mut Vec<String>) -> Diagram {
    let kind = kind_of(ty(dg));
    let mut diagram = Diagram::new(kind, s(dg, "name"));
    diagram
        .extra
        .insert(keys::DIAGRAM_TYPE.into(), ty(dg).into());
    if let Some(id) = dg.get("_id").and_then(Value::as_str) {
        diagram.extra.insert(keys::ID.into(), id.into());
    }
    let views = doc.list(dg, "ownedViews");
    let mut ids: HashMap<&str, ElementId> = HashMap::new();
    let mut tables: HashMap<&str, ElementId> = HashMap::new();
    let mut grown = 1.0f32;
    let container = |n: Node| matches!(n, Node::Shape(shape) if build::is_container(shape));

    // Activations hang under the messages that start them.
    let mut nodes: Vec<&Value> = views
        .iter()
        .copied()
        .filter(|v| !is_edge(v) && !is_part(ty(v)) && area(v).is_some())
        .collect();
    for edge in views.iter().filter(|v| is_edge(v)) {
        if let Some(activation) = doc.get(edge, "activation") {
            if area(activation).is_some_and(|r| r.w > 0.0 && r.h > 0.0) {
                nodes.push(activation);
            }
        }
    }
    nodes.sort_by_key(|v| !container(node_for(kind, v, doc.get(v, "model"))));
    for view in nodes {
        if flag(view, "visible") == Some(false) {
            continue;
        }
        let model = doc.get(view, "model");
        let node = node_for(kind, view, model);
        let Some(mut bounds) = area(view) else {
            continue;
        };
        let name = model.map(|m| s(m, "name")).unwrap_or("");
        let text = match (node, model) {
            (Node::Icon, _) => String::new(),
            (Node::Shape(sh), _) if build::is_unlabelled(sh) => String::new(),
            (Node::Text, None) => s(view, "text").to_string(),
            (Node::Text, Some(_)) => "X".into(),
            (Node::Table, _) => name.to_string(),
            (Node::Shape(sh), _) if sh.ends_with("_note") => s(view, "text").to_string(),
            (Node::Shape(sh), Some(model))
                if sh.starts_with("uml_class")
                    || matches!(
                        sh,
                        "uml_interface" | "uml_abstract_class" | "uml_enumeration"
                    ) =>
            {
                classifier_text(doc, view, model)
            }
            (Node::Shape("uml_lifeline"), Some(model)) => {
                let type_name = doc
                    .get(model, "represent")
                    .map(|r| named(doc, r, "type"))
                    .unwrap_or_default();
                if type_name.is_empty() {
                    name.to_string()
                } else {
                    format!("{name} : {type_name}")
                }
            }
            (Node::Shape("uml_fragment"), Some(model)) => {
                let op = s(model, "interactionOperator");
                let mut lines = vec![if op.is_empty() { "seq" } else { op }.to_string()];
                if ty(model) == "UMLInteractionUse" {
                    lines = vec!["ref".into(), name.to_string()];
                }
                for operand in doc.list(model, "operands") {
                    let guard = s(operand, "guard");
                    if !guard.is_empty() {
                        lines.push(format!("[{}]", guard.trim_matches(['[', ']'])));
                    }
                }
                lines.join("\n")
            }
            (_, Some(model)) => with_stereotype(&named(doc, model, "stereotype"), name),
            (_, None) => s(view, "text").to_string(),
        };
        if node == Node::Text && text.trim().is_empty() {
            continue;
        }
        if node == Node::Icon {
            bounds.h = bounds.w;
        }
        let ek = match node {
            Node::Shape(sh) => ElementKind::Shape { shape: sh.into() },
            Node::Icon => ElementKind::Shape {
                shape: "free_circle".into(),
            },
            Node::Text => ElementKind::Text,
            Node::Table => ElementKind::Table(model.map(|m| table(doc, m)).unwrap_or_default()),
        };
        let id = diagram.add(ek, bounds, text);
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        let before = element.bounds.h;
        build::fit(element);
        if node == Node::Table && before > 0.0 {
            grown = grown.max((element.bounds.h / before).min(3.0));
        }
        if container(node) {
            element.container = true;
        }
        style(element, view);
        annotate(element, view, model);
        if node == Node::Icon {
            build::icon_label(&mut diagram, id, name);
        }
        if node == Node::Table {
            if let Some(mid) = model.and_then(|m| m.get("_id")).and_then(Value::as_str) {
                tables.insert(mid, id);
            }
        }
        let mut all = Vec::new();
        view_ids(doc, view, &mut all);
        for vid in all {
            ids.entry(vid).or_insert(id);
        }
    }

    // Lines: placeholders first, so a line may end on another line (note links, association classes).
    let edges: Vec<&Value> = views.iter().copied().filter(|v| is_edge(v)).collect();
    let mut line_ids = Vec::new();
    for edge in &edges {
        let id = diagram.add(ElementKind::Line(Line::default()), Rect::default(), "");
        if let Some(vid) = edge.get("_id").and_then(Value::as_str) {
            ids.insert(vid, id);
        }
        line_ids.push((*edge, id));
    }
    for (view, id) in line_ids {
        let model = doc.get(view, "model");
        let mt = model.map(ty).unwrap_or("");
        let end = |k: &str| {
            let reference = view.get(k)?.get("$ref")?.as_str()?;
            ids.get(reference).copied()
        };
        let pts = points(view);
        let mut element = Element::new(id, ElementKind::Line(Line::default()), Rect::default(), "");
        let mut text = String::new();
        let rel = model.and_then(|m| relation_of(mt, m));
        if let Some(relation) = rel {
            relation.apply(&mut element);
            if let Some(st) = relation.stereotype() {
                text = st.to_string();
            }
        }
        let mut line = element.line().cloned().unwrap_or_default();
        line.a.element = end("tail");
        line.line_end.element = end("head");
        line.smart = pts.len() <= 2;
        line.points = pts.clone();
        match (ty(view), model) {
            ("UMLNoteLinkView", _) | (_, None) => {
                line.dashed = true;
                line.a.arrow = false;
                line.line_end.arrow = false;
            }
            (_, Some(model))
                if mt == "UMLAssociation" || mt == "UMLLink" || mt == "UMLConnector" =>
            {
                let (e1, e2) = (doc.get(model, "end1"), doc.get(model, "end2"));
                if let (Some(e1), Some(e2)) = (e1, e2) {
                    // end1 is drawn at the tail unless the tail shows end2's classifier.
                    let tail_model = view
                        .get("tail")
                        .and_then(|t| doc.resolve(t))
                        .and_then(|t| doc.get(t, "model"))
                        .and_then(|t| t.get("_id"))
                        .and_then(Value::as_str);
                    fn refers(value: &Value) -> Option<&str> {
                        value.get("reference")?.get("$ref")?.as_str()
                    }
                    let (ea, eb) = if tail_model.is_some()
                        && refers(e2) == tail_model
                        && refers(e1) != tail_model
                    {
                        (e2, e1)
                    } else {
                        (e1, e2)
                    };
                    let (aa, am) = end_look(ea, eb);
                    let (ba, bm) = end_look(eb, ea);
                    line.a.arrow = aa;
                    line.a.marker = am;
                    line.line_end.arrow = ba;
                    line.line_end.marker = bm;
                    line.dashed = false;
                    line.open_arrow = true;
                    line.a.label = end_label(ea);
                    line.line_end.label = end_label(eb);
                }
                text = s(model, "name").to_string();
            }
            (_, Some(model)) if mt == "ERDRelationship" => {
                let card = |k: &str| doc.get(model, k).map(|e| s(e, "cardinality").to_string());
                let c1 = card("end1").map(|c| if c.is_empty() { "1".into() } else { c });
                let c2 = card("end2").map(|c| if c.is_empty() { "1".into() } else { c });
                line.a.marker = crow(&c1.unwrap_or_default());
                line.line_end.marker = crow(&c2.unwrap_or_default());
                line.dashed = flag(model, "identifying") != Some(true);
                text = s(model, "name").to_string();
            }
            (_, Some(model)) => match rel {
                Some(Relation::Transition) => text = transition_text(doc, model),
                Some(Relation::SyncMessage | Relation::AsyncMessage | Relation::Reply) => {
                    text = message_text(model);
                }
                Some(Relation::Include | Relation::Extend) => {}
                _ => {
                    let st = named(doc, model, "stereotype");
                    let name = s(model, "name");
                    text = match (st.is_empty(), name.is_empty()) {
                        (true, _) => name.to_string(),
                        (false, true) => format!("«{st}»"),
                        (false, false) => format!("«{st}» {name}"),
                    };
                }
            },
        }
        if line.a.element.is_none() || line.line_end.element.is_none() {
            warnings.push(tr!("uml.warn.loose_line", diagram = s(dg, "name")));
        }
        element.kind = ElementKind::Line(line);
        element.text = text;
        element.style.border = build::color(s(view, "lineColor"), &["#000000"]);
        annotate(&mut element, view, model);
        if kind == DiagramKind::Sequence {
            if let Some(y) = pts.first().map(|p| p.y) {
                uml::set_message_height(&mut element, y);
            }
        }
        if let Some(slot) = diagram.get_mut(id) {
            *slot = element;
        }
    }
    foreign_keys(doc, &mut diagram, &tables);
    build::spread(&mut diagram, grown);
    diagram
}

/// Foreign keys from the columns that reference a column of another table (`referenceTo`), grouped by the
/// referenced table.
fn foreign_keys(doc: &Doc, diagram: &mut Diagram, tables: &HashMap<&str, ElementId>) {
    for (eid, tid) in tables {
        let Some(entity) = doc.by_id.get(eid) else {
            continue;
        };
        let cols = doc.list(entity, "columns");
        let mut by_parent: Vec<(ElementId, Vec<usize>, Vec<usize>)> = Vec::new();
        for (i, column) in cols.iter().enumerate() {
            let Some(value) = doc.get(column, "referenceTo") else {
                continue;
            };
            let Some(parent) = value.get("_parent").and_then(|p| doc.resolve(p)) else {
                continue;
            };
            let Some(pid) = parent.get("_id").and_then(Value::as_str) else {
                continue;
            };
            let Some(ptable) = tables.get(pid) else {
                continue;
            };
            let j = doc
                .list(parent, "columns")
                .iter()
                .position(|x| x.get("_id") == value.get("_id"));
            let Some(j) = j else { continue };
            match by_parent.iter_mut().find(|(p, _, _)| p == ptable) {
                Some((_, fields, referenced)) => {
                    fields.push(i);
                    referenced.push(j);
                }
                None => by_parent.push((*ptable, vec![i], vec![j])),
            }
        }
        if let Some(ElementKind::Table(table)) = diagram.get_mut(*tid).map(|e| &mut e.kind) {
            for (element_id, fields, referenced_fields) in by_parent {
                table.constraints.push(Constraint {
                    kind: ConstraintKind::ForeignKey,
                    fields,
                    references: Some(element_id),
                    referenced_fields,
                    ..Constraint::default()
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r##"{"_type":"Project","_id":"p","name":"P","ownedElements":[
      {"_type":"UMLModel","_id":"m","name":"Model","ownedElements":[
        {"_type":"UMLClassDiagram","_id":"d","name":"Main","ownedViews":[
          {"_type":"UMLClassView","_id":"v1","model":{"$ref":"c1"},"left":10,"top":20,"width":120,"height":80},
          {"_type":"UMLClassView","_id":"v2","model":{"$ref":"c2"},"left":300,"top":20,"width":120,"height":80},
          {"_type":"UMLGeneralizationView","_id":"g","model":{"$ref":"gen"},"tail":{"$ref":"v2"},"head":{"$ref":"v1"},"points":"300:60;130:60"},
          {"_type":"UMLAssociationView","_id":"a","model":{"$ref":"as"},"tail":{"$ref":"v1"},"head":{"$ref":"v2"},"points":"70:100;360:100"}
        ]},
        {"_type":"UMLClass","_id":"c1","name":"Animal","isAbstract":true,
         "attributes":[{"_type":"UMLAttribute","_id":"at","name":"age","visibility":"private","type":"int"}],
         "operations":[{"_type":"UMLOperation","_id":"op","name":"speak","parameters":[
            {"_type":"UMLParameter","_id":"pr","type":"String","direction":"return"}]}]},
        {"_type":"UMLClass","_id":"c2","name":"Dog"},
        {"_type":"UMLGeneralization","_id":"gen","source":{"$ref":"c2"},"target":{"$ref":"c1"}},
        {"_type":"UMLAssociation","_id":"as",
         "end1":{"_type":"UMLAssociationEnd","_id":"e1","reference":{"$ref":"c1"},"aggregation":"composite","multiplicity":"1"},
         "end2":{"_type":"UMLAssociationEnd","_id":"e2","reference":{"$ref":"c2"},"multiplicity":"0..*","name":"pets"}}
      ]}]}"##;

    #[test]
    fn reads_classes_and_relations() {
        assert!(looks_like(SAMPLE.as_bytes()));
        let imp = read(SAMPLE.as_bytes()).unwrap();
        assert_eq!(imp.pages.len(), 1);
        let diagram = &imp.pages[0].diagram;
        assert_eq!(diagram.kind, DiagramKind::Class);
        let animal = diagram
            .elements
            .iter()
            .find(|e| e.text.starts_with("Animal"))
            .unwrap();
        assert_eq!(animal.text, "Animal\n--\n- age: int\n--\n+ speak(): String");
        assert!(
            matches!(&animal.kind, ElementKind::Shape { shape } if shape == "uml_abstract_class")
        );
        assert_eq!(animal.bounds.x, 10.0);
        let lines: Vec<&Line> = diagram.elements.iter().filter_map(|e| e.line()).collect();
        assert_eq!(lines.len(), 2);
        let gen = lines[0];
        assert_eq!(gen.line_end.marker, Marker::Triangle);
        assert_eq!(gen.line_end.element, Some(animal.id));
        let assoc = lines[1];
        assert_eq!(assoc.a.marker, Marker::FilledDiamond);
        assert_eq!(assoc.line_end.label, "pets 0..*");
        assert!(imp.warnings.is_empty(), "{:?}", imp.warnings);
    }
}
