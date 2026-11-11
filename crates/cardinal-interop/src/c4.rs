use std::collections::HashMap;
use std::fmt::Write as _;

use cardinal_core::c4::{description, kind_of, name, tech};
use cardinal_core::extra::BOUNDARY_OF;
use cardinal_core::shapes::C4;
use cardinal_core::{Diagram, Element, ElementId};

/// Identifiers for the C4 elements of `d`, made from their names: lowercase letters, digits and underscores,
/// numbered when two names collide.
fn ids(d: &Diagram) -> HashMap<ElementId, String> {
    let mut used: HashMap<String, usize> = HashMap::new();
    d.elements
        .iter()
        .filter(|e| kind_of(e).is_some())
        .map(|e| {
            let mut base: String = name(e)
                .chars()
                .map(|c| [c.to_ascii_lowercase(), '_'][!c.is_ascii_alphanumeric() as usize])
                .collect::<String>()
                .split('_')
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("_");
            if base.is_empty() || base.starts_with(|c: char| c.is_ascii_digit()) {
                base.insert_str(0, "e_");
            }
            let n = used.entry(base.clone()).or_insert(0);
            *n += 1;
            let id = [format!("{base}_{n}"), base][(*n == 1) as usize].clone();
            (e.id, id)
        })
        .collect()
}

/// `s` inside double quotes, with quotes inside it turned into single ones.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "'"))
}

/// The C4 elements of `d` held directly by `holder` (top level when `None`), in drawing order.
fn held<'a>(d: &'a Diagram, holder: Option<ElementId>) -> impl Iterator<Item = &'a Element> {
    d.elements
        .iter()
        .filter(move |e| kind_of(e).is_some() && d.owner_path(e.id).get(1).copied() == holder)
}

/// The relations between C4 elements of `d`, as source, target, label and technology.
fn relations<'a>(
    d: &'a Diagram,
    ids: &'a HashMap<ElementId, String>,
) -> impl Iterator<Item = (&'a str, &'a str, &'a Element)> {
    d.elements.iter().filter_map(move |e| {
        let l = e.line()?;
        let (a, b) = (ids.get(&l.a.element?)?, ids.get(&l.b.element?)?);
        Some((a.as_str(), b.as_str(), e))
    })
}

/// `d` as a Mermaid C4 diagram: `C4Component` when it shows components, `C4Container` when it shows containers,
/// else `C4Context`; boundaries become `System_Boundary` or `Container_Boundary` blocks.
pub fn mermaid_c4(d: &Diagram) -> String {
    let ids = ids(d);
    let has = |k: C4| d.elements.iter().any(|e| kind_of(e) == Some(k));
    let shown = [has(C4::Container) || has(C4::Database), has(C4::Component)];
    let level = shown.iter().rposition(|x| *x).map_or(0, |i| i + 1);
    let header = ["C4Context", "C4Container", "C4Component"][level];
    let mut out = format!("{header}\ntitle {}\n", d.name);
    mermaid_level(d, &ids, None, 1, &mut out);
    for (a, b, e) in relations(d, &ids) {
        let label = quoted(e.text.trim());
        let _ = writeln!(out, "Rel({a}, {b}, {label})");
    }
    out
}

/// Writes the C4 elements held by `holder` at `depth` of indent, boundaries with their insides.
fn mermaid_level(
    d: &Diagram,
    ids: &HashMap<ElementId, String>,
    holder: Option<ElementId>,
    depth: usize,
    out: &mut String,
) {
    let pad = "  ".repeat(depth - 1);
    for e in held(d, holder) {
        let (Some(k), Some(id)) = (kind_of(e), ids.get(&e.id)) else {
            continue;
        };
        let (n, desc, t) = (quoted(name(e)), quoted(&description(e)), quoted(tech(e)));
        let line = match k {
            C4::Person => format!("Person({id}, {n}, {desc})"),
            C4::System => format!("System({id}, {n}, {desc})"),
            C4::External => format!("System_Ext({id}, {n}, {desc})"),
            C4::Container => format!("Container({id}, {n}, {t}, {desc})"),
            C4::Database => format!("ContainerDb({id}, {n}, {t}, {desc})"),
            C4::Component => format!("Component({id}, {n}, {t}, {desc})"),
            C4::Boundary => {
                let kind = ["System_Boundary", "Container_Boundary"]
                    [e.extra.get(BOUNDARY_OF).is_some_and(|v| v == "container") as usize];
                let _ = writeln!(out, "{pad}{kind}({id}, {n}) {{");
                mermaid_level(d, ids, Some(e.id), depth + 1, out);
                let _ = writeln!(out, "{pad}}}");
                continue;
            }
        };
        let _ = writeln!(out, "{pad}{line}");
    }
}

/// `d` as a Structurizr DSL workspace. A system boundary becomes a software system holding the containers drawn
/// in it, a container boundary a container (inside a system of the same name) holding its components, and one
/// view shows the level the diagram draws, laid out left to right.
pub fn structurizr(d: &Diagram) -> String {
    let ids = ids(d);
    let mut out = String::from("workspace {\n    model {\n");
    let mut view = String::from("systemLandscape");
    for e in held(d, None) {
        let (Some(k), Some(id)) = (kind_of(e), ids.get(&e.id)) else {
            continue;
        };
        let (n, desc, t) = (quoted(name(e)), quoted(&description(e)), quoted(tech(e)));
        match k {
            C4::Person => {
                let _ = writeln!(out, "        {id} = person {n} {desc}");
            }
            C4::System | C4::External => {
                let tag = [
                    String::new(),
                    " {\n            tags \"External\"\n        }".into(),
                ][(k == C4::External) as usize]
                    .clone();
                let _ = writeln!(out, "        {id} = softwareSystem {n} {desc}{tag}");
            }
            C4::Container | C4::Database | C4::Component => {
                let _ = writeln!(out, "        {id} = softwareSystem {n} {desc} {{");
                let _ = writeln!(out, "            {id}_part = container {n} {desc} {t}");
                let _ = writeln!(out, "        }}");
            }
            C4::Boundary if e.extra.get(BOUNDARY_OF).is_some_and(|v| v == "container") => {
                let _ = writeln!(out, "        {id}_system = softwareSystem {n} {{");
                let _ = writeln!(out, "            {id} = container {n} {desc} {t} {{");
                for c in held(d, Some(e.id)) {
                    let Some(cid) = ids.get(&c.id) else { continue };
                    let (cn, cd, ct) = (quoted(name(c)), quoted(&description(c)), quoted(tech(c)));
                    let _ = writeln!(out, "                {cid} = component {cn} {cd} {ct}");
                }
                let _ = writeln!(out, "            }}\n        }}");
                view = format!("component {id}");
            }
            C4::Boundary => {
                let _ = writeln!(out, "        {id} = softwareSystem {n} {desc} {{");
                for c in held(d, Some(e.id)) {
                    let Some(cid) = ids.get(&c.id) else { continue };
                    let (cn, cd, ct) = (quoted(name(c)), quoted(&description(c)), quoted(tech(c)));
                    let db = [
                        String::new(),
                        " {\n                tags \"Database\"\n            }".into(),
                    ][(kind_of(c) == Some(C4::Database)) as usize]
                        .clone();
                    let _ = writeln!(out, "            {cid} = container {cn} {cd} {ct}{db}");
                }
                let _ = writeln!(out, "        }}");
                view = format!("container {id}");
            }
        }
    }
    out.push('\n');
    for (a, b, e) in relations(d, &ids) {
        let _ = writeln!(out, "        {a} -> {b} {}", quoted(e.text.trim()));
    }
    out.push_str("    }\n\n    views {\n");
    let _ = writeln!(
        out,
        "        {view} {{\n            include *\n            autolayout lr\n        }}"
    );
    out.push_str("        theme default\n    }\n}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::edit::{connect_shapes, create_shape};
    use cardinal_core::{shapes, DiagramKind, Point};

    fn shop() -> Diagram {
        let mut d = Diagram::new(DiagramKind::C4, "Shop");
        let def = |id| shapes::def(id).unwrap();
        let user = create_shape(&mut d, def("c4_person"), Point::new(0.0, 0.0));
        let shop = create_shape(&mut d, def("c4_system"), Point::new(300.0, 0.0));
        d.get_mut(user)
            .unwrap()
            .set_text("Customer\nBuys things".into());
        d.get_mut(shop).unwrap().set_text("Online shop".into());
        let l = connect_shapes(&mut d, user, shop).unwrap()[0];
        d.get_mut(l).unwrap().text = "Uses".into();
        d
    }

    #[test]
    fn a_context_diagram_writes_people_systems_and_relations() {
        let m = mermaid_c4(&shop());
        assert!(m.starts_with("C4Context\ntitle Shop\n"));
        assert!(m.contains("Person(customer, \"Customer\", \"Buys things\")"));
        assert!(m.contains("Rel(customer, online_shop, \"Uses\")"));
        let s = structurizr(&shop());
        assert!(s.contains("customer = person \"Customer\" \"Buys things\""));
        assert!(s.contains("customer -> online_shop \"Uses\""));
        assert!(s.contains("systemLandscape {"));
    }

    #[test]
    fn a_zoomed_in_system_nests_its_containers() {
        let d = shop();
        let shop_id = d
            .elements
            .iter()
            .find(|e| e.text == "Online shop")
            .unwrap()
            .id;
        let (mut inner, boundary) = cardinal_core::c4::zoom_in(&d, shop_id).unwrap();
        let def = shapes::def("c4_container").unwrap();
        let at = inner.get(boundary).unwrap().bounds.center();
        let web = create_shape(&mut inner, def, at);
        inner.get_mut(web).unwrap().set_text("Web app".into());
        inner
            .get_mut(web)
            .unwrap()
            .extra
            .insert("tech".into(), "React".into());
        inner.adopt(&[web]);
        let m = mermaid_c4(&inner);
        assert!(m.starts_with("C4Container"));
        assert!(m.contains("System_Boundary(online_shop, \"Online shop\") {\n  Container(web_app, \"Web app\", \"React\", \"\")\n}"));
        let s = structurizr(&inner);
        assert!(s.contains("web_app = container \"Web app\" \"\" \"React\""));
        assert!(s.contains("container online_shop {"));
    }
}
