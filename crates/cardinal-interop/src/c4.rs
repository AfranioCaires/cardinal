// Writing to a String cannot fail.
#![allow(clippy::let_underscore_must_use)]

use std::collections::HashMap;
use std::fmt::Write as _;

use cardinal_core::c4::{description, kind_of, macro_name, name, tech};
use cardinal_core::shapes::C4;
use cardinal_core::{Diagram, Element, ElementId};

use crate::util::{one_line, plain_quote, Namer};

/// Identifiers for the C4 elements of `diagram`, made from their names: lowercase letters, digits and underscores,
/// numbered when two names collide.
fn ids(diagram: &Diagram) -> HashMap<ElementId, String> {
    let mut namer = Namer::separated("_");
    diagram
        .elements
        .iter()
        .filter(|e| kind_of(e).is_some())
        .map(|element| {
            let mut base: String = name(element)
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
            (element.id, namer.unique(&base))
        })
        .collect()
}

/// `text` inside double quotes, on one line with quotes inside it turned into single ones.
fn quoted(text: &str) -> String {
    format!("\"{}\"", plain_quote(text))
}

/// The C4 elements of `diagram` held directly by `holder` (top level when `None`), in drawing order.
fn held(diagram: &Diagram, holder: Option<ElementId>) -> impl Iterator<Item = &Element> {
    diagram
        .elements
        .iter()
        .filter(move |e| kind_of(e).is_some() && diagram.owner_path(e.id).get(1).copied() == holder)
}

/// The relations between C4 elements of `diagram`, as source, target, label and technology.
fn relations<'a>(
    diagram: &'a Diagram,
    ids: &'a HashMap<ElementId, String>,
) -> impl Iterator<Item = (&'a str, &'a str, &'a Element)> {
    diagram.elements.iter().filter_map(move |element| {
        let line = element.line()?;
        let (source, target) = (
            ids.get(&line.a.element?)?,
            ids.get(&line.line_end.element?)?,
        );
        Some((source.as_str(), target.as_str(), element))
    })
}

/// `diagram` as a Mermaid C4 diagram: `C4Component` when it shows components, `C4Container` when it shows containers,
/// else `C4Context`; boundaries become `System_Boundary` or `Container_Boundary` blocks.
pub fn mermaid_c4(diagram: &Diagram) -> String {
    let ids = ids(diagram);
    let has = |k: C4| diagram.elements.iter().any(|e| kind_of(e) == Some(k));
    let shown = [has(C4::Container) || has(C4::Database), has(C4::Component)];
    let level = shown.iter().rposition(|x| *x).map_or(0, |i| i + 1);
    let header = ["C4Context", "C4Container", "C4Component"][level];
    let mut out = format!("{header}\ntitle {}\n", one_line(&diagram.name));
    mermaid_level(diagram, &ids, None, 1, &mut out);
    for (source, target, element) in relations(diagram, &ids) {
        let label = quoted(element.text.trim());
        let _ = writeln!(out, "Rel({source}, {target}, {label})");
    }
    out
}

/// Writes the C4 elements held by `holder` at `depth` of indent, boundaries with their insides.
fn mermaid_level(
    diagram: &Diagram,
    ids: &HashMap<ElementId, String>,
    holder: Option<ElementId>,
    depth: usize,
    out: &mut String,
) {
    let pad = "  ".repeat(depth - 1);
    for element in held(diagram, holder) {
        let (Some(c4), Some(id)) = (kind_of(element), ids.get(&element.id)) else {
            continue;
        };
        let (title, desc, technology) = (
            quoted(name(element)),
            quoted(&description(element)),
            quoted(tech(element)),
        );
        let container = cardinal_core::extra::container_boundary(&element.extra);
        let text = macro_name(c4, container);
        let line = match c4 {
            C4::Person | C4::System | C4::External => format!("{text}({id}, {title}, {desc})"),
            C4::Container | C4::Database | C4::Component => {
                format!("{text}({id}, {title}, {technology}, {desc})")
            }
            C4::Boundary => {
                let _ = writeln!(out, "{pad}{text}({id}, {title}) {{");
                mermaid_level(diagram, ids, Some(element.id), depth + 1, out);
                let _ = writeln!(out, "{pad}}}");
                continue;
            }
        };
        let _ = writeln!(out, "{pad}{line}");
    }
}

/// `diagram` as a Structurizr DSL workspace. A system boundary becomes a software system holding the containers drawn
/// in it, a container boundary a container (inside a system of the same name) holding its components, and one
/// view shows the level the diagram draws, laid out left to right.
pub fn structurizr(diagram: &Diagram) -> String {
    let ids = ids(diagram);
    let mut out = String::from("workspace {\n    model {\n");
    let mut view = String::from("systemLandscape");
    for element in held(diagram, None) {
        let (Some(c4), Some(id)) = (kind_of(element), ids.get(&element.id)) else {
            continue;
        };
        let (title, desc, technology) = (
            quoted(name(element)),
            quoted(&description(element)),
            quoted(tech(element)),
        );
        match c4 {
            C4::Person => {
                let _ = writeln!(out, "        {id} = person {title} {desc}");
            }
            C4::System | C4::External => {
                let tag = [
                    String::new(),
                    " {\n            tags \"External\"\n        }".into(),
                ][(c4 == C4::External) as usize]
                    .clone();
                let _ = writeln!(out, "        {id} = softwareSystem {title} {desc}{tag}");
            }
            C4::Container | C4::Database | C4::Component => {
                let _ = writeln!(out, "        {id} = softwareSystem {title} {desc} {{");
                let _ = writeln!(
                    out,
                    "            {id}_part = container {title} {desc} {technology}"
                );
                let _ = writeln!(out, "        }}");
            }
            C4::Boundary if cardinal_core::extra::container_boundary(&element.extra) => {
                let _ = writeln!(out, "        {id}_system = softwareSystem {title} {{");
                let _ = writeln!(
                    out,
                    "            {id} = container {title} {desc} {technology} {{"
                );
                for child in held(diagram, Some(element.id)) {
                    let Some(cid) = ids.get(&child.id) else {
                        continue;
                    };
                    let (cn, cd, ct) = (
                        quoted(name(child)),
                        quoted(&description(child)),
                        quoted(tech(child)),
                    );
                    let _ = writeln!(out, "                {cid} = component {cn} {cd} {ct}");
                }
                let _ = writeln!(out, "            }}\n        }}");
                view = format!("component {id}");
            }
            C4::Boundary => {
                let _ = writeln!(out, "        {id} = softwareSystem {title} {desc} {{");
                for child in held(diagram, Some(element.id)) {
                    let Some(cid) = ids.get(&child.id) else {
                        continue;
                    };
                    let (cn, cd, ct) = (
                        quoted(name(child)),
                        quoted(&description(child)),
                        quoted(tech(child)),
                    );
                    let db = [
                        String::new(),
                        " {\n                tags \"Database\"\n            }".into(),
                    ][(kind_of(child) == Some(C4::Database)) as usize]
                        .clone();
                    let _ = writeln!(out, "            {cid} = container {cn} {cd} {ct}{db}");
                }
                let _ = writeln!(out, "        }}");
                view = format!("container {id}");
            }
        }
    }
    out.push('\n');
    for (source, target, element) in relations(diagram, &ids) {
        let _ = writeln!(
            out,
            "        {source} -> {target} {}",
            quoted(element.text.trim())
        );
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
        let mut diagram = Diagram::new(DiagramKind::C4, "Shop");
        let def = |id| shapes::def(id).unwrap();
        let user = create_shape(&mut diagram, def("c4_person"), Point::new(0.0, 0.0));
        let shop = create_shape(&mut diagram, def("c4_system"), Point::new(300.0, 0.0));
        diagram
            .get_mut(user)
            .unwrap()
            .set_text("Customer\nBuys things".into());
        diagram
            .get_mut(shop)
            .unwrap()
            .set_text("Online shop".into());
        let element_id = connect_shapes(&mut diagram, user, shop).unwrap()[0];
        diagram.get_mut(element_id).unwrap().text = "Uses".into();
        diagram
    }

    #[test]
    fn a_context_diagram_writes_people_systems_and_relations() {
        let mermaid = mermaid_c4(&shop());
        assert!(mermaid.starts_with("C4Context\ntitle Shop\n"));
        assert!(mermaid.contains("Person(customer, \"Customer\", \"Buys things\")"));
        assert!(mermaid.contains("Rel(customer, online_shop, \"Uses\")"));
        let text = structurizr(&shop());
        assert!(text.contains("customer = person \"Customer\" \"Buys things\""));
        assert!(text.contains("customer -> online_shop \"Uses\""));
        assert!(text.contains("systemLandscape {"));
    }

    #[test]
    fn a_zoomed_in_system_nests_its_containers() {
        let diagram = shop();
        let shop_id = diagram
            .elements
            .iter()
            .find(|e| e.text == "Online shop")
            .unwrap()
            .id;
        let (mut inner, boundary) = cardinal_core::c4::zoom_in(&diagram, shop_id).unwrap();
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
        let mermaid = mermaid_c4(&inner);
        assert!(mermaid.starts_with("C4Container"));
        assert!(mermaid.contains("System_Boundary(online_shop, \"Online shop\") {\n  Container(web_app, \"Web app\", \"React\", \"\")\n}"));
        let text = structurizr(&inner);
        assert!(text.contains("web_app = container \"Web app\" \"\" \"React\""));
        assert!(text.contains("container online_shop {"));
    }
}
