//! Visual Paradigm projects (`.vpp`).
//!
//! A `.vpp` is an SQLite database. `MODEL_ELEMENT` holds the model, `DIAGRAM` the diagrams and
//! `DIAGRAM_ELEMENT` the shapes and connectors on them. Each row keeps its content in a text `DEFINITION`:
//! `id:"name":Type { key=value; ... }`, where values are `NULL`, `T`/`F`, numbers, `"strings"`, references
//! `<id>`, lists `( a, b )`, nested objects `{ ... }` and attribute sets `@key=value;`. Attributes, operations
//! and association ends are nested objects of their owner.

use std::collections::HashMap;

use cardinal_core::{DiagramKind, Rect};
use cardinal_i18n::tr;
use cardinal_readers::sqlite::{self, Db};

use crate::model::{self, draw, EdgeView, El, End, Feature, Model, NodeView, Param};
use crate::{build, Error, Import, Page};

/// Whether `bytes` is a Visual Paradigm project.
pub fn looks_like(bytes: &[u8]) -> bool {
    sqlite::is_sqlite(bytes)
        && Db::open(bytes).is_some_and(|db| {
            let tables = db.tables();
            ["MODEL_ELEMENT", "DIAGRAM", "DIAGRAM_ELEMENT"]
                .iter()
                .all(|n| tables.iter().any(|x| x.name == *n))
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
    fn get(&self, text: &str) -> Option<&V> {
        self.fields.iter().find(|(n, _)| n == text).map(|(_, v)| v)
    }

    fn str(&self, text: &str) -> Option<&str> {
        match self.get(text)? {
            V::Str(value) | V::Atom(value) => Some(value),
            _ => None,
        }
    }

    fn num(&self, text: &str) -> Option<f32> {
        match self.get(text)? {
            V::Atom(value) => value.parse().ok(),
            V::Str(value) => value.parse().ok(),
            _ => None,
        }
    }

    /// The id a reference field points at (the last segment of `<a:b:c>`).
    fn reference(&self, text: &str) -> Option<String> {
        match self.get(text)? {
            V::Ref(path) => Some(last_id(path)),
            _ => None,
        }
    }

    fn list(&self, text: &str) -> &[V] {
        match self.get(text) {
            Some(V::List(items)) => items,
            _ => &[],
        }
    }

    fn children(&self) -> impl Iterator<Item = &Obj> {
        self.list("Child").iter().filter_map(|v| match v {
            V::Obj(object) => Some(object.as_ref()),
            _ => None,
        })
    }

    fn object(&self, text: &str) -> Option<&Obj> {
        match self.get(text)? {
            V::Obj(object) => Some(object),
            _ => None,
        }
    }
}

/// The element id a reference names: `<diagram:shape>` and `<a:b:c>` paths end with it; `$` separates
/// members of a profile.
fn last_id(text: &str) -> String {
    text.rsplit(':')
        .next()
        .unwrap_or(text)
        .rsplit('$')
        .next()
        .unwrap_or(text)
        .to_string()
}

struct P<'a> {
    bytes: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.bytes.len() && self.bytes[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.bytes.get(self.i).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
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
        while self.i < self.bytes.len() {
            let byte = self.bytes[self.i];
            self.i += 1;
            match byte {
                b'\\' if self.i < self.bytes.len() => {
                    let escaped = self.bytes[self.i];
                    self.i += 1;
                    out.push(match escaped {
                        b'n' => b'\n',
                        b't' => b'\t',
                        b'r' => b'\r',
                        other => other,
                    });
                }
                b'"' => break,
                _ => out.push(byte),
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Characters up to one of `stop` (not consumed), trimmed.
    fn until(&mut self, stop: &[u8]) -> String {
        let start = self.i;
        while self.i < self.bytes.len() && !stop.contains(&self.bytes[self.i]) {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.bytes[start..self.i])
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
                let text = self.until(b":");
                (text != "NULL").then_some(text)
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
            let value = self.value(depth + 1);
            self.eat(b';');
            fields.push((key, value));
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
                let path = self.until(b">");
                self.eat(b'>');
                V::Ref(path)
            }
            Some(b'{') => {
                self.i += 1;
                let object = self.object(depth);
                self.eat(b'}');
                object.map_or(V::Null, |o| V::Obj(Box::new(o)))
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
                            let key = self.until(b"=");
                            self.eat(b'=');
                            let value = self.value(depth + 1);
                            self.eat(b';');
                            items.push(V::Attr(key, Box::new(value)));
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
                let atom = self.until(b";,)}");
                if atom == "NULL" {
                    V::Null
                } else {
                    V::Atom(atom)
                }
            }
        }
    }
}

fn parse(def: &str) -> Option<Obj> {
    P {
        bytes: def.as_bytes(),
        i: 0,
    }
    .object(0)
}

// ---------------------------------------------------------------------------------------------------------
// The model.

fn visibility(object: &Obj, default: &str) -> String {
    match object.num("visibility").map(|v| v as u32) {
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
fn type_of(object: &Obj, field: &str, names: &HashMap<String, String>) -> (Option<String>, String) {
    if let Some(reference) = object.reference(field) {
        let name = names.get(&reference).cloned().unwrap_or_default();
        return (Some(reference), name);
    }
    (
        None,
        object
            .str(&format!("{field}_string"))
            .unwrap_or("")
            .to_string(),
    )
}

/// The UML metaclass of a VP model type, or `None` for types Cardinal does not draw.
fn kind_of(model_type: &str) -> Option<&str> {
    Some(match model_type {
        "Model" => "Package",
        "NOTE" | "Note" => "Comment",
        "Realization" => "InterfaceRealization",
        "Usage" | "Abstraction" => "Dependency",
        "State2" => "State",
        "InitialPseudoState" => "Pseudostate",
        "Transition2" => "Transition",
        "ActivityAction" | "Action" => "OpaqueAction",
        "ActivityInitialNode" => "InitialNode",
        "InteractionLifeLine" | "LifeLine" => "Lifeline",
        "Class"
        | "Interface"
        | "Enumeration"
        | "DataType"
        | "Package"
        | "Actor"
        | "UseCase"
        | "Component"
        | "Node"
        | "Artifact"
        | "InstanceSpecification"
        | "Association"
        | "Generalization"
        | "InterfaceRealization"
        | "Dependency"
        | "Include"
        | "Extend"
        | "State"
        | "FinalState"
        | "Transition"
        | "Activity"
        | "InitialNode"
        | "ActivityFinalNode"
        | "DecisionNode"
        | "MergeNode"
        | "ForkNode"
        | "JoinNode"
        | "ControlFlow"
        | "ObjectFlow"
        | "Message" => model_type,
        _ => return None,
    })
}

fn read_model(
    db: &Db,
    names: &mut HashMap<String, String>,
    warnings: &mut Vec<String>,
) -> Result<Model, Error> {
    let mut model = Model::default();
    let mut stereotypes = HashMap::new();
    let rows = db
        .rows("MODEL_ELEMENT")
        .ok_or_else(|| Error::Missing("MODEL_ELEMENT".into()))?;
    let mut unparsed = 0;
    let mut parsed = Vec::new();
    for row in &rows.rows {
        let id = rows.get(row, "ID").text().unwrap_or_default();
        let ty = rows.get(row, "MODEL_TYPE").text().unwrap_or_default();
        let name = rows.get(row, "NAME").text().unwrap_or_default();
        names.insert(id.clone(), name.clone());
        if ty == "Stereotype" {
            stereotypes.insert(id.clone(), name.clone());
        }
        let Some(kind) = kind_of(&ty).map(str::to_string) else {
            continue;
        };
        let Some(def) = rows.get(row, "DEFINITION").text().and_then(|d| parse(&d)) else {
            unparsed += 1;
            continue;
        };
        for child in def.children() {
            names.insert(child.id.clone(), child.name.clone().unwrap_or_default());
        }
        let owner = rows.get(row, "PARENT_ID").text();
        parsed.push((id, kind, ty, name, owner, def));
    }
    for (id, kind, ty, name, owner, def) in parsed {
        let mut element = El {
            id,
            kind: kind.clone(),
            name,
            owner,
            ..El::default()
        };
        element.stereotypes = def
            .list("stereotypes")
            .iter()
            .filter_map(|v| match v {
                V::Ref(path) => stereotypes.get(&last_id(path)).cloned(),
                _ => None,
            })
            // VP's own profiles tag elements with their type (`«UseCase»` on a use case); that says nothing.
            .filter(|s: &String| !s.eq_ignore_ascii_case(&ty) && !s.eq_ignore_ascii_case(&kind))
            .collect();
        element.is_abstract = def.str("abstract") == Some("T");
        if let Some(doc) = def
            .str("documentation_plain")
            .or_else(|| def.str("description"))
        {
            element.doc = doc.to_string();
        }
        for child in def.children() {
            match child.ty.as_str() {
                "Attribute" => {
                    let (type_ref, type_name) = type_of(child, "type", names);
                    element.attributes.push(Feature {
                        id: child.id.clone(),
                        visibility: visibility(child, "private"),
                        name: child.name.clone().unwrap_or_default(),
                        type_ref,
                        type_name,
                        multiplicity: child.str("multiplicity").unwrap_or("").to_string(),
                        default: child.str("initialValue_string").unwrap_or("").to_string(),
                        is_static: child.str("scope") == Some("classifier"),
                        ..Feature::default()
                    });
                }
                "Operation" => {
                    let mut params: Vec<Param> = child
                        .children()
                        .filter(|p| p.ty == "Parameter")
                        .map(|param| {
                            let (type_ref, type_name) = type_of(param, "type", names);
                            Param {
                                direction: "in".into(),
                                name: param.name.clone().unwrap_or_default(),
                                type_ref,
                                type_name,
                            }
                        })
                        .collect();
                    let (type_ref, type_name) = type_of(child, "returnType", names);
                    if type_ref.is_some() || !type_name.is_empty() {
                        params.push(Param {
                            direction: "return".into(),
                            type_ref,
                            type_name,
                            ..Param::default()
                        });
                    }
                    element.operations.push(Feature {
                        id: child.id.clone(),
                        visibility: visibility(child, "public"),
                        name: child.name.clone().unwrap_or_default(),
                        params,
                        is_abstract: child.str("abstract") == Some("T"),
                        ..Feature::default()
                    });
                }
                "EnumerationLiteral" => element
                    .literals
                    .push(child.name.clone().unwrap_or_default()),
                _ => {}
            }
        }
        match kind.as_str() {
            "Association" => {
                let end = |k: &str| -> End {
                    let Some(object) = def.object(k) else {
                        return End::default();
                    };
                    End {
                        participant: object
                            .reference("EndModelElement")
                            .or_else(|| object.reference("type")),
                        name: object.name.clone().unwrap_or_default(),
                        multiplicity: object.str("multiplicity").unwrap_or("").to_string(),
                        aggregation: match object.num("aggregationKind").map(|v| v as u32) {
                            Some(66) => "shared",
                            Some(67) => "composite",
                            _ => "none",
                        }
                        .into(),
                        navigable: match object.num("navigable").map(|v| v as u32) {
                            Some(0) => Some(true),
                            Some(1) => Some(false),
                            _ => None,
                        },
                    }
                };
                // VP draws the diamond at the whole; in UML the aggregation is on the end at the whole too.
                element.ends = vec![end("from"), end("to")];
            }
            // VP's generalization goes from the general class to the specific one.
            "Generalization" => {
                element.source = def.reference("toModel");
                element.target = def.reference("fromModel");
            }
            relation if model::is_relation(relation) => {
                element.source = def.reference("fromModel").or_else(|| def.reference("from"));
                element.target = def.reference("toModel").or_else(|| def.reference("to"));
                if relation == "Transition" || relation == "ControlFlow" {
                    element.guard = def.str("guard").unwrap_or("").to_string();
                }
            }
            "Comment" => {
                element.doc = def
                    .str("content")
                    .or_else(|| def.str("description"))
                    .unwrap_or("")
                    .to_string()
            }
            _ => {}
        }
        model.add(element);
    }
    if unparsed > 0 {
        warnings.push(tr!("uml.warn.unparsed_definitions", count = unparsed));
    }
    Ok(model)
}

fn diagram_kind(diagram_type: &str) -> DiagramKind {
    match diagram_type {
        "InteractionDiagram" => DiagramKind::Sequence,
        other => build::kind_from_name(other).unwrap_or(DiagramKind::Class),
    }
}

pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let db = Db::open(bytes).ok_or(Error::Unreadable)?;
    let table = |name: &str| db.rows(name).ok_or_else(|| Error::Missing(name.into()));
    let mut warnings = Vec::new();
    let mut names = HashMap::new();
    let model = read_model(&db, &mut names, &mut warnings)?;
    let diagrams = table("DIAGRAM")?;
    let shapes = table("DIAGRAM_ELEMENT")?;
    let mut pages = Vec::new();
    for diagram_row in &diagrams.rows {
        let id = diagrams.get(diagram_row, "ID").text().unwrap_or_default();
        let name = diagrams.get(diagram_row, "NAME").text().unwrap_or_default();
        let kind = diagram_kind(
            &diagrams
                .get(diagram_row, "DIAGRAM_TYPE")
                .text()
                .unwrap_or_default(),
        );
        let mut nodes = Vec::new();
        let mut index = HashMap::new();
        let mut connectors = Vec::new();
        let mut unparsed = 0;
        for shape_row in shapes
            .rows
            .iter()
            .filter(|s| shapes.get(s, "DIAGRAM_ID").text().as_deref() == Some(&id))
        {
            let Some(def) = shapes
                .get(shape_row, "DEFINITION")
                .text()
                .and_then(|x| parse(&x))
            else {
                unparsed += 1;
                continue;
            };
            let element_id = shapes
                .get(shape_row, "MODEL_ELEMENT_ID")
                .text()
                .filter(|i| model.get(i).is_some());
            if def.get("_fromShape").is_some() || def.get("_toShape").is_some() {
                connectors.push((def, element_id));
                continue;
            }
            let shape_type = shapes
                .get(shape_row, "SHAPE_TYPE")
                .text()
                .unwrap_or_default();
            let rect = Rect::new(
                def.num("x").unwrap_or(0.0),
                def.num("y").unwrap_or(0.0),
                def.num("width").unwrap_or(100.0),
                def.num("height").unwrap_or(50.0),
            );
            let mut node_view = NodeView {
                model: element_id.clone(),
                rect,
                ..NodeView::default()
            };
            if element_id.is_none() {
                node_view.text = def
                    .name
                    .clone()
                    .or_else(|| {
                        def.str("plainText")
                            .or_else(|| def.str("content"))
                            .map(str::to_string)
                    })
                    .unwrap_or_default();
                node_view.shape = Some(match shape_type.as_str() {
                    "NOTE" | "Note" => build::note_shape(kind),
                    "SystemBoundary" | "Package" => "uml_system",
                    // Free text the author placed on the diagram.
                    "SEText" | "Text" | "FreeText" | "TextBox" => "free_text",
                    _ => "free_rectangle",
                });
            }
            index.insert(def.id, nodes.len());
            nodes.push(node_view);
        }
        if unparsed > 0 {
            warnings.push(tr!("uml.warn.unparsed_definitions", count = unparsed));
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
            diagram: draw(&model, kind, &name, &nodes, &edges, &mut warnings),
        });
    }
    model::finish(&model, pages, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_definitions() {
        let object = parse(
            "a1:\"Order\":Class {\n\tx=10;\n\t_points=\"1,2;\";\n\tbackground=(\n\t\t1, \n\t\t2\n\t);\n\
             \t_captionUIModel=(\n\t\t@x=-4;, \n\t\t@visible=T;\n\t);\n\tChild=(\n\t\t{b2:\"id\":Attribute {\n\t\t\ttype_string=\"int\";\n\t\t}}\n\t);\n\
             \tfrom={c3:NULL:AssociationEnd {\n\t\ttype=<d:e4>;\n\t}};\n\tdoc=NULL;\n}",
        )
        .expect("parses");
        assert_eq!(object.id, "a1");
        assert_eq!(object.name.as_deref(), Some("Order"));
        assert_eq!(object.ty, "Class");
        assert_eq!(object.num("x"), Some(10.0));
        assert_eq!(
            object.children().next().unwrap().str("type_string"),
            Some("int")
        );
        assert_eq!(
            object.object("from").unwrap().reference("type").as_deref(),
            Some("e4")
        );
        assert_eq!(object.get("doc"), Some(&V::Null));
        assert!(matches!(object.get("_captionUIModel"), Some(V::List(items)) if items.len() == 2));
    }
}
