//! XMI 2.x (UML 2): Eclipse UML2 and Papyrus `.uml`, Enterprise Architect, MagicDraw, Modelio, Visual
//! Paradigm and StarUML exports.
//!
//! Elements carry `xmi:id` and `xmi:type="uml:Class"`; the tag is the property that holds them
//! (`packagedElement`, `ownedAttribute`). References are attributes with space-separated ids
//! (`memberEnd="a b"`) or child tags with `xmi:idref`, and library types are `href`s
//! (`...UMLPrimitiveTypes.library.uml#String`). Applied stereotypes are separate elements, outside the UML
//! namespace, that point at their element with `base_Class="id"`.
//!
//! Diagram geometry is read from UML DI (`umldi:UMLShape` with `dc:Bounds`); Enterprise Architect's own
//! diagrams are read by [`crate::ea_xmi`]. Other tools keep their layout in files of their own; their models are
//! laid out automatically.

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_readers::xml::XmlNode;

use crate::model::{draw, EdgeView, El, End, Feature, Model, NodeView, Param};
use crate::{build, ea_xmi, Page};

pub(crate) fn id(node: &XmlNode) -> Option<&str> {
    node.attr("xmi:id")
        .or_else(|| node.attr("xmi.id"))
        .or_else(|| node.attr("id"))
}

/// The metaclass: `xmi:type="uml:Class"`, or the tag of a root element (`uml:Model`).
fn metaclass(node: &XmlNode) -> Option<&str> {
    let type_attr = node.attr("xmi:type").or_else(|| node.attr("xsi:type"));
    match type_attr {
        Some(type_attr) => type_attr
            .split_once(':')
            .filter(|(ns, _)| ns.eq_ignore_ascii_case("uml"))
            .map(|(_, k)| k),
        None => node.name.strip_prefix("uml:").or(match node.name.as_str() {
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
fn refs(node: &XmlNode, key: &str) -> Vec<String> {
    if let Some(text) = node.attr(key) {
        return text.split_whitespace().map(str::to_string).collect();
    }
    node.children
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

fn first(node: &XmlNode, key: &str) -> Option<String> {
    refs(node, key).into_iter().next()
}

fn text(node: &XmlNode, key: &str) -> String {
    node.attr(key)
        .map(str::to_string)
        .or_else(|| node.child(key).map(|c| c.text.trim().to_string()))
        .unwrap_or_default()
}

/// The value of a value specification child (`defaultValue`, `lowerValue`, `specification`).
fn value(parent: &XmlNode, key: &str) -> Option<String> {
    let node = parent.child(key)?;
    node.attr("value")
        .map(str::to_string)
        .or_else(|| node.child("body").map(|b| b.text.trim().to_string()))
        .or_else(|| node.attr("body").map(str::to_string))
        .or_else(|| node.attr("name").map(str::to_string))
        .or(Some(String::new()))
}

/// A value specification without a value is the literal's default, 0.
fn multiplicity(node: &XmlNode) -> String {
    let bound = |key: &str| value(node, key).map(|v| if v.is_empty() { "0".into() } else { v });
    build::multiplicity(
        bound("lowerValue").as_deref(),
        bound("upperValue").as_deref(),
    )
}

/// A type reference: an id in the model, or the name at the end of a library `href`.
fn type_of(node: &XmlNode) -> (Option<String>, String) {
    match first(node, "type") {
        Some(reference) if reference.contains('#') => {
            (None, reference.rsplit('#').next().unwrap_or("").to_string())
        }
        Some(reference) => (Some(reference), String::new()),
        None => (None, String::new()),
    }
}

/// What the second pass needs about properties and message ends.
#[derive(Default)]
struct Pass {
    /// Property id → (participant type, name, multiplicity, aggregation, owned by a classifier).
    props: HashMap<String, (Option<String>, String, String, String, bool)>,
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
    let mut model = Model::default();
    let mut pass = Pass::default();
    walk(doc, None, &mut model, &mut pass);
    let Pass {
        props,
        covered,
        navigable,
        stereotypes,
        events,
        represents,
    } = pass;
    let type_names: HashMap<String, String> = model
        .elems
        .iter()
        .map(|(k, e)| (k.clone(), e.name.clone()))
        .collect();
    for element in model.elems.values_mut() {
        if let Some(st) = stereotypes.get(&element.id) {
            for stereotype in st {
                if !element.stereotypes.contains(stereotype) {
                    element.stereotypes.push(stereotype.clone());
                }
            }
        }
        if element.kind == "Association"
            || element.kind == "AssociationClass"
            || element.kind == "CommunicationPath"
        {
            let member: Vec<String> = element
                .ends
                .iter()
                .filter_map(|x| x.participant.clone())
                .collect();
            element.ends = member
                .iter()
                .map(|p| match props.get(p) {
                    Some((participant, name, mult, agg, owned_by_class)) => End {
                        participant: participant.clone(),
                        name: name.clone(),
                        multiplicity: mult.clone(),
                        aggregation: agg.clone(),
                        navigable: Some(*owned_by_class || navigable.contains(p)),
                    },
                    None => End::default(),
                })
                .collect();
        }
        if element.kind == "Message" {
            element.source = element
                .source
                .as_ref()
                .and_then(|s| covered.get(s))
                .cloned();
            element.target = element
                .target
                .as_ref()
                .and_then(|s| covered.get(s))
                .cloned();
        }
        if element.kind == "Lifeline" {
            if let Some(property) = represents.get(&element.id) {
                element.classifier = props
                    .get(property)
                    .and_then(|x| x.0.clone())
                    .or_else(|| Some(property.clone()));
            }
        }
        if let Some(trigger) = element.trigger.strip_prefix('#') {
            element.trigger = events.get(trigger).cloned().unwrap_or_default();
        }
        // Types outside the model (tool libraries) are named by their id: `EAJava_int`, `String_id`.
        let fix = |type_ref: &mut Option<String>, name: &mut String| {
            if let Some(text) = type_ref.as_ref() {
                if !type_names.contains_key(text) && name.is_empty() {
                    *name = ea_xmi::library_type(text).to_string();
                    if name.len() > 30 || name.starts_with('_') {
                        name.clear();
                    }
                    *type_ref = None;
                }
            }
        };
        for attribute in element.attributes.iter_mut() {
            fix(&mut attribute.type_ref, &mut attribute.type_name);
        }
        for operation in element.operations.iter_mut() {
            for param in operation.params.iter_mut() {
                fix(&mut param.type_ref, &mut param.type_name);
            }
        }
    }
    model
}

fn walk(node: &XmlNode, owner: Option<&str>, model: &mut Model, pass: &mut Pass) {
    // Applied stereotypes: `<Profile:Name base_Class="id"/>`.
    if !node.name.starts_with("uml:") && !node.name.starts_with("xmi:") && node.name.contains(':') {
        let st = node.name.rsplit(':').next().unwrap_or("").to_string();
        for (k, v) in &node.attrs {
            if k.starts_with("base_") {
                pass.stereotypes
                    .entry(v.clone())
                    .or_default()
                    .push(st.clone());
            }
        }
    }
    let mut here = owner.map(str::to_string);
    if let (Some(element_id), Some(kind)) = (id(node), metaclass(node)) {
        let element_id = element_id.to_string();
        let kind = kind.to_string();
        match kind.as_str() {
            "Property" | "Port" | "ExtensionEnd" => {
                let (participant, _) = type_of(node);
                let owned_by_class = owner.and_then(|o| model.get(o)).is_some_and(|o| {
                    !matches!(o.kind.as_str(), "Association" | "AssociationClass")
                }) || node.name == "ownedAttribute";
                pass.props.insert(
                    element_id.clone(),
                    (
                        participant,
                        text(node, "name"),
                        multiplicity(node),
                        node.attr("aggregation").unwrap_or("none").to_string(),
                        owned_by_class && node.attr("association").is_some(),
                    ),
                );
            }
            "MessageOccurrenceSpecification"
            | "OccurrenceSpecification"
            | "ExecutionOccurrenceSpecification"
            | "DestructionOccurrenceSpecification"
            | "Gate" => {
                if let Some(lifeline) = first(node, "covered") {
                    pass.covered.insert(element_id.clone(), lifeline);
                }
            }
            event if event.ends_with("Event") => {
                let name = text(node, "name");
                let name = if name.is_empty() {
                    first(node, "operation")
                        .or_else(|| first(node, "signal"))
                        .unwrap_or_default()
                } else {
                    name
                };
                pass.events.insert(element_id.clone(), name);
            }
            "Lifeline" => {
                if let Some(text) = first(node, "represents") {
                    pass.represents.insert(element_id.clone(), text);
                }
            }
            _ => {}
        }
        if let Some(el) = element(node, &element_id, &kind, owner) {
            if kind == "Association" {
                pass.navigable.extend(refs(node, "navigableOwnedEnd"));
            }
            here = Some(element_id.clone());
            model.add(el);
        }
    }
    for child in &node.children {
        // Extensions hold tool data, including diagrams, not model elements.
        if child.name == "xmi:Extension"
            || child.name.starts_with("umldi:")
            || child.name.starts_with("notation:")
        {
            continue;
        }
        walk(child, here.as_deref(), model, pass);
    }
}

fn feature(node: &XmlNode) -> Feature {
    let (type_ref, type_name) = type_of(node);
    Feature {
        id: id(node).unwrap_or("").to_string(),
        visibility: node.attr("visibility").unwrap_or("").to_string(),
        name: text(node, "name"),
        type_ref,
        type_name,
        multiplicity: multiplicity(node),
        default: value(node, "defaultValue").unwrap_or_default(),
        is_static: node.attr("isStatic") == Some("true"),
        is_abstract: node.attr("isAbstract") == Some("true"),
        params: node
            .children
            .iter()
            .filter(|c| c.name == "ownedParameter")
            .map(|param| {
                let (type_ref, type_name) = type_of(param);
                Param {
                    direction: param.attr("direction").unwrap_or("in").to_string(),
                    name: text(param, "name"),
                    type_ref,
                    type_name,
                }
            })
            .collect(),
    }
}

/// The model element for a tag, or `None` for kinds that are only read as parts of others.
fn element(node: &XmlNode, element_id: &str, kind: &str, owner: Option<&str>) -> Option<El> {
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
    let mut el = El {
        id: element_id.to_string(),
        kind: match kind {
            "Model" | "Profile" => "Package".to_string(),
            other => other.to_string(),
        },
        name: text(node, "name"),
        owner: owner.map(str::to_string),
        is_abstract: node.attr("isAbstract") == Some("true"),
        ..El::default()
    };
    for child in &node.children {
        match child.name.as_str() {
            "ownedAttribute" if metaclass(child).unwrap_or("Property") == "Property" => {
                // Association ends owned by the class are drawn as the association, not as attributes.
                if child.attr("association").is_none() {
                    el.attributes.push(feature(child));
                }
            }
            "ownedOperation" => el.operations.push(feature(child)),
            "ownedLiteral" => el.literals.push(text(child, "name")),
            "ownedComment" if el.doc.is_empty() && kind != "Comment" => {
                el.doc = text(child, "body")
            }
            "slot" => {
                let name = first(child, "definingFeature").unwrap_or_default();
                let slot_value = value(child, "value").unwrap_or_default();
                el.slots.push(if slot_value.is_empty() {
                    name
                } else {
                    format!("{name} = {slot_value}")
                });
            }
            _ => {}
        }
    }
    match kind {
        "Association" | "AssociationClass" | "CommunicationPath" => {
            // Filled in from the member ends' properties in the second pass.
            el.ends = refs(node, "memberEnd")
                .into_iter()
                .map(|p| End {
                    participant: Some(p),
                    ..End::default()
                })
                .collect();
        }
        "Generalization" => {
            el.source = owner.map(str::to_string);
            el.target = first(node, "general");
        }
        "InterfaceRealization" => {
            el.source = first(node, "client").or_else(|| owner.map(str::to_string));
            el.target = first(node, "contract").or_else(|| first(node, "supplier"));
        }
        "Dependency"
        | "Usage"
        | "Abstraction"
        | "Realization"
        | "Substitution"
        | "ComponentRealization" => {
            el.source = first(node, "client").or_else(|| owner.map(str::to_string));
            el.target = first(node, "supplier").or_else(|| first(node, "contract"));
        }
        "Include" => {
            el.source = owner.map(str::to_string);
            el.target = first(node, "addition");
        }
        "Extend" => {
            el.source = owner.map(str::to_string);
            el.target = first(node, "extendedCase");
        }
        "InformationFlow" => {
            el.source = first(node, "informationSource");
            el.target = first(node, "informationTarget");
        }
        "Transition" | "ControlFlow" | "ObjectFlow" => {
            el.source = first(node, "source");
            el.target = first(node, "target");
            let rule = node
                .children
                .iter()
                .find(|c| c.name == "ownedRule" || c.name == "guard")
                .and_then(|g| {
                    value(g, "specification").or_else(|| g.attr("body").map(str::to_string))
                });
            el.guard = rule.unwrap_or_default();
            if let Some(trigger) = node.children.iter().find(|c| c.name == "trigger") {
                el.trigger = first(trigger, "event")
                    .map(|ev| format!("#{ev}"))
                    .unwrap_or_else(|| text(trigger, "name"));
            }
            if let Some(eff) = node.child("effect") {
                el.effect = text(eff, "name");
            }
        }
        "Message" => {
            el.source = first(node, "sendEvent");
            el.target = first(node, "receiveEvent");
            el.sort = node.attr("messageSort").unwrap_or("synchCall").to_string();
        }
        "Pseudostate" => el.sort = node.attr("kind").unwrap_or("initial").to_string(),
        "InstanceSpecification" => el.classifier = first(node, "classifier"),
        "Comment" => {
            el.doc = text(node, "body");
            el.annotated = refs(node, "annotatedElement");
        }
        "CombinedFragment" => {
            el.name = node
                .attr("interactionOperator")
                .unwrap_or("seq")
                .to_string()
        }
        _ => {}
    }
    Some(el)
}

/// The UML DI diagrams stored in the document.
pub fn diagram_pages(doc: &XmlNode, model: &Model, warnings: &mut Vec<String>) -> Vec<Page> {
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
        pages.push(di_page(dg, model, warnings));
    }
    pages
}

pub(crate) fn find_tags<'a>(
    node: &'a XmlNode,
    pred: &dyn Fn(&XmlNode) -> bool,
    out: &mut Vec<&'a XmlNode>,
) {
    for child in &node.children {
        if pred(child) {
            out.push(child);
        } else {
            find_tags(child, pred, out);
        }
    }
}

fn num(node: &XmlNode, text: &str) -> f32 {
    node.attr(text).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

/// A UML DI diagram: `UMLShape`s with `bounds` and `UMLEdge`s with `waypoint`s, both pointing at their model
/// element.
fn di_page(dg: &XmlNode, model: &Model, warnings: &mut Vec<String>) -> Page {
    let name = dg.attr("name").unwrap_or("").to_string();
    let kind = build::kind_from_name(dg.attr("xmi:type").unwrap_or(&dg.name))
        .unwrap_or(DiagramKind::Class);
    let mut nodes = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut edges_raw = Vec::new();
    let mut all = Vec::new();
    fn nested<'a>(node: &'a XmlNode, out: &mut Vec<&'a XmlNode>) {
        for child in &node.children {
            if child
                .attr("xmi:type")
                .is_some_and(|t| t == "umldi:UMLShape" || t == "umldi:UMLEdge")
            {
                out.push(child);
            }
            nested(child, out);
        }
    }
    nested(dg, &mut all);
    for shape in all {
        if shape.attr("xmi:type") == Some("umldi:UMLEdge") {
            edges_raw.push(shape);
            continue;
        }
        let Some(node) = shape.child("bounds") else {
            continue;
        };
        let element_id = first(shape, "modelElement").filter(|i| model.get(i).is_some());
        if element_id.is_none() {
            continue;
        }
        if let Some(text) = id(shape) {
            index.insert(text.to_string(), nodes.len());
        }
        nodes.push(NodeView {
            model: element_id,
            rect: Rect::new(
                num(node, "x"),
                num(node, "y"),
                num(node, "width"),
                num(node, "height"),
            ),
            ..NodeView::default()
        });
    }
    let edges = edges_raw
        .into_iter()
        .map(|e| EdgeView {
            model: first(e, "modelElement").filter(|i| model.get(i).is_some()),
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
        diagram: draw(model, kind, &name, &nodes, &edges, warnings),
    }
}
