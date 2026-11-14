//! XMI 2.x (UML 2): Eclipse UML2 and Papyrus `.uml`, Enterprise Architect, MagicDraw, Modelio, Visual
//! Paradigm and StarUML exports.
//!
//! Elements carry `xmi:id` and `xmi:type="uml:Class"`; the tag is the property that holds them
//! (`packagedElement`, `ownedAttribute`). References are attributes with space-separated ids
//! (`memberEnd="a b"`) or child tags with `xmi:idref`, and library types are `href`s
//! (`...UMLPrimitiveTypes.library.uml#String`). Applied stereotypes are separate elements, outside the UML
//! namespace, that point at their element with `base_Class="id"`.
//!
//! Diagram geometry is read from UML DI (`umldi:UMLShape` with `dc:Bounds`) and from Enterprise Architect's
//! `xmi:Extension` (`geometry="Left=..;Top=..;Right=..;Bottom=.."`). Other tools keep their layout in files of
//! their own; their models are laid out automatically.

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_legacy::xml::XmlNode;

use crate::model::{draw, EdgeView, El, End, Feature, Model, NodeView, Param};
use crate::Page;

fn id(n: &XmlNode) -> Option<&str> {
    n.attr("xmi:id")
        .or_else(|| n.attr("xmi.id"))
        .or_else(|| n.attr("id"))
}

/// The metaclass: `xmi:type="uml:Class"`, or the tag of a root element (`uml:Model`).
fn metaclass(n: &XmlNode) -> Option<&str> {
    let t = n.attr("xmi:type").or_else(|| n.attr("xsi:type"));
    match t {
        Some(t) => t
            .split_once(':')
            .filter(|(ns, _)| ns.eq_ignore_ascii_case("uml"))
            .map(|(_, k)| k),
        None => n.name.strip_prefix("uml:").or(match n.name.as_str() {
            "ownedAttribute" | "ownedEnd" => Some("Property"),
            "ownedOperation" => Some("Operation"),
            "ownedParameter" => Some("Parameter"),
            "ownedLiteral" => Some("EnumerationLiteral"),
            "generalization" => Some("Generalization"),
            "interfaceRealization" => Some("InterfaceRealization"),
            "ownedComment" => Some("Comment"),
            _ => None,
        }),
    }
}

/// Ids of reference property `key`: the attribute, or the `xmi:idref`/`href` of child tags named `key`.
fn refs(n: &XmlNode, key: &str) -> Vec<String> {
    if let Some(v) = n.attr(key) {
        return v.split_whitespace().map(str::to_string).collect();
    }
    n.children
        .iter()
        .filter(|c| c.name == key)
        .filter_map(|c| {
            c.attr("xmi:idref")
                .or_else(|| c.attr("xmi.idref"))
                .map(str::to_string)
                .or_else(|| c.attr("href").map(str::to_string))
        })
        .collect()
}

fn first(n: &XmlNode, key: &str) -> Option<String> {
    refs(n, key).into_iter().next()
}

fn text(n: &XmlNode, key: &str) -> String {
    n.attr(key)
        .map(str::to_string)
        .or_else(|| n.child(key).map(|c| c.text.trim().to_string()))
        .unwrap_or_default()
}

/// The value of a value specification child (`defaultValue`, `lowerValue`, `specification`).
fn value(n: &XmlNode, key: &str) -> Option<String> {
    let c = n.child(key)?;
    c.attr("value")
        .map(str::to_string)
        .or_else(|| c.child("body").map(|b| b.text.trim().to_string()))
        .or_else(|| c.attr("body").map(str::to_string))
        .or_else(|| c.attr("name").map(str::to_string))
        .or(Some(String::new()))
}

fn multiplicity(n: &XmlNode) -> String {
    let lo = value(n, "lowerValue").map(|v| if v.is_empty() { "0".into() } else { v });
    let hi = value(n, "upperValue").map(|v| match v.as_str() {
        "" => "0".to_string(),
        "-1" => "*".to_string(),
        _ => v,
    });
    match (lo, hi) {
        (None, None) => String::new(),
        (Some(l), Some(h)) if l == h => h,
        (Some(l), Some(h)) => format!("{l}..{h}"),
        (None, Some(h)) => {
            if h == "1" {
                String::new()
            } else {
                format!("1..{h}")
            }
        }
        (Some(l), None) => {
            if l == "1" {
                String::new()
            } else {
                format!("{l}..1")
            }
        }
    }
}

/// A type reference: an id in the model, or the name at the end of a library `href`.
fn type_of(n: &XmlNode) -> (Option<String>, String) {
    match first(n, "type") {
        Some(t) if t.contains('#') => (None, t.rsplit('#').next().unwrap_or("").to_string()),
        Some(t) => (Some(t), String::new()),
        None => (None, String::new()),
    }
}

/// What the second pass needs about properties and message ends.
#[derive(Default)]
struct Pass {
    /// Property id → (participant type, name, multiplicity, aggregation, owned by a classifier).
    props: HashMap<String, (Option<String>, String, String, String, bool, String)>,
    /// Occurrence id → covered lifeline.
    covered: HashMap<String, String>,
    /// Navigable owned ends listed by associations.
    navigable: Vec<String>,
    /// Element id → names of stereotypes applied to it.
    stereotypes: HashMap<String, Vec<String>>,
    /// Event id → name, for triggers.
    events: HashMap<String, String>,
    /// Lifeline id → represented property id.
    represents: HashMap<String, String>,
}

/// Reads the UML model of an XMI 2 document.
pub fn read_model(doc: &XmlNode) -> Model {
    let mut m = Model::default();
    let mut pass = Pass::default();
    walk(doc, None, &mut m, &mut pass);
    let Pass {
        props,
        covered,
        navigable,
        stereotypes,
        events,
        represents,
    } = pass;
    let type_names: HashMap<String, String> = m
        .elems
        .iter()
        .map(|(k, e)| (k.clone(), e.name.clone()))
        .collect();
    for e in m.elems.values_mut() {
        if let Some(st) = stereotypes.get(&e.id) {
            for s in st {
                if !e.stereotypes.contains(s) {
                    e.stereotypes.push(s.clone());
                }
            }
        }
        if e.kind == "Association" || e.kind == "AssociationClass" || e.kind == "CommunicationPath"
        {
            let member: Vec<String> = e
                .ends
                .iter()
                .filter_map(|x| x.participant.clone())
                .collect();
            e.ends = member
                .iter()
                .map(|p| match props.get(p) {
                    Some((t, name, mult, agg, owned_by_class, vis)) => End {
                        participant: t.clone(),
                        name: name.clone(),
                        multiplicity: mult.clone(),
                        aggregation: agg.clone(),
                        navigable: Some(*owned_by_class || navigable.contains(p)),
                        visibility: vis.clone(),
                    },
                    None => End::default(),
                })
                .collect();
        }
        if e.kind == "Message" {
            e.source = e.source.as_ref().and_then(|s| covered.get(s)).cloned();
            e.target = e.target.as_ref().and_then(|s| covered.get(s)).cloned();
        }
        if e.kind == "Lifeline" {
            if let Some(p) = represents.get(&e.id) {
                e.classifier = props
                    .get(p)
                    .and_then(|x| x.0.clone())
                    .or_else(|| Some(p.clone()));
            }
        }
        if let Some(t) = e.trigger.strip_prefix('#') {
            e.trigger = events.get(t).cloned().unwrap_or_default();
        }
        // Types outside the model (tool libraries) are named by their id: `EAJava_int`, `String_id`.
        let fix = |r: &mut Option<String>, name: &mut String| {
            if let Some(t) = r.as_ref() {
                if !type_names.contains_key(t) && name.is_empty() {
                    *name = t
                        .trim_start_matches("EAJava_")
                        .trim_start_matches("EAnone_")
                        .trim_start_matches("EAC++_")
                        .trim_start_matches("EAC#_")
                        .to_string();
                    if name.len() > 30 || name.starts_with('_') {
                        name.clear();
                    }
                    *r = None;
                }
            }
        };
        for f in e.attributes.iter_mut() {
            fix(&mut f.type_ref, &mut f.type_name);
        }
        for o in e.operations.iter_mut() {
            for p in o.params.iter_mut() {
                fix(&mut p.type_ref, &mut p.type_name);
            }
        }
    }
    m
}

fn walk(n: &XmlNode, owner: Option<&str>, m: &mut Model, pass: &mut Pass) {
    // Applied stereotypes: `<Profile:Name base_Class="id"/>`.
    if !n.name.starts_with("uml:") && !n.name.starts_with("xmi:") && n.name.contains(':') {
        let st = n.name.rsplit(':').next().unwrap_or("").to_string();
        for (k, v) in &n.attrs {
            if k.starts_with("base_") {
                pass.stereotypes
                    .entry(v.clone())
                    .or_default()
                    .push(st.clone());
            }
        }
    }
    let mut here = owner.map(str::to_string);
    if let (Some(i), Some(kind)) = (id(n), metaclass(n)) {
        let i = i.to_string();
        let kind = kind.to_string();
        match kind.as_str() {
            "Property" | "Port" | "ExtensionEnd" => {
                let (t, _) = type_of(n);
                let owned_by_class = owner.and_then(|o| m.get(o)).is_some_and(|o| {
                    !matches!(o.kind.as_str(), "Association" | "AssociationClass")
                }) || n.name == "ownedAttribute";
                pass.props.insert(
                    i.clone(),
                    (
                        t,
                        text(n, "name"),
                        multiplicity(n),
                        n.attr("aggregation").unwrap_or("none").to_string(),
                        owned_by_class && n.attr("association").is_some(),
                        n.attr("visibility").unwrap_or("").to_string(),
                    ),
                );
            }
            "MessageOccurrenceSpecification"
            | "OccurrenceSpecification"
            | "ExecutionOccurrenceSpecification"
            | "DestructionOccurrenceSpecification"
            | "Gate" => {
                if let Some(c) = first(n, "covered") {
                    pass.covered.insert(i.clone(), c);
                }
            }
            k if k.ends_with("Event") => {
                let name = text(n, "name");
                let name = if name.is_empty() {
                    first(n, "operation")
                        .or_else(|| first(n, "signal"))
                        .unwrap_or_default()
                } else {
                    name
                };
                pass.events.insert(i.clone(), name);
            }
            "Lifeline" => {
                if let Some(r) = first(n, "represents") {
                    pass.represents.insert(i.clone(), r);
                }
            }
            _ => {}
        }
        if let Some(e) = element(n, &i, &kind, owner) {
            if kind == "Association" {
                pass.navigable.extend(refs(n, "navigableOwnedEnd"));
            }
            here = Some(i.clone());
            m.add(e);
        }
    }
    for c in &n.children {
        // Extensions hold tool data, including diagrams, not model elements.
        if c.name == "xmi:Extension"
            || c.name.starts_with("umldi:")
            || c.name.starts_with("notation:")
        {
            continue;
        }
        walk(c, here.as_deref(), m, pass);
    }
}

fn feature(n: &XmlNode) -> Feature {
    let (type_ref, type_name) = type_of(n);
    Feature {
        id: id(n).unwrap_or("").to_string(),
        visibility: n.attr("visibility").unwrap_or("").to_string(),
        name: text(n, "name"),
        type_ref,
        type_name,
        multiplicity: multiplicity(n),
        default: value(n, "defaultValue").unwrap_or_default(),
        is_static: n.attr("isStatic") == Some("true"),
        is_abstract: n.attr("isAbstract") == Some("true"),
        params: n
            .children
            .iter()
            .filter(|c| c.name == "ownedParameter")
            .map(|p| {
                let (type_ref, type_name) = type_of(p);
                Param {
                    direction: p.attr("direction").unwrap_or("in").to_string(),
                    name: text(p, "name"),
                    type_ref,
                    type_name,
                }
            })
            .collect(),
    }
}

/// The model element for a tag, or `None` for kinds that are only read as parts of others.
fn element(n: &XmlNode, i: &str, kind: &str, owner: Option<&str>) -> Option<El> {
    let skip = matches!(
        kind,
        "Property"
            | "Port"
            | "Operation"
            | "Parameter"
            | "EnumerationLiteral"
            | "LiteralInteger"
            | "LiteralUnlimitedNatural"
            | "LiteralString"
            | "LiteralBoolean"
            | "LiteralNull"
            | "LiteralReal"
            | "OpaqueExpression"
            | "Constraint"
            | "Slot"
            | "InstanceValue"
            | "Region"
            | "Trigger"
            | "MessageOccurrenceSpecification"
            | "OccurrenceSpecification"
            | "ExecutionOccurrenceSpecification"
            | "BehaviorExecutionSpecification"
            | "ActionExecutionSpecification"
            | "InteractionOperand"
            | "Gate"
            | "ExtensionEnd"
            | "Extension"
            | "ProfileApplication"
            | "PackageImport"
            | "ElementImport"
            | "Image"
            | "Stereotype"
    ) || kind.ends_with("Event");
    if skip {
        return None;
    }
    let mut e = El {
        id: i.to_string(),
        kind: match kind {
            "Model" | "Profile" => "Package".to_string(),
            k => k.to_string(),
        },
        name: text(n, "name"),
        owner: owner.map(str::to_string),
        is_abstract: n.attr("isAbstract") == Some("true"),
        ..El::default()
    };
    for c in &n.children {
        match c.name.as_str() {
            "ownedAttribute" if metaclass(c).unwrap_or("Property") == "Property" => {
                // Association ends owned by the class are drawn as the association, not as attributes.
                if c.attr("association").is_none() {
                    e.attributes.push(feature(c));
                }
            }
            "ownedOperation" => e.operations.push(feature(c)),
            "ownedLiteral" => e.literals.push(text(c, "name")),
            "ownedComment" if e.doc.is_empty() && kind != "Comment" => e.doc = text(c, "body"),
            "slot" => {
                let name = first(c, "definingFeature").unwrap_or_default();
                let v = value(c, "value").unwrap_or_default();
                e.slots.push(if v.is_empty() {
                    name
                } else {
                    format!("{name} = {v}")
                });
            }
            _ => {}
        }
    }
    match kind {
        "Association" | "AssociationClass" | "CommunicationPath" => {
            // Filled in from the member ends' properties in the second pass.
            e.ends = refs(n, "memberEnd")
                .into_iter()
                .map(|p| End {
                    participant: Some(p),
                    ..End::default()
                })
                .collect();
        }
        "Generalization" => {
            e.source = owner.map(str::to_string);
            e.target = first(n, "general");
        }
        "InterfaceRealization" => {
            e.source = first(n, "client").or_else(|| owner.map(str::to_string));
            e.target = first(n, "contract").or_else(|| first(n, "supplier"));
        }
        "Dependency"
        | "Usage"
        | "Abstraction"
        | "Realization"
        | "Substitution"
        | "ComponentRealization" => {
            e.source = first(n, "client").or_else(|| owner.map(str::to_string));
            e.target = first(n, "supplier").or_else(|| first(n, "contract"));
        }
        "Include" => {
            e.source = owner.map(str::to_string);
            e.target = first(n, "addition");
        }
        "Extend" => {
            e.source = owner.map(str::to_string);
            e.target = first(n, "extendedCase");
        }
        "InformationFlow" => {
            e.source = first(n, "informationSource");
            e.target = first(n, "informationTarget");
        }
        "Transition" | "ControlFlow" | "ObjectFlow" => {
            e.source = first(n, "source");
            e.target = first(n, "target");
            let rule = n
                .children
                .iter()
                .find(|c| c.name == "ownedRule" || c.name == "guard")
                .and_then(|g| {
                    value(g, "specification").or_else(|| g.attr("body").map(str::to_string))
                });
            e.guard = rule.unwrap_or_default();
            if let Some(t) = n.children.iter().find(|c| c.name == "trigger") {
                e.trigger = first(t, "event")
                    .map(|ev| format!("#{ev}"))
                    .unwrap_or_else(|| text(t, "name"));
            }
            if let Some(eff) = n.child("effect") {
                e.effect = text(eff, "name");
            }
        }
        "Message" => {
            e.source = first(n, "sendEvent");
            e.target = first(n, "receiveEvent");
            e.sort = n.attr("messageSort").unwrap_or("synchCall").to_string();
        }
        "Pseudostate" => e.sort = n.attr("kind").unwrap_or("initial").to_string(),
        "InstanceSpecification" => e.classifier = first(n, "classifier"),
        "Comment" => {
            e.doc = text(n, "body");
            e.annotated = refs(n, "annotatedElement");
        }
        "CombinedFragment" => e.name = n.attr("interactionOperator").unwrap_or("seq").to_string(),
        _ => {}
    }
    Some(e)
}

/// The diagrams stored in the document, from UML DI or Enterprise Architect's extension.
pub fn diagram_pages(doc: &XmlNode, m: &Model, warnings: &mut Vec<String>) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut di = Vec::new();
    find_tags(
        doc,
        &|n| {
            n.name == "umldi:UMLDiagram"
                || n.attr("xmi:type")
                    .is_some_and(|t| t.starts_with("umldi:UML") && t.ends_with("Diagram"))
        },
        &mut di,
    );
    for dg in di {
        pages.push(di_page(dg, m, warnings));
    }
    let mut ea = Vec::new();
    find_tags(
        doc,
        &|n| n.name == "diagram" && n.child("elements").is_some(),
        &mut ea,
    );
    for dg in ea {
        pages.push(ea_page(dg, m, warnings));
    }
    pages
}

fn find_tags<'a>(n: &'a XmlNode, pred: &dyn Fn(&XmlNode) -> bool, out: &mut Vec<&'a XmlNode>) {
    for c in &n.children {
        if pred(c) {
            out.push(c);
        } else {
            find_tags(c, pred, out);
        }
    }
}

fn kind_named(t: &str) -> DiagramKind {
    let t = t.to_ascii_lowercase();
    if t.contains("use") && t.contains("case") {
        DiagramKind::UseCase
    } else if t.contains("sequence") {
        DiagramKind::Sequence
    } else if t.contains("state") {
        DiagramKind::State
    } else if t.contains("activity") {
        DiagramKind::Activity
    } else {
        DiagramKind::Class
    }
}

fn num(n: &XmlNode, k: &str) -> f32 {
    n.attr(k).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

/// A UML DI diagram: `UMLShape`s with `bounds` and `UMLEdge`s with `waypoint`s, both pointing at their model
/// element.
fn di_page(dg: &XmlNode, m: &Model, warnings: &mut Vec<String>) -> Page {
    let name = dg.attr("name").unwrap_or("").to_string();
    let kind = kind_named(dg.attr("xmi:type").unwrap_or(&dg.name));
    let mut nodes = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut edges_raw = Vec::new();
    let mut all = Vec::new();
    fn nested<'a>(n: &'a XmlNode, out: &mut Vec<&'a XmlNode>) {
        for c in &n.children {
            if c.attr("xmi:type")
                .is_some_and(|t| t == "umldi:UMLShape" || t == "umldi:UMLEdge")
            {
                out.push(c);
            }
            nested(c, out);
        }
    }
    nested(dg, &mut all);
    for s in all {
        if s.attr("xmi:type") == Some("umldi:UMLEdge") {
            edges_raw.push(s);
            continue;
        }
        let Some(b) = s.child("bounds") else { continue };
        let model = first(s, "modelElement").filter(|i| m.get(i).is_some());
        if model.is_none() {
            continue;
        }
        if let Some(i) = id(s) {
            index.insert(i.to_string(), nodes.len());
        }
        nodes.push(NodeView {
            model,
            rect: Rect::new(num(b, "x"), num(b, "y"), num(b, "width"), num(b, "height")),
            ..NodeView::default()
        });
    }
    let edges = edges_raw
        .into_iter()
        .map(|e| EdgeView {
            model: first(e, "modelElement").filter(|i| m.get(i).is_some()),
            from: first(e, "source").and_then(|s| index.get(&s).copied()),
            to: first(e, "target").and_then(|s| index.get(&s).copied()),
            points: e
                .children
                .iter()
                .filter(|w| w.name == "waypoint")
                .map(|w| Point::new(num(w, "x"), num(w, "y")))
                .collect(),
            ..EdgeView::default()
        })
        .collect::<Vec<_>>();
    Page {
        name: name.clone(),
        diagram: draw(m, kind, &name, &nodes, &edges, warnings),
    }
}

/// `Left=10;Top=20;...` as a map.
fn geometry(g: &str) -> HashMap<&str, f32> {
    g.split(';')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            Some((k.trim(), v.trim().parse().ok()?))
        })
        .collect()
}

/// An Enterprise Architect diagram: elements with `geometry` and the `subject` they show. Connectors are drawn
/// between the elements their relations join.
fn ea_page(dg: &XmlNode, m: &Model, warnings: &mut Vec<String>) -> Page {
    let props = dg.child("properties");
    let name = props.and_then(|p| p.attr("name")).unwrap_or("").to_string();
    let kind = kind_named(props.and_then(|p| p.attr("type")).unwrap_or(""));
    let mut nodes = Vec::new();
    let mut by_model: HashMap<String, usize> = HashMap::new();
    let mut edge_ids = Vec::new();
    for el in dg
        .child("elements")
        .map(|e| e.children.as_slice())
        .unwrap_or(&[])
    {
        let Some(subject) = el.attr("subject") else {
            continue;
        };
        let g = geometry(el.attr("geometry").unwrap_or(""));
        if let (Some(l), Some(t), Some(r), Some(b)) =
            (g.get("Left"), g.get("Top"), g.get("Right"), g.get("Bottom"))
        {
            if m.get(subject).is_some() {
                by_model.insert(subject.to_string(), nodes.len());
                nodes.push(NodeView {
                    model: Some(subject.to_string()),
                    rect: Rect::new(*l, t.abs().min(b.abs()), r - l, (b.abs() - t.abs()).abs()),
                    ..NodeView::default()
                });
            }
        } else if m.get(subject).is_some() {
            edge_ids.push(subject.to_string());
        }
    }
    // EA lists only some connectors; draw every relation between two elements on the diagram.
    for e in m.order.iter().filter_map(|i| m.get(i)) {
        if crate::model::is_relation(&e.kind) && !edge_ids.contains(&e.id) {
            let (a, b) = ends_of(e);
            if a.is_some_and(|a| by_model.contains_key(&a))
                && b.is_some_and(|b| by_model.contains_key(&b))
            {
                edge_ids.push(e.id.clone());
            }
        }
    }
    let edges = edge_ids
        .iter()
        .filter_map(|i| m.get(i))
        .map(|e| {
            let (a, b) = ends_of(e);
            EdgeView {
                model: Some(e.id.clone()),
                from: a.and_then(|a| by_model.get(&a).copied()),
                to: b.and_then(|b| by_model.get(&b).copied()),
                ..EdgeView::default()
            }
        })
        .collect::<Vec<_>>();
    Page {
        name: name.clone(),
        diagram: draw(m, kind, &name, &nodes, &edges, warnings),
    }
}

fn ends_of(e: &El) -> (Option<String>, Option<String>) {
    if e.ends.len() >= 2 {
        (e.ends[0].participant.clone(), e.ends[1].participant.clone())
    } else {
        (e.source.clone(), e.target.clone())
    }
}
