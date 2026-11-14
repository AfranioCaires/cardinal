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
use serde_json::Value;

use crate::build::{self, class_text, crow, visibility, with_stereotype};
use crate::{keys, Error, Import, Page};

/// Whether `bytes` is a StarUML project: JSON whose root is a `Project`.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(400)]);
    let t = head.trim_start_matches('\u{feff}').trim_start();
    t.starts_with('{') && head.contains("\"_type\"") && head.contains("\"Project\"")
}

/// Reads a StarUML project: one page per diagram.
pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let text = String::from_utf8_lossy(bytes);
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let mut doc = Doc {
        by_id: HashMap::new(),
    };
    let mut diagrams = Vec::new();
    index(&root, &mut doc.by_id, &mut diagrams);
    if diagrams.is_empty() {
        return Err(Error::Empty);
    }
    let mut warnings = Vec::new();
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
    Ok(Import { pages, warnings })
}

struct Doc<'a> {
    by_id: HashMap<&'a str, &'a Value>,
}

impl<'a> Doc<'a> {
    /// The object a value stands for: the target of a `{"$ref": id}`, or the value itself when it is an object.
    fn resolve(&self, v: &'a Value) -> Option<&'a Value> {
        match v.get("$ref").and_then(Value::as_str) {
            Some(id) => self.by_id.get(id).copied(),
            None => v.is_object().then_some(v),
        }
    }

    /// The object in field `k` of `o`, following a reference.
    fn get(&self, o: &'a Value, k: &str) -> Option<&'a Value> {
        self.resolve(o.get(k)?)
    }

    /// The objects in array field `k` of `o`, following references.
    fn list(&self, o: &'a Value, k: &str) -> Vec<&'a Value> {
        o.get(k)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| self.resolve(v)).collect())
            .unwrap_or_default()
    }
}

/// Records every object with an `_id`, and every diagram in document order.
fn index<'a>(v: &'a Value, by_id: &mut HashMap<&'a str, &'a Value>, diagrams: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            if let Some(id) = m.get("_id").and_then(Value::as_str) {
                by_id.insert(id, v);
            }
            if ty(v).ends_with("Diagram") && m.get("ownedViews").is_some() {
                diagrams.push(v);
            }
            for x in m.values() {
                index(x, by_id, diagrams);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| index(x, by_id, diagrams)),
        _ => {}
    }
}

fn s<'a>(o: &'a Value, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).unwrap_or("")
}

fn ty(o: &Value) -> &str {
    s(o, "_type")
}

fn num(o: &Value, k: &str) -> Option<f32> {
    o.get(k).and_then(Value::as_f64).map(|v| v as f32)
}

fn flag(o: &Value, k: &str) -> Option<bool> {
    o.get(k).and_then(Value::as_bool)
}

/// The text of a field that holds either a string or a reference to a named element (types, stereotypes).
fn named(doc: &Doc, o: &Value, k: &str) -> String {
    match o.get(k) {
        Some(Value::String(t)) => t.clone(),
        Some(v) => doc
            .resolve(v)
            .map(|x| s(x, "name").to_string())
            .unwrap_or_default(),
        None => String::new(),
    }
}

fn kind_of(diagram_type: &str) -> DiagramKind {
    match diagram_type {
        "UMLUseCaseDiagram" => DiagramKind::UseCase,
        "UMLSequenceDiagram" => DiagramKind::Sequence,
        "UMLStatechartDiagram" => DiagramKind::State,
        "UMLActivityDiagram" => DiagramKind::Activity,
        "ERDDiagram" => DiagramKind::Logical,
        "DFDDiagram" => DiagramKind::Dfd,
        "FCFlowchartDiagram" => DiagramKind::Flowchart,
        t if t.starts_with("UML") => DiagramKind::Class,
        _ => DiagramKind::Free,
    }
}

/// `left`, `top`, `width`, `height` of a node view.
fn area(v: &Value) -> Option<Rect> {
    Some(Rect::new(
        num(v, "left")?,
        num(v, "top")?,
        num(v, "width")?,
        num(v, "height")?,
    ))
}

/// The points of an edge view, from `x:y;x:y`.
fn points(v: &Value) -> Vec<Point> {
    s(v, "points")
        .split(';')
        .filter_map(|p| {
            let (x, y) = p.split_once(':')?;
            Some(Point::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect()
}

fn is_edge(v: &Value) -> bool {
    v.get("head").is_some() && v.get("tail").is_some()
}

/// Views that are parts of another view or the diagram frame.
fn is_part(t: &str) -> bool {
    t.ends_with("LabelView")
        || t.ends_with("CompartmentView")
        || t == "UMLFrameView"
        || t == "UMLLinePartView"
        || t.ends_with("AttributeView")
        || t.ends_with("OperationView")
        || t.ends_with("LiteralView")
        || t.ends_with("ColumnView")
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
        ("UMLNoteView", _) => Node::Shape(match kind {
            DiagramKind::Class => "uml_class_note",
            DiagramKind::UseCase => "uml_use_case_note",
            DiagramKind::Sequence => "uml_sequence_note",
            DiagramKind::State => "uml_state_note",
            DiagramKind::Activity | DiagramKind::Flowchart => "flow_note",
            _ => "free_note",
        }),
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
        (_, t) if t.contains("Pin") || t.ends_with("ObjectNode") || t == "UMLCentralBufferNode" => {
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
        (_, t) if t.starts_with("FC") => Node::Shape("flow_process"),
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

/// `+ name: Type [0..*] = default {readOnly}` for an attribute.
fn attribute(doc: &Doc, a: &Value, show_visibility: bool) -> String {
    let mut out = String::new();
    let st = named(doc, a, "stereotype");
    if !st.is_empty() {
        out += &format!("«{st}» ");
    }
    if show_visibility {
        let v = visibility(
            a.get("visibility")
                .and_then(Value::as_str)
                .unwrap_or("public"),
        );
        if !v.is_empty() {
            out += v;
            out.push(' ');
        }
    }
    if flag(a, "isDerived") == Some(true) {
        out.push('/');
    }
    out += s(a, "name");
    let t = named(doc, a, "type");
    if !t.is_empty() {
        out += &format!(": {t}");
    }
    let m = s(a, "multiplicity");
    if !m.is_empty() && m != "1" {
        out += &format!(" [{m}]");
    }
    let d = s(a, "defaultValue");
    if !d.is_empty() {
        out += &format!(" = {d}");
    }
    if flag(a, "isStatic") == Some(true) {
        out += " {static}";
    }
    if flag(a, "isReadOnly") == Some(true) {
        out += " {readOnly}";
    }
    out
}

/// `+ name(in p: T): R` for an operation.
fn operation(doc: &Doc, o: &Value, show_visibility: bool, signature: bool) -> String {
    let mut out = String::new();
    let st = named(doc, o, "stereotype");
    if !st.is_empty() {
        out += &format!("«{st}» ");
    }
    if show_visibility {
        let v = visibility(
            o.get("visibility")
                .and_then(Value::as_str)
                .unwrap_or("public"),
        );
        if !v.is_empty() {
            out += v;
            out.push(' ');
        }
    }
    out += s(o, "name");
    let params = doc.list(o, "parameters");
    let (ret, args): (Vec<&Value>, Vec<&Value>) = params
        .into_iter()
        .partition(|p| s(p, "direction") == "return");
    if signature {
        let args: Vec<String> = args
            .iter()
            .map(|p| {
                let dir = match s(p, "direction") {
                    "out" => "out ",
                    "inout" => "inout ",
                    _ => "",
                };
                let t = named(doc, p, "type");
                if t.is_empty() {
                    format!("{dir}{}", s(p, "name"))
                } else {
                    format!("{dir}{}: {t}", s(p, "name"))
                }
            })
            .collect();
        out += &format!("({})", args.join(", "));
        if let Some(r) = ret.first() {
            let t = named(doc, r, "type");
            if !t.is_empty() {
                out += &format!(": {t}");
            }
        }
    } else {
        out += "()";
    }
    if flag(o, "isAbstract") == Some(true) {
        out += " {abstract}";
    }
    if flag(o, "isStatic") == Some(true) {
        out += " {static}";
    }
    out
}

/// The text of a class-like view: stereotype, name, then attributes (or literals) and operations, each
/// compartment honoring the view's `suppress…` options.
fn classifier_text(doc: &Doc, view: &Value, m: &Value) -> String {
    let show_vis = flag(view, "showVisibility").unwrap_or(true);
    let signature = flag(view, "showOperationSignature").unwrap_or(true);
    let st = named(doc, m, "stereotype");
    let mut stereos: Vec<&str> = Vec::new();
    match ty(m) {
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
    let name = if ty(m) == "UMLObject" {
        let c = named(doc, m, "classifier");
        if c.is_empty() {
            s(m, "name").to_string()
        } else {
            format!("{} : {c}", s(m, "name"))
        }
    } else {
        s(m, "name").to_string()
    };
    let mut comps = Vec::new();
    if ty(m) == "UMLEnumeration" {
        let lits = doc
            .list(m, "literals")
            .iter()
            .map(|l| s(l, "name").to_string())
            .collect();
        comps.push((flag(view, "suppressLiterals") != Some(true)).then_some(lits));
    }
    if ty(m) == "UMLObject" {
        let slots = doc
            .list(m, "slots")
            .iter()
            .map(|l| {
                let v = s(l, "value");
                if v.is_empty() {
                    s(l, "name").to_string()
                } else {
                    format!("{} = {v}", s(l, "name"))
                }
            })
            .collect();
        comps.push(Some(slots));
    } else {
        let attrs = doc
            .list(m, "attributes")
            .iter()
            .map(|a| attribute(doc, a, show_vis))
            .collect();
        comps.push((flag(view, "suppressAttributes") != Some(true)).then_some(attrs));
        let ops = doc
            .list(m, "operations")
            .iter()
            .map(|o| operation(doc, o, show_vis, signature))
            .collect();
        comps.push((flag(view, "suppressOperations") != Some(true)).then_some(ops));
    }
    // An enumeration without attributes or operations shows just its literals.
    if ty(m) == "UMLEnumeration" {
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
        .map(|c| {
            let pk = flag(c, "primaryKey") == Some(true);
            let len = c.get("length").and_then(|l| match l {
                Value::Number(n) => n.as_f64().filter(|n| *n > 0.0).map(|n| n.to_string()),
                Value::String(t) if !t.trim().is_empty() && t.trim() != "0" => Some(t.clone()),
                _ => None,
            });
            let t = s(c, "type");
            let data_type = match len {
                Some(l) if !t.is_empty() && !t.contains('(') => format!("{t}({l})"),
                _ => t.to_string(),
            };
            let mut complement = Vec::new();
            if flag(c, "nullable") != Some(true) && !pk && c.get("nullable").is_some() {
                complement.push("NOT NULL".to_string());
            }
            Field {
                name: s(c, "name").to_string(),
                data_type,
                complement: complement.join(" "),
                primary_key: pk,
                foreign_key: flag(c, "foreignKey") == Some(true) || c.get("referenceTo").is_some(),
                unique: flag(c, "unique") == Some(true),
                notes: s(c, "documentation").to_string(),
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
fn message_text(m: &Value) -> String {
    let mut t = s(m, "name").to_string();
    let args = s(m, "arguments");
    if !args.is_empty() && !t.contains('(') {
        t += &format!("({args})");
    }
    let target = s(m, "assignmentTarget");
    if !target.is_empty() {
        t = format!("{target} = {t}");
    }
    t
}

/// `event [guard] / effect` for a transition or flow.
fn transition_text(doc: &Doc, m: &Value) -> String {
    let triggers: Vec<String> = doc
        .list(m, "triggers")
        .iter()
        .map(|t| s(t, "name").to_string())
        .filter(|n| !n.is_empty())
        .collect();
    let mut t = if triggers.is_empty() {
        s(m, "name").to_string()
    } else {
        triggers.join(", ")
    };
    let guard = s(m, "guard");
    if !guard.is_empty() {
        if !t.is_empty() {
            t.push(' ');
        }
        t += &format!("[{}]", guard.trim_matches(['[', ']']));
    }
    let effects: Vec<String> = doc
        .list(m, "effects")
        .iter()
        .map(|e| s(e, "name").to_string())
        .filter(|n| !n.is_empty())
        .collect();
    if !effects.is_empty() {
        t += &format!(" / {}", effects.join(", "));
    }
    t
}

fn relation_of(model_type: &str, m: &Value) -> Option<Relation> {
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
        "UMLMessage" => match s(m, "messageSort") {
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
    let marker = match s(end, "aggregation") {
        "shared" => Marker::Diamond,
        "composite" => Marker::FilledDiamond,
        _ => Marker::None,
    };
    let nav = |e: &Value| match e.get("navigable") {
        Some(Value::String(v)) => v == "navigable",
        Some(Value::Bool(b)) => *b,
        _ => false,
    };
    (nav(end) && !nav(other) && marker == Marker::None, marker)
}

fn end_label(end: &Value) -> String {
    let mut parts = Vec::new();
    let n = s(end, "name");
    if !n.is_empty() {
        let v = visibility(s(end, "visibility"));
        parts.push(if v.is_empty() || v == "+" {
            n.to_string()
        } else {
            format!("{v} {n}")
        });
    }
    let m = s(end, "multiplicity");
    if !m.is_empty() {
        parts.push(m.to_string());
    }
    parts.join(" ")
}

fn style(e: &mut Element, view: &Value) {
    e.style.fill = build::color(s(view, "fillColor"), &["#ffffff"]);
    e.style.border = build::color(s(view, "lineColor"), &["#000000"]);
    e.style.text_color = build::color(s(view, "fontColor"), &["#000000"]);
}

fn annotate(e: &mut Element, view: &Value, model: Option<&Value>) {
    if let Some(id) = view.get("_id").and_then(Value::as_str) {
        e.extra.insert(keys::VIEW_ID.into(), id.into());
    }
    let Some(m) = model else { return };
    if let Some(id) = m.get("_id").and_then(Value::as_str) {
        e.extra.insert(keys::ID.into(), id.into());
    }
    e.extra.insert(keys::METACLASS.into(), ty(m).into());
    let doc = s(m, "documentation");
    if !doc.is_empty() {
        e.notes = doc.to_string();
    }
}

/// Every view id under `v` (itself and its sub-views), so a line that ends on a part of a view (a lifeline's
/// line part, a compartment) resolves to the element drawn for the whole view.
fn view_ids<'a>(doc: &Doc<'a>, v: &'a Value, out: &mut Vec<&'a str>) {
    if let Some(id) = v.get("_id").and_then(Value::as_str) {
        out.push(id);
    }
    for c in doc.list(v, "subViews") {
        view_ids(doc, c, out);
    }
}

fn convert(doc: &Doc, dg: &Value, warnings: &mut Vec<String>) -> Diagram {
    let kind = kind_of(ty(dg));
    let mut d = Diagram::new(kind, s(dg, "name"));
    d.extra.insert(keys::DIAGRAM_TYPE.into(), ty(dg).into());
    if let Some(id) = dg.get("_id").and_then(Value::as_str) {
        d.extra.insert(keys::ID.into(), id.into());
    }
    let views = doc.list(dg, "ownedViews");
    let mut ids: HashMap<&str, ElementId> = HashMap::new();
    let mut tables: HashMap<&str, ElementId> = HashMap::new();
    let mut grown = 1.0f32;
    let container = |n: Node| matches!(n, Node::Shape(s) if cardinal_core::shapes::def(s).is_some_and(|d| d.glyph.is_container()));

    // Activations hang under the messages that start them.
    let mut nodes: Vec<&Value> = views
        .iter()
        .copied()
        .filter(|v| !is_edge(v) && !is_part(ty(v)) && area(v).is_some())
        .collect();
    for v in views.iter().filter(|v| is_edge(v)) {
        if let Some(a) = doc.get(v, "activation") {
            if area(a).is_some_and(|r| r.w > 0.0 && r.h > 0.0) {
                nodes.push(a);
            }
        }
    }
    nodes.sort_by_key(|v| !container(node_for(kind, v, doc.get(v, "model"))));
    for v in nodes {
        if flag(v, "visible") == Some(false) {
            continue;
        }
        let m = doc.get(v, "model");
        let node = node_for(kind, v, m);
        let Some(mut bounds) = area(v) else { continue };
        let name = m.map(|m| s(m, "name")).unwrap_or("");
        let text = match (node, m) {
            (Node::Icon, _) => String::new(),
            (Node::Shape(sh), _) if build::is_unlabelled(sh) => String::new(),
            (Node::Text, None) => s(v, "text").to_string(),
            (Node::Text, Some(_)) => "X".into(),
            (Node::Table, _) => name.to_string(),
            (Node::Shape(sh), _) if sh.ends_with("_note") => s(v, "text").to_string(),
            (Node::Shape(sh), Some(m))
                if sh.starts_with("uml_class")
                    || matches!(
                        sh,
                        "uml_interface" | "uml_abstract_class" | "uml_enumeration"
                    ) =>
            {
                classifier_text(doc, v, m)
            }
            (Node::Shape("uml_lifeline"), Some(m)) => {
                let t = doc
                    .get(m, "represent")
                    .map(|r| named(doc, r, "type"))
                    .unwrap_or_default();
                if t.is_empty() {
                    name.to_string()
                } else {
                    format!("{name} : {t}")
                }
            }
            (Node::Shape("uml_fragment"), Some(m)) => {
                let op = s(m, "interactionOperator");
                let mut lines = vec![if op.is_empty() { "seq" } else { op }.to_string()];
                if ty(m) == "UMLInteractionUse" {
                    lines = vec!["ref".into(), name.to_string()];
                }
                for o in doc.list(m, "operands") {
                    let g = s(o, "guard");
                    if !g.is_empty() {
                        lines.push(format!("[{}]", g.trim_matches(['[', ']'])));
                    }
                }
                lines.join("\n")
            }
            (_, Some(m)) => with_stereotype(&named(doc, m, "stereotype"), name),
            (_, None) => s(v, "text").to_string(),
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
            Node::Table => ElementKind::Table(m.map(|m| table(doc, m)).unwrap_or_default()),
        };
        let id = d.add(ek, bounds, text);
        let e = d.get_mut(id).expect("just added");
        let before = e.bounds.h;
        build::fit(e);
        if node == Node::Table && before > 0.0 {
            grown = grown.max((e.bounds.h / before).min(3.0));
        }
        if container(node) {
            e.container = true;
        }
        style(e, v);
        annotate(e, v, m);
        if node == Node::Icon {
            build::icon_label(&mut d, id, name);
        }
        if node == Node::Table {
            if let Some(mid) = m.and_then(|m| m.get("_id")).and_then(Value::as_str) {
                tables.insert(mid, id);
            }
        }
        let mut all = Vec::new();
        view_ids(doc, v, &mut all);
        for vid in all {
            ids.entry(vid).or_insert(id);
        }
    }

    // Lines: placeholders first, so a line may end on another line (note links, association classes).
    let edges: Vec<&Value> = views.iter().copied().filter(|v| is_edge(v)).collect();
    let mut line_ids = Vec::new();
    for v in &edges {
        let id = d.add(ElementKind::Line(Line::default()), Rect::default(), "");
        if let Some(vid) = v.get("_id").and_then(Value::as_str) {
            ids.insert(vid, id);
        }
        line_ids.push((*v, id));
    }
    for (v, id) in line_ids {
        let m = doc.get(v, "model");
        let mt = m.map(ty).unwrap_or("");
        let end = |k: &str| {
            let r = v.get(k)?.get("$ref")?.as_str()?;
            ids.get(r).copied()
        };
        let pts = points(v);
        let mut e = Element::new(id, ElementKind::Line(Line::default()), Rect::default(), "");
        let mut text = String::new();
        let rel = m.and_then(|m| relation_of(mt, m));
        if let Some(r) = rel {
            r.apply(&mut e);
            if let Some(st) = r.stereotype() {
                text = st.to_string();
            }
        }
        let mut line = e.line().cloned().unwrap_or_default();
        line.a.element = end("tail");
        line.b.element = end("head");
        line.smart = pts.len() <= 2;
        line.points = pts.clone();
        match (ty(v), m) {
            ("UMLNoteLinkView", _) | (_, None) => {
                line.dashed = true;
                line.a.arrow = false;
                line.b.arrow = false;
            }
            (_, Some(m)) if mt == "UMLAssociation" || mt == "UMLLink" || mt == "UMLConnector" => {
                let (e1, e2) = (doc.get(m, "end1"), doc.get(m, "end2"));
                if let (Some(e1), Some(e2)) = (e1, e2) {
                    // end1 is drawn at the tail unless the tail shows end2's classifier.
                    let tail_model = v
                        .get("tail")
                        .and_then(|t| doc.resolve(t))
                        .and_then(|t| doc.get(t, "model"))
                        .and_then(|t| t.get("_id"))
                        .and_then(Value::as_str);
                    fn refers(e: &Value) -> Option<&str> {
                        e.get("reference")?.get("$ref")?.as_str()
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
                    line.b.arrow = ba;
                    line.b.marker = bm;
                    line.dashed = false;
                    line.open_arrow = true;
                    line.a.label = end_label(ea);
                    line.b.label = end_label(eb);
                }
                text = s(m, "name").to_string();
            }
            (_, Some(m)) if mt == "ERDRelationship" => {
                let card = |k: &str| doc.get(m, k).map(|e| s(e, "cardinality").to_string());
                let c1 = card("end1").map(|c| if c.is_empty() { "1".into() } else { c });
                let c2 = card("end2").map(|c| if c.is_empty() { "1".into() } else { c });
                line.a.marker = crow(&c1.unwrap_or_default());
                line.b.marker = crow(&c2.unwrap_or_default());
                line.dashed = flag(m, "identifying") != Some(true);
                text = s(m, "name").to_string();
            }
            (_, Some(m)) => match rel {
                Some(Relation::Transition) => text = transition_text(doc, m),
                Some(Relation::SyncMessage | Relation::AsyncMessage | Relation::Reply) => {
                    text = message_text(m);
                }
                Some(Relation::Include | Relation::Extend) => {}
                _ => {
                    let st = named(doc, m, "stereotype");
                    let n = s(m, "name");
                    text = match (st.is_empty(), n.is_empty()) {
                        (true, _) => n.to_string(),
                        (false, true) => format!("«{st}»"),
                        (false, false) => format!("«{st}» {n}"),
                    };
                }
            },
        }
        if line.a.element.is_none() || line.b.element.is_none() {
            warnings.push(format!(
                "{}: a line has an end Cardinal could not attach",
                s(dg, "name")
            ));
        }
        e.kind = ElementKind::Line(line);
        e.text = text;
        e.style.border = build::color(s(v, "lineColor"), &["#000000"]);
        annotate(&mut e, v, m);
        if kind == DiagramKind::Sequence {
            if let Some(y) = pts.first().map(|p| p.y) {
                uml::set_message_height(&mut e, y);
            }
        }
        *d.get_mut(id).expect("placeholder") = e;
    }
    foreign_keys(doc, &mut d, &tables);
    build::spread(&mut d, grown);
    d
}

/// Foreign keys from the columns that reference a column of another table (`referenceTo`), grouped by the
/// referenced table.
fn foreign_keys(doc: &Doc, d: &mut Diagram, tables: &HashMap<&str, ElementId>) {
    for (eid, tid) in tables {
        let Some(entity) = doc.by_id.get(eid) else {
            continue;
        };
        let cols = doc.list(entity, "columns");
        let mut by_parent: Vec<(ElementId, Vec<usize>, Vec<usize>)> = Vec::new();
        for (i, c) in cols.iter().enumerate() {
            let Some(r) = doc.get(c, "referenceTo") else {
                continue;
            };
            let Some(parent) = r.get("_parent").and_then(|p| doc.resolve(p)) else {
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
                .position(|x| x.get("_id") == r.get("_id"));
            let Some(j) = j else { continue };
            match by_parent.iter_mut().find(|(p, _, _)| p == ptable) {
                Some((_, f, rf)) => {
                    f.push(i);
                    rf.push(j);
                }
                None => by_parent.push((*ptable, vec![i], vec![j])),
            }
        }
        if let Some(ElementKind::Table(t)) = d.get_mut(*tid).map(|e| &mut e.kind) {
            for (p, f, rf) in by_parent {
                t.constraints.push(Constraint {
                    kind: ConstraintKind::ForeignKey,
                    fields: f,
                    references: Some(p),
                    referenced_fields: rf,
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
        let d = &imp.pages[0].diagram;
        assert_eq!(d.kind, DiagramKind::Class);
        let animal = d
            .elements
            .iter()
            .find(|e| e.text.starts_with("Animal"))
            .unwrap();
        assert_eq!(animal.text, "Animal\n--\n- age: int\n--\n+ speak(): String");
        assert!(
            matches!(&animal.kind, ElementKind::Shape { shape } if shape == "uml_abstract_class")
        );
        assert_eq!(animal.bounds.x, 10.0);
        let lines: Vec<&Line> = d.elements.iter().filter_map(|e| e.line()).collect();
        assert_eq!(lines.len(), 2);
        let gen = lines[0];
        assert_eq!(gen.b.marker, Marker::Triangle);
        assert_eq!(gen.b.element, Some(animal.id));
        let assoc = lines[1];
        assert_eq!(assoc.a.marker, Marker::FilledDiamond);
        assert_eq!(assoc.b.label, "pets 0..*");
        assert!(imp.warnings.is_empty(), "{:?}", imp.warnings);
    }
}
