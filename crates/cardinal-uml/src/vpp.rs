//! Visual Paradigm projects (`.vpp`).
//!
//! A `.vpp` is an SQLite database. `MODEL_ELEMENT` holds the model, `DIAGRAM` the diagrams and
//! `DIAGRAM_ELEMENT` the shapes and connectors on them. Each row keeps its content in a text `DEFINITION`:
//! `id:"name":Type { key=value; ... }`, where values are `NULL`, `T`/`F`, numbers, `"strings"`, references
//! `<id>`, lists `( a, b )`, nested objects `{ ... }` and attribute sets `@key=value;`. Attributes, operations
//! and association ends are nested objects of their owner.

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Rect};
use cardinal_legacy::sqlite::{self, Db};

use crate::model::{draw, EdgeView, El, End, Feature, Model, NodeView, Param};
use crate::{Error, Import, Page};

/// Whether `bytes` is a Visual Paradigm project.
pub fn looks_like(bytes: &[u8]) -> bool {
    sqlite::is_sqlite(bytes)
        && Db::open(bytes).is_some_and(|db| {
            let t = db.tables();
            ["MODEL_ELEMENT", "DIAGRAM", "DIAGRAM_ELEMENT"]
                .iter()
                .all(|n| t.iter().any(|x| x.name == *n))
        })
}

// ---------------------------------------------------------------------------------------------------------
// The definition language.

#[derive(Clone, Debug, PartialEq)]
enum V {
    Null,
    Atom(String),
    Str(String),
    Ref(String),
    List(Vec<V>),
    Obj(Box<Obj>),
    Attr(String, Box<V>),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Obj {
    id: String,
    name: Option<String>,
    ty: String,
    fields: Vec<(String, V)>,
}

impl Obj {
    fn get(&self, k: &str) -> Option<&V> {
        self.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }

    fn str(&self, k: &str) -> Option<&str> {
        match self.get(k)? {
            V::Str(s) | V::Atom(s) => Some(s),
            _ => None,
        }
    }

    fn num(&self, k: &str) -> Option<f32> {
        match self.get(k)? {
            V::Atom(s) => s.parse().ok(),
            V::Str(s) => s.parse().ok(),
            _ => None,
        }
    }

    /// The id a reference field points at (the last segment of `<a:b:c>`).
    fn reference(&self, k: &str) -> Option<String> {
        match self.get(k)? {
            V::Ref(r) => Some(last_id(r)),
            _ => None,
        }
    }

    fn list(&self, k: &str) -> &[V] {
        match self.get(k) {
            Some(V::List(l)) => l,
            _ => &[],
        }
    }

    fn children(&self) -> impl Iterator<Item = &Obj> {
        self.list("Child").iter().filter_map(|v| match v {
            V::Obj(o) => Some(o.as_ref()),
            _ => None,
        })
    }

    fn object(&self, k: &str) -> Option<&Obj> {
        match self.get(k)? {
            V::Obj(o) => Some(o),
            _ => None,
        }
    }
}

/// The element id a reference names: `<diagram:shape>` and `<a:b:c>` paths end with it; `$` separates
/// members of a profile.
fn last_id(r: &str) -> String {
    r.rsplit(':')
        .next()
        .unwrap_or(r)
        .rsplit('$')
        .next()
        .unwrap_or(r)
        .to_string()
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> String {
        // At the opening quote.
        self.i += 1;
        let mut out = Vec::new();
        while self.i < self.s.len() {
            let c = self.s[self.i];
            self.i += 1;
            match c {
                b'\\' if self.i < self.s.len() => {
                    let e = self.s[self.i];
                    self.i += 1;
                    out.push(match e {
                        b'n' => b'\n',
                        b't' => b'\t',
                        b'r' => b'\r',
                        other => other,
                    });
                }
                b'"' => break,
                _ => out.push(c),
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Characters up to one of `stop` (not consumed), trimmed.
    fn until(&mut self, stop: &[u8]) -> String {
        let start = self.i;
        while self.i < self.s.len() && !stop.contains(&self.s[self.i]) {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.s[start..self.i])
            .trim()
            .to_string()
    }

    /// `id:"name":Type { fields }`, at its first character.
    fn object(&mut self, depth: usize) -> Option<Obj> {
        self.ws();
        let id = self.until(b":{");
        self.eat(b':');
        let name = match self.peek()? {
            b'"' => Some(self.string()),
            _ => {
                let n = self.until(b":");
                (n != "NULL").then_some(n)
            }
        };
        self.eat(b':');
        let ty = self.until(b"{").trim().to_string();
        if !self.eat(b'{') {
            return None;
        }
        let mut fields = Vec::new();
        loop {
            match self.peek() {
                None => break,
                Some(b'}') => {
                    self.i += 1;
                    break;
                }
                _ => {}
            }
            let key = self.until(b"=};");
            if !self.eat(b'=') {
                // Not a field; skip a stray separator.
                self.i += 1;
                continue;
            }
            let v = self.value(depth + 1);
            self.eat(b';');
            fields.push((key, v));
        }
        Some(Obj {
            id,
            name,
            ty,
            fields,
        })
    }

    fn value(&mut self, depth: usize) -> V {
        if depth > 200 {
            return V::Null;
        }
        match self.peek() {
            Some(b'"') => V::Str(self.string()),
            Some(b'<') => {
                self.i += 1;
                let r = self.until(b">");
                self.eat(b'>');
                V::Ref(r)
            }
            Some(b'{') => {
                self.i += 1;
                let o = self.object(depth);
                self.eat(b'}');
                o.map_or(V::Null, |o| V::Obj(Box::new(o)))
            }
            Some(b'(') => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    match self.peek() {
                        None => break,
                        Some(b')') => {
                            self.i += 1;
                            break;
                        }
                        Some(b',') => {
                            self.i += 1;
                        }
                        Some(b'@') => {
                            self.i += 1;
                            let k = self.until(b"=");
                            self.eat(b'=');
                            let v = self.value(depth + 1);
                            self.eat(b';');
                            items.push(V::Attr(k, Box::new(v)));
                        }
                        _ => {
                            let before = self.i;
                            items.push(self.value(depth + 1));
                            if self.i == before {
                                self.i += 1;
                            }
                        }
                    }
                }
                V::List(items)
            }
            _ => {
                let a = self.until(b";,)}");
                if a == "NULL" {
                    V::Null
                } else {
                    V::Atom(a)
                }
            }
        }
    }
}

fn parse(def: &str) -> Option<Obj> {
    P {
        s: def.as_bytes(),
        i: 0,
    }
    .object(0)
}

// ---------------------------------------------------------------------------------------------------------
// The model.

fn visibility(o: &Obj, default: &str) -> String {
    match o.num("visibility").map(|v| v as u32) {
        Some(71) => "public",
        Some(72) | Some(73) => "private",
        Some(74) | Some(75) => "protected",
        Some(76) | Some(77) => "package",
        Some(65) => "",
        _ => default,
    }
    .to_string()
}

/// A type field: a reference to a type element, or its name as text (`type_string`).
fn type_of(o: &Obj, field: &str, names: &HashMap<String, String>) -> (Option<String>, String) {
    if let Some(r) = o.reference(field) {
        let n = names.get(&r).cloned().unwrap_or_default();
        return (Some(r), n);
    }
    (
        None,
        o.str(&format!("{field}_string")).unwrap_or("").to_string(),
    )
}

fn kind_of(model_type: &str) -> Option<&'static str> {
    Some(match model_type {
        "Class" => "Class",
        "Interface" => "Interface",
        "Enumeration" => "Enumeration",
        "DataType" => "DataType",
        "Package" | "Model" => "Package",
        "Actor" => "Actor",
        "UseCase" => "UseCase",
        "Component" => "Component",
        "Node" => "Node",
        "Artifact" => "Artifact",
        "NOTE" | "Note" => "Comment",
        "InstanceSpecification" => "InstanceSpecification",
        "Association" => "Association",
        "Generalization" => "Generalization",
        "Realization" | "InterfaceRealization" => "InterfaceRealization",
        "Dependency" | "Usage" | "Abstraction" => "Dependency",
        "Include" => "Include",
        "Extend" => "Extend",
        "State" | "State2" => "State",
        "InitialPseudoState" => "Pseudostate",
        "FinalState" => "FinalState",
        "Transition" | "Transition2" => "Transition",
        "Activity" => "Activity",
        "ActivityAction" | "Action" => "OpaqueAction",
        "ActivityInitialNode" | "InitialNode" => "InitialNode",
        "ActivityFinalNode" => "ActivityFinalNode",
        "DecisionNode" => "DecisionNode",
        "MergeNode" => "MergeNode",
        "ForkNode" => "ForkNode",
        "JoinNode" => "JoinNode",
        "ControlFlow" => "ControlFlow",
        "ObjectFlow" => "ObjectFlow",
        "InteractionLifeLine" | "LifeLine" => "Lifeline",
        "Message" => "Message",
        _ => return None,
    })
}

fn read_model(db: &Db, names: &mut HashMap<String, String>) -> (Model, HashMap<String, String>) {
    let mut m = Model::default();
    let mut stereotypes = HashMap::new();
    let Some(rows) = db.rows("MODEL_ELEMENT") else {
        return (m, stereotypes);
    };
    let mut parsed = Vec::new();
    for r in &rows.rows {
        let id = rows.get(r, "ID").text().unwrap_or_default();
        let ty = rows.get(r, "MODEL_TYPE").text().unwrap_or_default();
        let name = rows.get(r, "NAME").text().unwrap_or_default();
        names.insert(id.clone(), name.clone());
        if ty == "Stereotype" {
            stereotypes.insert(id.clone(), name.clone());
        }
        let Some(kind) = kind_of(&ty) else { continue };
        let Some(def) = rows.get(r, "DEFINITION").text().and_then(|d| parse(&d)) else {
            continue;
        };
        for c in def.children() {
            names.insert(c.id.clone(), c.name.clone().unwrap_or_default());
        }
        let owner = rows.get(r, "PARENT_ID").text();
        parsed.push((id, kind, ty, name, owner, def));
    }
    for (id, kind, ty, name, owner, def) in parsed {
        let mut e = El {
            id: id.clone(),
            kind: kind.into(),
            name,
            owner,
            ..El::default()
        };
        e.stereotypes = def
            .list("stereotypes")
            .iter()
            .filter_map(|v| match v {
                V::Ref(r) => stereotypes.get(&last_id(r)).cloned(),
                _ => None,
            })
            // VP's own profiles tag elements with their type (`«UseCase»` on a use case); that says nothing.
            .filter(|s: &String| !s.eq_ignore_ascii_case(&ty) && !s.eq_ignore_ascii_case(kind))
            .collect();
        e.is_abstract = def.str("abstract") == Some("T");
        if let Some(d) = def
            .str("documentation_plain")
            .or_else(|| def.str("description"))
        {
            e.doc = d.to_string();
        }
        for c in def.children() {
            match c.ty.as_str() {
                "Attribute" => {
                    let (type_ref, type_name) = type_of(c, "type", names);
                    e.attributes.push(Feature {
                        id: c.id.clone(),
                        visibility: visibility(c, "private"),
                        name: c.name.clone().unwrap_or_default(),
                        type_ref,
                        type_name,
                        multiplicity: c.str("multiplicity").unwrap_or("").to_string(),
                        default: c.str("initialValue_string").unwrap_or("").to_string(),
                        is_static: c.str("scope") == Some("classifier"),
                        ..Feature::default()
                    });
                }
                "Operation" => {
                    let mut params: Vec<Param> = c
                        .children()
                        .filter(|p| p.ty == "Parameter")
                        .map(|p| {
                            let (type_ref, type_name) = type_of(p, "type", names);
                            Param {
                                direction: "in".into(),
                                name: p.name.clone().unwrap_or_default(),
                                type_ref,
                                type_name,
                            }
                        })
                        .collect();
                    let (type_ref, type_name) = type_of(c, "returnType", names);
                    if type_ref.is_some() || !type_name.is_empty() {
                        params.push(Param {
                            direction: "return".into(),
                            type_ref,
                            type_name,
                            ..Param::default()
                        });
                    }
                    e.operations.push(Feature {
                        id: c.id.clone(),
                        visibility: visibility(c, "public"),
                        name: c.name.clone().unwrap_or_default(),
                        params,
                        is_abstract: c.str("abstract") == Some("T"),
                        ..Feature::default()
                    });
                }
                "EnumerationLiteral" => e.literals.push(c.name.clone().unwrap_or_default()),
                _ => {}
            }
        }
        match kind {
            "Association" => {
                let end = |k: &str| -> End {
                    let Some(o) = def.object(k) else {
                        return End::default();
                    };
                    End {
                        participant: o
                            .reference("EndModelElement")
                            .or_else(|| o.reference("type")),
                        name: o.name.clone().unwrap_or_default(),
                        multiplicity: o.str("multiplicity").unwrap_or("").to_string(),
                        aggregation: match o.num("aggregationKind").map(|v| v as u32) {
                            Some(66) => "shared",
                            Some(67) => "composite",
                            _ => "none",
                        }
                        .into(),
                        navigable: match o.num("navigable").map(|v| v as u32) {
                            Some(0) => Some(true),
                            Some(1) => Some(false),
                            _ => None,
                        },
                        visibility: String::new(),
                    }
                };
                // VP draws the diamond at the whole; in UML the aggregation is on the end at the whole too.
                e.ends = vec![end("from"), end("to")];
            }
            // VP's generalization goes from the general class to the specific one.
            "Generalization" => {
                e.source = def.reference("toModel");
                e.target = def.reference("fromModel");
            }
            k if crate::model::is_relation(k) => {
                e.source = def.reference("fromModel").or_else(|| def.reference("from"));
                e.target = def.reference("toModel").or_else(|| def.reference("to"));
                if k == "Transition" || k == "ControlFlow" {
                    e.guard = def.str("guard").unwrap_or("").to_string();
                }
            }
            "Comment" => {
                e.doc = def
                    .str("content")
                    .or_else(|| def.str("description"))
                    .unwrap_or("")
                    .to_string()
            }
            _ => {}
        }
        m.add(e);
    }
    (m, stereotypes)
}

fn diagram_kind(t: &str) -> DiagramKind {
    match t {
        "UseCaseDiagram" => DiagramKind::UseCase,
        "InteractionDiagram" | "SequenceDiagram" => DiagramKind::Sequence,
        "StateDiagram" | "StateMachineDiagram" => DiagramKind::State,
        "ActivityDiagram" => DiagramKind::Activity,
        _ => DiagramKind::Class,
    }
}

pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let db = Db::open(bytes).ok_or(Error::Empty)?;
    let mut names = HashMap::new();
    let (m, _) = read_model(&db, &mut names);
    let diagrams = db.rows("DIAGRAM").ok_or(Error::Empty)?;
    let shapes = db.rows("DIAGRAM_ELEMENT").ok_or(Error::Empty)?;
    let mut warnings = Vec::new();
    let mut pages = Vec::new();
    for d in &diagrams.rows {
        let id = diagrams.get(d, "ID").text().unwrap_or_default();
        let name = diagrams.get(d, "NAME").text().unwrap_or_default();
        let kind = diagram_kind(&diagrams.get(d, "DIAGRAM_TYPE").text().unwrap_or_default());
        let mut nodes = Vec::new();
        let mut index = HashMap::new();
        let mut connectors = Vec::new();
        for s in shapes
            .rows
            .iter()
            .filter(|s| shapes.get(s, "DIAGRAM_ID").text().as_deref() == Some(&id))
        {
            let Some(def) = shapes.get(s, "DEFINITION").text().and_then(|x| parse(&x)) else {
                continue;
            };
            let model = shapes
                .get(s, "MODEL_ELEMENT_ID")
                .text()
                .filter(|i| m.get(i).is_some());
            if def.get("_fromShape").is_some() || def.get("_toShape").is_some() {
                connectors.push((def, model));
                continue;
            }
            let shape_type = shapes.get(s, "SHAPE_TYPE").text().unwrap_or_default();
            let rect = Rect::new(
                def.num("x").unwrap_or(0.0),
                def.num("y").unwrap_or(0.0),
                def.num("width").unwrap_or(100.0),
                def.num("height").unwrap_or(50.0),
            );
            let mut v = NodeView {
                model: model.clone(),
                rect,
                ..NodeView::default()
            };
            if model.is_none() {
                v.text = def
                    .name
                    .clone()
                    .or_else(|| {
                        def.str("plainText")
                            .or_else(|| def.str("content"))
                            .map(str::to_string)
                    })
                    .unwrap_or_default();
                v.shape = Some(match shape_type.as_str() {
                    "NOTE" | "Note" => crate::build::note_shape(kind),
                    "SystemBoundary" | "Package" => "uml_system",
                    // Free text the author placed on the diagram.
                    "SEText" | "Text" | "FreeText" | "TextBox" => "free_text",
                    _ => "free_rectangle",
                });
            }
            index.insert(def.id.clone(), nodes.len());
            nodes.push(v);
        }
        let edges: Vec<EdgeView> = connectors
            .iter()
            .map(|(def, model)| {
                let end = |k: &str| def.reference(k).and_then(|r| index.get(&r).copied());
                EdgeView {
                    model: model.clone(),
                    from: end("_fromShape"),
                    to: end("_toShape"),
                    dashed: model.is_none(),
                    ..EdgeView::default()
                }
            })
            .collect();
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
    fn parses_definitions() {
        let o = parse(
            "a1:\"Order\":Class {\n\tx=10;\n\t_points=\"1,2;\";\n\tbackground=(\n\t\t1, \n\t\t2\n\t);\n\
             \t_captionUIModel=(\n\t\t@x=-4;, \n\t\t@visible=T;\n\t);\n\tChild=(\n\t\t{b2:\"id\":Attribute {\n\t\t\ttype_string=\"int\";\n\t\t}}\n\t);\n\
             \tfrom={c3:NULL:AssociationEnd {\n\t\ttype=<d:e4>;\n\t}};\n\tdoc=NULL;\n}",
        )
        .expect("parses");
        assert_eq!(o.id, "a1");
        assert_eq!(o.name.as_deref(), Some("Order"));
        assert_eq!(o.ty, "Class");
        assert_eq!(o.num("x"), Some(10.0));
        assert_eq!(o.children().next().unwrap().str("type_string"), Some("int"));
        assert_eq!(
            o.object("from").unwrap().reference("type").as_deref(),
            Some("e4")
        );
        assert_eq!(o.get("doc"), Some(&V::Null));
        assert!(matches!(o.get("_captionUIModel"), Some(V::List(l)) if l.len() == 2));
    }
}
