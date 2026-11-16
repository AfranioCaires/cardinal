//! Enterprise Architect projects: `.eap`/`.eapx` (Jet databases) and `.qea`/`.qeax` (SQLite, EA 16).
//!
//! Both store the same tables. `t_object` holds the elements, `t_attribute`, `t_operation` and
//! `t_operationparams` their features, `t_connector` the relationships, `t_diagram` the diagrams,
//! `t_diagramobjects` where each element sits on a diagram (EA's y axis grows upwards, so tops are
//! negative) and `t_diagramlinks` the bends and hidden flags of the lines.

use std::collections::{HashMap, HashSet};

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_i18n::tr;
use cardinal_readers::table::{Rows, Value};
use cardinal_readers::{jet, sqlite, xml};

use crate::model::{self, draw, EdgeView, El, End, Feature, Model, NodeView, Param};
use crate::{build, Error, Import, Page};

/// Whether `bytes` is an Enterprise Architect project.
pub fn looks_like(bytes: &[u8]) -> bool {
    if jet::is_jet(bytes) {
        return jet::Db::open(bytes).is_some_and(|db| {
            db.tables()
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case("t_object"))
        });
    }
    sqlite::Db::open(bytes).is_some_and(|db| {
        db.tables()
            .iter()
            .any(|t| t.name.eq_ignore_ascii_case("t_object"))
    })
}

pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    if jet::is_jet(bytes) {
        let db = jet::Db::open(bytes).ok_or(Error::Unreadable)?;
        return read_tables(&|t| db.rows(t));
    }
    let db = sqlite::Db::open(bytes).ok_or(Error::Unreadable)?;
    read_tables(&|t| db.rows(t))
}

/// One table with name-based access to its cells.
struct T(Rows);

impl T {
    /// Table `name`, or no rows and a warning when the project lacks it.
    fn load(get: &dyn Fn(&str) -> Option<Rows>, name: &str, warnings: &mut Vec<String>) -> T {
        T(get(name).unwrap_or_else(|| {
            warnings.push(tr!("uml.warn.missing_table", table = name));
            Rows::default()
        }))
    }

    fn rows(&self) -> impl Iterator<Item = R<'_>> {
        self.0.rows.iter().map(move |r| R(&self.0, r))
    }
}

#[derive(Clone, Copy)]
struct R<'a>(&'a Rows, &'a [Value]);

impl R<'_> {
    fn s(&self, text: &str) -> String {
        self.0
            .get(self.1, text)
            .text()
            .map(|t| t.trim().to_string())
            .unwrap_or_default()
    }

    fn i(&self, text: &str) -> i64 {
        self.0.get(self.1, text).int().unwrap_or(0)
    }

    fn id(&self, text: &str) -> String {
        match self.i(text) {
            0 => String::new(),
            value => value.to_string(),
        }
    }
}

/// EA notes may carry its rich-text markup (`<b>`, `<font>`, entities).
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for character in text.chars() {
        match character {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(character),
            _ => {}
        }
    }
    xml::unescape(&out).replace('\r', "").trim().to_string()
}

/// The value of `key` in EA's `key=value;` style strings.
fn style<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.split(';')
        .find_map(|p| p.trim().strip_prefix(key)?.strip_prefix('='))
}

/// The UML metaclass and pseudostate kind of an EA object type, or `None` for types Cardinal does not draw.
/// Types named after their UML metaclass keep their name.
fn object_kind(ty: &str, ntype: i64) -> Option<(&str, &'static str)> {
    let text = match ty {
        "PrimitiveType" => "DataType",
        "Device" | "ExecutionEnvironment" => "Node",
        "Note" | "Constraint" => "Comment",
        "Object" => "InstanceSpecification",
        "Sequence" => "Lifeline",
        "Requirement" => "Requirement",
        "StateNode" => {
            return Some(match ntype {
                4 => ("FinalState", ""),
                100 => ("InitialNode", ""),
                101 => ("ActivityFinalNode", ""),
                102 => ("FlowFinalNode", ""),
                5 | 15 => ("Pseudostate", "shallowHistory"),
                10 => ("Pseudostate", "junction"),
                11 => ("Pseudostate", "choice"),
                _ => ("Pseudostate", "initial"),
            })
        }
        // EA's activity is an action; its behavior is a diagram.
        "Action" | "Activity" => "OpaqueAction",
        "Decision" => "DecisionNode",
        "Synchronization" => "ForkNode",
        "InteractionFragment" => "CombinedFragment",
        "Class" | "Interface" | "Enumeration" | "DataType" | "Package" | "Actor" | "UseCase"
        | "Component" | "Node" | "Artifact" | "Signal" | "State" | "MergeNode"
        | "ActivityPartition" => ty,
        _ => return None,
    };
    Some((text, ""))
}

fn read_model(
    get: &dyn Fn(&str) -> Option<Rows>,
    objects: &T,
    warnings: &mut Vec<String>,
) -> (Model, HashMap<String, (String, String)>) {
    let mut model = Model::default();
    // Object id → (EA type, note text), for what the model kinds don't keep.
    let mut raw = HashMap::new();
    for object in objects.rows() {
        let id = object.id("Object_ID");
        let ty = object.s("Object_Type");
        let note = plain(&object.s("Note"));
        let Some((kind, sort)) = object_kind(&ty, object.i("NType")) else {
            raw.insert(id, (ty, note));
            continue;
        };
        let kind = kind.to_string();
        let mut element = El {
            id: id.clone(),
            sort: sort.into(),
            name: object.s("Name"),
            is_abstract: object.i("Abstract") == 1,
            classifier: Some(object.id("Classifier")).filter(|c| !c.is_empty() && c != &id),
            ..El::default()
        };
        let st = object.s("Stereotype");
        if !st.is_empty() {
            element.stereotypes.push(st);
        } else if kind == "Requirement" {
            element.stereotypes.push("requirement".into());
        }
        element.doc = if ty == "Constraint" && !note.is_empty() {
            format!("{{{note}}}")
        } else {
            note.clone()
        };
        element.kind = kind;
        model.add(element);
        raw.insert(id, (ty, note));
    }
    // An instance of an actor (EA drops these on use case diagrams) is drawn as the actor.
    let actors: Vec<(String, String)> = model
        .elems
        .values()
        .filter(|e| e.kind == "InstanceSpecification")
        .filter_map(|element| {
            let classifier = model.get(element.classifier.as_ref()?)?;
            (classifier.kind == "Actor").then(|| (element.id.clone(), classifier.name.clone()))
        })
        .collect();
    for (id, name) in actors {
        if let Some(element) = model.elems.get_mut(&id) {
            element.kind = "Actor".into();
            if element.name.is_empty() {
                element.name = name;
            }
        }
    }
    let mut attrs: Vec<(i64, String, Feature, bool)> = Vec::new();
    for attribute in T::load(get, "t_attribute", warnings).rows() {
        let feature = Feature {
            id: format!("a{}", attribute.id("ID")),
            visibility: attribute.s("Scope"),
            name: attribute.s("Name"),
            type_ref: Some(attribute.id("Classifier")).filter(|c| !c.is_empty()),
            type_name: attribute.s("Type"),
            multiplicity: build::multiplicity(
                Some(&attribute.s("LowerBound")),
                Some(&attribute.s("UpperBound")),
            ),
            default: attribute.s("Default"),
            is_static: attribute.i("IsStatic") == 1,
            ..Feature::default()
        };
        attrs.push((
            attribute.i("Pos"),
            attribute.id("Object_ID"),
            feature,
            attribute.s("Stereotype").eq_ignore_ascii_case("enum"),
        ));
    }
    attrs.sort_by_key(|a| a.0);
    for (_, owner, feature, literal) in attrs {
        if let Some(element) = model.elems.get_mut(&owner) {
            if element.kind == "Enumeration" && (literal || feature.type_name.is_empty()) {
                element.literals.push(feature.name);
            } else {
                element.attributes.push(feature);
            }
        }
    }
    let mut params: HashMap<String, Vec<(i64, Param)>> = HashMap::new();
    for param in T::load(get, "t_operationparams", warnings).rows() {
        let kind = param.s("Kind").to_ascii_lowercase();
        params.entry(param.id("OperationID")).or_default().push((
            param.i("Pos"),
            Param {
                direction: if kind.is_empty() { "in".into() } else { kind },
                name: param.s("Name"),
                type_ref: Some(param.id("Classifier")).filter(|c| !c.is_empty()),
                type_name: param.s("Type"),
            },
        ));
    }
    let mut ops: Vec<(i64, String, Feature)> = Vec::new();
    for operation in T::load(get, "t_operation", warnings).rows() {
        let op_id = operation.id("OperationID");
        let mut ps = params.remove(&op_id).unwrap_or_default();
        ps.sort_by_key(|p| p.0);
        let mut list: Vec<Param> = ps.into_iter().map(|p| p.1).collect();
        let ret = operation.s("Type");
        if !ret.is_empty() && ret != "void" {
            list.push(Param {
                direction: "return".into(),
                type_ref: Some(operation.id("Classifier")).filter(|c| !c.is_empty()),
                type_name: ret,
                ..Param::default()
            });
        }
        ops.push((
            operation.i("Pos"),
            operation.id("Object_ID"),
            Feature {
                id: format!("o{op_id}"),
                visibility: operation.s("Scope"),
                name: operation.s("Name"),
                is_static: operation.i("IsStatic") == 1,
                is_abstract: operation.i("Abstract") == 1,
                params: list,
                ..Feature::default()
            },
        ));
    }
    ops.sort_by_key(|o| o.0);
    for (_, owner, feature) in ops {
        if let Some(element) = model.elems.get_mut(&owner) {
            element.operations.push(feature);
        }
    }
    for connector in T::load(get, "t_connector", warnings).rows() {
        let ty = connector.s("Connector_Type");
        let st = connector.s("Stereotype");
        let (start, end) = (
            connector.id("Start_Object_ID"),
            connector.id("End_Object_ID"),
        );
        let mut el = El {
            id: format!("c{}", connector.id("Connector_ID")),
            name: connector.s("Name"),
            source: Some(start.clone()),
            target: Some(end.clone()),
            ..El::default()
        };
        let lower = st.to_ascii_lowercase();
        el.kind = match ty.as_str() {
            "Association" | "Aggregation" | "Assembly" | "Connector" | "Delegate" => "Association",
            "Generalization" => "Generalization",
            "Realisation" | "Realization" => "InterfaceRealization",
            "Dependency" | "Usage" | "Abstraction" => match lower.as_str() {
                "include" => "Include",
                "extend" => "Extend",
                _ => "Dependency",
            },
            "UseCase" => match lower.as_str() {
                "include" => "Include",
                "extend" => "Extend",
                _ => "Association",
            },
            "StateFlow" | "Transition" => "Transition",
            "ControlFlow" => "ControlFlow",
            "ObjectFlow" => "ObjectFlow",
            "InformationFlow" => "InformationFlow",
            "Sequence" | "Collaboration" | "Message" => "Message",
            _ => continue,
        }
        .into();
        if ty == "Usage" && st.is_empty() {
            el.stereotypes.push("use".into());
        } else if !st.is_empty() && !matches!(lower.as_str(), "include" | "extend") {
            el.stereotypes.push(st);
        }
        match el.kind.as_str() {
            "Association" => {
                let dir = connector.s("Direction");
                let nav = |flag: &str, toward: bool| -> Option<bool> {
                    if connector.i(flag) == 1 {
                        return Some(true);
                    }
                    match dir.as_str() {
                        "Bi-Directional" => Some(true),
                        "Source -> Destination" => Some(!toward),
                        "Destination -> Source" => Some(toward),
                        _ => None,
                    }
                };
                let agg = |n: i64| match n {
                    1 => "shared",
                    2 => "composite",
                    _ => "none",
                };
                let mut src = End {
                    participant: Some(start),
                    name: connector.s("SourceRole"),
                    multiplicity: connector.s("SourceCard"),
                    aggregation: agg(connector.i("SourceIsAggregate")).into(),
                    navigable: nav("SourceIsNavigable", true),
                };
                let mut dst = End {
                    participant: Some(end),
                    name: connector.s("DestRole"),
                    multiplicity: connector.s("DestCard"),
                    aggregation: agg(connector.i("DestIsAggregate")).into(),
                    navigable: nav("DestIsNavigable", false),
                };
                if ty == "Aggregation" && src.aggregation == "none" && dst.aggregation == "none" {
                    dst.aggregation = if connector.s("SubType") == "Strong" {
                        "composite"
                    } else {
                        "shared"
                    }
                    .into();
                }
                if ty == "UseCase" {
                    src.navigable = None;
                    dst.navigable = None;
                }
                el.ends = vec![src, dst];
            }
            "Message" => {
                el.sort = if connector.s("PDATA4") == "1" {
                    "reply"
                } else if connector.s("PDATA1").eq_ignore_ascii_case("Asynchronous") {
                    "asynchCall"
                } else {
                    "synchCall"
                }
                .into();
            }
            "Transition" | "ControlFlow" | "ObjectFlow" => {
                el.guard = connector.s("PDATA2");
                el.effect = connector.s("PDATA3");
                if el.guard.contains('=') || el.effect.contains('=') && el.effect.contains(';') {
                    el.guard.clear();
                    el.effect.clear();
                }
            }
            _ => {}
        }
        model.add(el);
    }
    (model, raw)
}

/// EA stores a colour as a BGR integer; -1 and 0 with no other hint mean the default.
fn bgr(value: i64) -> Option<cardinal_core::Color> {
    (value > 0 && value != 0xffffff).then_some({
        cardinal_core::Color(
            (value & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            ((value >> 16) & 0xff) as u8,
            255,
        )
    })
}

fn read_tables(get: &dyn Fn(&str) -> Option<Rows>) -> Result<Import, Error> {
    let objects = T(get("t_object").ok_or_else(|| Error::Missing("t_object".into()))?);
    let mut warnings = Vec::new();
    let (model, raw) = read_model(get, &objects, &mut warnings);
    let diagrams = T::load(get, "t_diagram", &mut warnings);
    let placed = T::load(get, "t_diagramobjects", &mut warnings);
    let links = T::load(get, "t_diagramlinks", &mut warnings);
    let connectors = T(get("t_connector").unwrap_or_default());
    let colors: HashMap<String, (i64, i64, i64)> = objects
        .rows()
        .map(|o| {
            (
                o.id("Object_ID"),
                (o.i("Backcolor"), o.i("Bordercolor"), o.i("Fontcolor")),
            )
        })
        .collect();
    let mut pages = Vec::new();
    let mut by_diagram: HashMap<String, Vec<R>> = HashMap::new();
    for placement in placed.rows() {
        by_diagram
            .entry(placement.id("Diagram_ID"))
            .or_default()
            .push(placement);
    }
    let mut link_info: HashMap<(String, String), (bool, Vec<Point>)> = HashMap::new();
    for link in links.rows() {
        let pts = link
            .s("Path")
            .split(';')
            .filter_map(|segment| {
                let (x, text) = segment.split_once(':')?;
                Some(Point::new(
                    x.trim().parse().ok()?,
                    -text.trim().parse::<f32>().ok()?,
                ))
            })
            .collect();
        link_info.insert(
            (link.id("DiagramID"), format!("c{}", link.id("ConnectorID"))),
            (link.i("Hidden") == 1, pts),
        );
    }
    let mut ds: Vec<R> = diagrams.rows().collect();
    ds.sort_by_key(|d| (d.i("Package_ID"), d.i("TPos"), d.i("Diagram_ID")));
    for diagram in ds {
        let did = diagram.id("Diagram_ID");
        let name = diagram.s("Name");
        let kind = build::kind_from_name(&diagram.s("Diagram_Type")).unwrap_or(DiagramKind::Class);
        let mut list = by_diagram.remove(&did).unwrap_or_default();
        list.sort_by_key(|p| p.i("Sequence"));
        // EA lists back to front with the highest sequence at the back.
        list.reverse();
        let mut nodes = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for placement in &list {
            let oid = placement.id("Object_ID");
            let (left, right) = (
                placement.i("RectLeft") as f32,
                placement.i("RectRight") as f32,
            );
            let (top, bottom) = (
                (placement.i("RectTop") as f32).abs(),
                (placement.i("RectBottom") as f32).abs(),
            );
            let rect = Rect::new(
                left,
                top.min(bottom),
                (right - left).abs().max(10.0),
                (bottom - top).abs().max(10.0),
            );
            let (ty, note) = raw.get(&oid).cloned().unwrap_or_default();
            let mut node_view = NodeView {
                model: model.get(&oid).map(|_| oid.clone()),
                rect,
                ..NodeView::default()
            };
            let lifeline = kind == DiagramKind::Sequence
                && matches!(
                    ty.as_str(),
                    "Sequence" | "Object" | "Boundary" | "Actor" | "Class"
                );
            match ty.as_str() {
                "Text" => {
                    node_view.model = None;
                    node_view.text = note;
                    node_view.shape = Some("free_text");
                }
                "Boundary" if !lifeline => {
                    node_view.model = None;
                    node_view.text = objects
                        .rows()
                        .find(|o| o.id("Object_ID") == oid)
                        .map(|o| o.s("Name"))
                        .unwrap_or_default();
                    node_view.shape = Some("uml_system");
                }
                _ if node_view.model.is_none() => continue,
                _ => {}
            }
            if lifeline {
                node_view.shape = Some("uml_lifeline");
            }
            if let Some(&(back, border, font)) = colors.get(&oid) {
                let ostyle = placement.s("ObjectStyle");
                let pick = |k: &str, fallback: i64| {
                    style(&ostyle, k)
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(fallback)
                };
                node_view.fill = bgr(pick("BCol", back));
                node_view.border = bgr(pick("LCol", border));
                node_view.text_color = bgr(pick("FontColor", font));
            }
            index.insert(oid, nodes.len());
            nodes.push(node_view);
        }
        let mut edges = Vec::new();
        let mut seen = HashSet::new();
        let mut lowest = 0.0f32;
        for connector in connectors.rows() {
            let cid = format!("c{}", connector.id("Connector_ID"));
            let (source, target) = (
                index.get(&connector.id("Start_Object_ID")).copied(),
                index.get(&connector.id("End_Object_ID")).copied(),
            );
            let (Some(source), Some(target)) = (source, target) else {
                continue;
            };
            let ty = connector.s("Connector_Type");
            let owner = connector.id("DiagramID");
            let (hidden, bends) = link_info
                .get(&(did.clone(), cid.clone()))
                .cloned()
                .unwrap_or_default();
            if hidden || !seen.insert(cid.clone()) {
                continue;
            }
            if kind == DiagramKind::Sequence && !matches!(ty.as_str(), "Sequence" | "NoteLink") {
                continue;
            }
            // Messages belong to one diagram; other lines show wherever both ends do.
            if matches!(ty.as_str(), "Sequence" | "Collaboration")
                && !owner.is_empty()
                && owner != did
            {
                continue;
            }
            let mut ev = EdgeView {
                model: model.get(&cid).map(|_| cid.clone()),
                from: Some(source),
                to: Some(target),
                dashed: true,
                ..EdgeView::default()
            };
            if ev.model.is_none() && ty != "NoteLink" {
                ev.dashed = false;
            }
            if kind == DiagramKind::Sequence && ty == "Sequence" {
                let y = (connector.i("PtStartY") as f32).abs();
                let y = if y > 0.0 {
                    y
                } else {
                    nodes[source].rect.y
                        + nodes[source].rect.h
                        + 30.0
                        + 30.0 * connector.i("SeqNo") as f32
                };
                lowest = lowest.max(y);
                ev.points = vec![
                    Point::new(nodes[source].rect.center().x, y),
                    Point::new(nodes[target].rect.center().x, y),
                ];
            } else if !bends.is_empty() {
                let mut pts = vec![nodes[source].rect.center()];
                pts.extend(bends);
                pts.push(nodes[target].rect.center());
                ev.points = pts;
            }
            edges.push(ev);
        }
        if kind == DiagramKind::Sequence && lowest > 0.0 {
            for node in nodes.iter_mut().filter(|v| v.shape == Some("uml_lifeline")) {
                node.rect.h = node.rect.h.max(lowest - node.rect.y + 40.0);
            }
        }
        if nodes.is_empty() {
            continue;
        }
        pages.push(Page {
            name: name.clone(),
            diagram: draw(&model, kind, &name, &nodes, &edges, &mut warnings),
        });
    }
    model::finish(&model, pages, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(plain("<b>Hi</b> &amp; bye\r\n"), "Hi & bye");
        assert_eq!(style("DUID=1;BCol=255;", "BCol"), Some("255"));
        assert_eq!(bgr(-1), None);
        assert_eq!(bgr(0x0000ff), Some(cardinal_core::Color(255, 0, 0, 255)));
    }
}
