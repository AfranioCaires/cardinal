//! Enterprise Architect projects: `.eap`/`.eapx` (Jet databases) and `.qea`/`.qeax` (SQLite, EA 16).
//!
//! Both store the same tables. `t_object` holds the elements, `t_attribute`, `t_operation` and
//! `t_operationparams` their features, `t_connector` the relationships, `t_diagram` the diagrams,
//! `t_diagramobjects` where each element sits on a diagram (EA's y axis grows upwards, so tops are
//! negative) and `t_diagramlinks` the bends and hidden flags of the lines.

use std::collections::{HashMap, HashSet};

use cardinal_core::{DiagramKind, Point, Rect};
use cardinal_legacy::sqlite::{Rows, Value};
use cardinal_legacy::{jet, sqlite};

use crate::model::{draw, EdgeView, El, End, Feature, Model, NodeView, Param};
use crate::{Error, Import, Page};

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
    if let Some(db) = jet::Db::open(bytes) {
        return read_tables(&|t| db.rows(t));
    }
    if let Some(db) = sqlite::Db::open(bytes) {
        return read_tables(&|t| db.rows(t));
    }
    Err(Error::Empty)
}

/// One table with name-based access to its cells.
struct T(Rows);

impl T {
    fn load(get: &dyn Fn(&str) -> Option<Rows>, name: &str) -> T {
        T(get(name).unwrap_or_default())
    }

    fn rows(&self) -> impl Iterator<Item = R<'_>> {
        self.0.rows.iter().map(move |r| R(&self.0, r))
    }
}

#[derive(Clone, Copy)]
struct R<'a>(&'a Rows, &'a [Value]);

impl R<'_> {
    fn s(&self, c: &str) -> String {
        self.0
            .get(self.1, c)
            .text()
            .map(|t| t.trim().to_string())
            .unwrap_or_default()
    }

    fn i(&self, c: &str) -> i64 {
        self.0.get(self.1, c).int().unwrap_or(0)
    }

    fn id(&self, c: &str) -> String {
        match self.i(c) {
            0 => String::new(),
            n => n.to_string(),
        }
    }
}

/// EA notes may carry its rich-text markup (`<b>`, `<font>`, entities).
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace('\r', "")
        .trim()
        .to_string()
}

fn visibility(scope: &str) -> String {
    scope.to_ascii_lowercase()
}

fn multiplicity(lower: &str, upper: &str) -> String {
    match (lower, upper) {
        ("", "") | ("1", "1") => String::new(),
        (l, u) if l == u => l.to_string(),
        ("", u) => u.to_string(),
        (l, "") => l.to_string(),
        ("0", "*") => "*".into(),
        (l, u) => format!("{l}..{u}"),
    }
}

/// The value of `key` in EA's `key=value;` style strings.
fn style<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.split(';')
        .find_map(|p| p.trim().strip_prefix(key)?.strip_prefix('='))
}

fn object_kind(ty: &str, ntype: i64) -> (&'static str, &'static str) {
    let k = match ty {
        "Class" => "Class",
        "Interface" => "Interface",
        "Enumeration" => "Enumeration",
        "DataType" | "PrimitiveType" => "DataType",
        "Package" => "Package",
        "Actor" => "Actor",
        "UseCase" => "UseCase",
        "Component" => "Component",
        "Node" | "Device" | "ExecutionEnvironment" => "Node",
        "Artifact" => "Artifact",
        "Note" | "Constraint" => "Comment",
        "Object" => "InstanceSpecification",
        "Sequence" => "Lifeline",
        "Signal" => "Signal",
        "Requirement" => "Requirement",
        "State" => "State",
        "StateNode" => {
            return match ntype {
                4 => ("FinalState", ""),
                100 => ("InitialNode", ""),
                101 => ("ActivityFinalNode", ""),
                102 => ("FlowFinalNode", ""),
                5 | 15 => ("Pseudostate", "shallowHistory"),
                10 => ("Pseudostate", "junction"),
                11 => ("Pseudostate", "choice"),
                _ => ("Pseudostate", "initial"),
            }
        }
        "Action" | "Activity" => "OpaqueAction",
        "Decision" => "DecisionNode",
        "MergeNode" => "MergeNode",
        "Synchronization" => "ForkNode",
        "ActivityPartition" => "ActivityPartition",
        "InteractionFragment" => "CombinedFragment",
        _ => "",
    };
    (k, "")
}

fn read_model(
    get: &dyn Fn(&str) -> Option<Rows>,
) -> (Model, HashMap<String, (String, i64, String)>) {
    let mut m = Model::default();
    // Object id → (EA type, NType, note text), for what the model kinds don't keep.
    let mut raw = HashMap::new();
    let objects = T::load(get, "t_object");
    for o in objects.rows() {
        let id = o.id("Object_ID");
        let ty = o.s("Object_Type");
        let note = plain(&o.s("Note"));
        raw.insert(id.clone(), (ty.clone(), o.i("NType"), note.clone()));
        let (kind, sort) = object_kind(&ty, o.i("NType"));
        if kind.is_empty() {
            continue;
        }
        let mut e = El {
            id: id.clone(),
            kind: kind.into(),
            sort: sort.into(),
            name: o.s("Name"),
            is_abstract: o.i("Abstract") == 1,
            classifier: Some(o.id("Classifier")).filter(|c| !c.is_empty() && c != &id),
            ..El::default()
        };
        let st = o.s("Stereotype");
        if !st.is_empty() {
            e.stereotypes.push(st);
        } else if kind == "Requirement" {
            e.stereotypes.push("requirement".into());
        }
        e.doc = if ty == "Constraint" && !note.is_empty() {
            format!("{{{note}}}")
        } else {
            note
        };
        m.add(e);
    }
    // An instance of an actor (EA drops these on use case diagrams) is drawn as the actor.
    let actors: Vec<(String, String)> = m
        .elems
        .values()
        .filter(|e| e.kind == "InstanceSpecification")
        .filter_map(|e| {
            let c = m.get(e.classifier.as_ref()?)?;
            (c.kind == "Actor").then(|| (e.id.clone(), c.name.clone()))
        })
        .collect();
    for (id, name) in actors {
        if let Some(e) = m.elems.get_mut(&id) {
            e.kind = "Actor".into();
            if e.name.is_empty() {
                e.name = name;
            }
        }
    }
    let mut attrs: Vec<(i64, String, Feature, bool)> = Vec::new();
    for a in T::load(get, "t_attribute").rows() {
        let f = Feature {
            id: format!("a{}", a.id("ID")),
            visibility: visibility(&a.s("Scope")),
            name: a.s("Name"),
            type_ref: Some(a.id("Classifier")).filter(|c| !c.is_empty()),
            type_name: a.s("Type"),
            multiplicity: multiplicity(&a.s("LowerBound"), &a.s("UpperBound")),
            default: a.s("Default"),
            is_static: a.i("IsStatic") == 1,
            ..Feature::default()
        };
        attrs.push((
            a.i("Pos"),
            a.id("Object_ID"),
            f,
            a.s("Stereotype").eq_ignore_ascii_case("enum"),
        ));
    }
    attrs.sort_by_key(|a| a.0);
    for (_, owner, f, literal) in attrs {
        if let Some(e) = m.elems.get_mut(&owner) {
            if e.kind == "Enumeration" && (literal || f.type_name.is_empty()) {
                e.literals.push(f.name);
            } else {
                e.attributes.push(f);
            }
        }
    }
    let mut params: HashMap<String, Vec<(i64, Param)>> = HashMap::new();
    for p in T::load(get, "t_operationparams").rows() {
        let kind = p.s("Kind").to_ascii_lowercase();
        params.entry(p.id("OperationID")).or_default().push((
            p.i("Pos"),
            Param {
                direction: if kind.is_empty() { "in".into() } else { kind },
                name: p.s("Name"),
                type_ref: Some(p.id("Classifier")).filter(|c| !c.is_empty()),
                type_name: p.s("Type"),
            },
        ));
    }
    let mut ops: Vec<(i64, String, Feature)> = Vec::new();
    for o in T::load(get, "t_operation").rows() {
        let op_id = o.id("OperationID");
        let mut ps = params.remove(&op_id).unwrap_or_default();
        ps.sort_by_key(|p| p.0);
        let mut list: Vec<Param> = ps.into_iter().map(|p| p.1).collect();
        let ret = o.s("Type");
        if !ret.is_empty() && ret != "void" {
            list.push(Param {
                direction: "return".into(),
                type_ref: Some(o.id("Classifier")).filter(|c| !c.is_empty()),
                type_name: ret,
                ..Param::default()
            });
        }
        ops.push((
            o.i("Pos"),
            o.id("Object_ID"),
            Feature {
                id: format!("o{op_id}"),
                visibility: visibility(&o.s("Scope")),
                name: o.s("Name"),
                is_static: o.i("IsStatic") == 1,
                is_abstract: o.i("Abstract") == 1,
                params: list,
                ..Feature::default()
            },
        ));
    }
    ops.sort_by_key(|o| o.0);
    for (_, owner, f) in ops {
        if let Some(e) = m.elems.get_mut(&owner) {
            e.operations.push(f);
        }
    }
    for c in T::load(get, "t_connector").rows() {
        let ty = c.s("Connector_Type");
        let st = c.s("Stereotype");
        let (start, end) = (c.id("Start_Object_ID"), c.id("End_Object_ID"));
        let mut e = El {
            id: format!("c{}", c.id("Connector_ID")),
            name: c.s("Name"),
            source: Some(start.clone()),
            target: Some(end.clone()),
            ..El::default()
        };
        let lower = st.to_ascii_lowercase();
        e.kind = match ty.as_str() {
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
            e.stereotypes.push("use".into());
        } else if !st.is_empty() && !matches!(lower.as_str(), "include" | "extend") {
            e.stereotypes.push(st);
        }
        match e.kind.as_str() {
            "Association" => {
                let dir = c.s("Direction");
                let nav = |flag: &str, toward: bool| -> Option<bool> {
                    if c.i(flag) == 1 {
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
                    participant: Some(start.clone()),
                    name: c.s("SourceRole"),
                    multiplicity: c.s("SourceCard"),
                    aggregation: agg(c.i("SourceIsAggregate")).into(),
                    navigable: nav("SourceIsNavigable", true),
                    ..End::default()
                };
                let mut dst = End {
                    participant: Some(end.clone()),
                    name: c.s("DestRole"),
                    multiplicity: c.s("DestCard"),
                    aggregation: agg(c.i("DestIsAggregate")).into(),
                    navigable: nav("DestIsNavigable", false),
                    ..End::default()
                };
                if ty == "Aggregation" && src.aggregation == "none" && dst.aggregation == "none" {
                    dst.aggregation = if c.s("SubType") == "Strong" {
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
                e.ends = vec![src, dst];
            }
            "Message" => {
                e.sort = if c.s("PDATA4") == "1" {
                    "reply"
                } else if c.s("PDATA1").eq_ignore_ascii_case("Asynchronous") {
                    "asynchCall"
                } else {
                    "synchCall"
                }
                .into();
            }
            "Transition" | "ControlFlow" | "ObjectFlow" => {
                e.guard = c.s("PDATA2");
                e.effect = c.s("PDATA3");
                if e.guard.contains('=') || e.effect.contains('=') && e.effect.contains(';') {
                    e.guard.clear();
                    e.effect.clear();
                }
            }
            _ => {}
        }
        m.add(e);
    }
    (m, raw)
}

fn diagram_kind(t: &str) -> DiagramKind {
    match t {
        "Use Case" | "UseCase" => DiagramKind::UseCase,
        "Sequence" => DiagramKind::Sequence,
        "Statechart" | "StateMachine" => DiagramKind::State,
        "Activity" => DiagramKind::Activity,
        _ => DiagramKind::Class,
    }
}

/// EA stores a colour as a BGR integer; -1 and 0 with no other hint mean the default.
fn bgr(n: i64) -> Option<cardinal_core::Color> {
    (n > 0 && n != 0xffffff).then(|| {
        cardinal_core::Color(
            (n & 0xff) as u8,
            ((n >> 8) & 0xff) as u8,
            ((n >> 16) & 0xff) as u8,
            255,
        )
    })
}

fn read_tables(get: &dyn Fn(&str) -> Option<Rows>) -> Result<Import, Error> {
    let (m, raw) = read_model(get);
    let diagrams = T::load(get, "t_diagram");
    let placed = T::load(get, "t_diagramobjects");
    let links = T::load(get, "t_diagramlinks");
    let connectors = T::load(get, "t_connector");
    let objects = T::load(get, "t_object");
    let colors: HashMap<String, (i64, i64, i64)> = objects
        .rows()
        .map(|o| {
            (
                o.id("Object_ID"),
                (o.i("Backcolor"), o.i("Bordercolor"), o.i("Fontcolor")),
            )
        })
        .collect();
    let mut warnings = Vec::new();
    let mut pages = Vec::new();
    let mut by_diagram: HashMap<String, Vec<R>> = HashMap::new();
    for p in placed.rows() {
        by_diagram.entry(p.id("Diagram_ID")).or_default().push(p);
    }
    let mut link_info: HashMap<(String, String), (bool, Vec<Point>)> = HashMap::new();
    for l in links.rows() {
        let pts = l
            .s("Path")
            .split(';')
            .filter_map(|p| {
                let (x, y) = p.split_once(':')?;
                Some(Point::new(
                    x.trim().parse().ok()?,
                    -y.trim().parse::<f32>().ok()?,
                ))
            })
            .collect();
        link_info.insert(
            (l.id("DiagramID"), format!("c{}", l.id("ConnectorID"))),
            (l.i("Hidden") == 1, pts),
        );
    }
    let mut ds: Vec<R> = diagrams.rows().collect();
    ds.sort_by_key(|d| (d.i("Package_ID"), d.i("TPos"), d.i("Diagram_ID")));
    for d in ds {
        let did = d.id("Diagram_ID");
        let name = d.s("Name");
        let kind = diagram_kind(&d.s("Diagram_Type"));
        let mut list = by_diagram.remove(&did).unwrap_or_default();
        list.sort_by_key(|p| p.i("Sequence"));
        // EA lists back to front with the highest sequence at the back.
        list.reverse();
        let mut nodes = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for p in &list {
            let oid = p.id("Object_ID");
            let (left, right) = (p.i("RectLeft") as f32, p.i("RectRight") as f32);
            let (top, bottom) = (
                (p.i("RectTop") as f32).abs(),
                (p.i("RectBottom") as f32).abs(),
            );
            let rect = Rect::new(
                left,
                top.min(bottom),
                (right - left).abs().max(10.0),
                (bottom - top).abs().max(10.0),
            );
            let (ty, _, note) = raw.get(&oid).cloned().unwrap_or_default();
            let mut v = NodeView {
                model: m.get(&oid).map(|_| oid.clone()),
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
                    v.model = None;
                    v.text = note;
                    v.shape = Some("free_text");
                }
                "Boundary" if !lifeline => {
                    v.model = None;
                    v.text = objects
                        .rows()
                        .find(|o| o.id("Object_ID") == oid)
                        .map(|o| o.s("Name"))
                        .unwrap_or_default();
                    v.shape = Some("uml_system");
                }
                _ if v.model.is_none() => continue,
                _ => {}
            }
            if lifeline {
                v.shape = Some("uml_lifeline");
            }
            if let Some(&(back, border, font)) = colors.get(&oid) {
                let ostyle = p.s("ObjectStyle");
                let pick = |k: &str, fallback: i64| {
                    style(&ostyle, k)
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(fallback)
                };
                v.fill = bgr(pick("BCol", back));
                v.border = bgr(pick("LCol", border));
                v.text_color = bgr(pick("FontColor", font));
            }
            index.insert(oid, nodes.len());
            nodes.push(v);
        }
        let mut edges = Vec::new();
        let mut seen = HashSet::new();
        let mut lowest = 0.0f32;
        for c in connectors.rows() {
            let cid = format!("c{}", c.id("Connector_ID"));
            let (a, b) = (
                index.get(&c.id("Start_Object_ID")).copied(),
                index.get(&c.id("End_Object_ID")).copied(),
            );
            let (Some(a), Some(b)) = (a, b) else { continue };
            let ty = c.s("Connector_Type");
            let owner = c.id("DiagramID");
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
                model: m.get(&cid).map(|_| cid.clone()),
                from: Some(a),
                to: Some(b),
                dashed: true,
                ..EdgeView::default()
            };
            if ev.model.is_none() && ty != "NoteLink" {
                ev.dashed = false;
            }
            if kind == DiagramKind::Sequence && ty == "Sequence" {
                let y = (c.i("PtStartY") as f32).abs();
                let y = if y > 0.0 {
                    y
                } else {
                    nodes[a].rect.y + nodes[a].rect.h + 30.0 + 30.0 * c.i("SeqNo") as f32
                };
                lowest = lowest.max(y);
                ev.points = vec![
                    Point::new(nodes[a].rect.center().x, y),
                    Point::new(nodes[b].rect.center().x, y),
                ];
            } else if !bends.is_empty() {
                let mut pts = vec![nodes[a].rect.center()];
                pts.extend(bends);
                pts.push(nodes[b].rect.center());
                ev.points = pts;
            }
            edges.push(ev);
        }
        if kind == DiagramKind::Sequence && lowest > 0.0 {
            for v in nodes.iter_mut().filter(|v| v.shape == Some("uml_lifeline")) {
                v.rect.h = v.rect.h.max(lowest - v.rect.y + 40.0);
            }
        }
        if nodes.is_empty() {
            continue;
        }
        pages.push(Page {
            name: name.clone(),
            diagram: draw(&m, kind, &name, &nodes, &edges, &mut warnings),
        });
    }
    if pages.is_empty() {
        pages = crate::model::auto_pages(&m);
    }
    if pages.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Import { pages, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(plain("<b>Hi</b> &amp; bye\r\n"), "Hi & bye");
        assert_eq!(multiplicity("0", "*"), "*");
        assert_eq!(multiplicity("1", "1"), "");
        assert_eq!(multiplicity("1", "*"), "1..*");
        assert_eq!(style("DUID=1;BCol=255;", "BCol"), Some("255"));
        assert_eq!(bgr(-1), None);
        assert_eq!(bgr(0x0000ff), Some(cardinal_core::Color(255, 0, 0, 255)));
    }
}
