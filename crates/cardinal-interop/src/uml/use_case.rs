use cardinal_core::extra::mermaid as keys;
use cardinal_core::Diagram;

use super::*;

/// PlantUML use case diagram, left to right: actors, then one `rectangle` per system boundary holding the use
/// cases whose center lies inside it, the remaining use cases, and the relationships. Include and extend are
/// dashed arrows labelled `<<include>>` and `<<extend>>`.
pub(super) fn plantuml(diagram: &Diagram) -> String {
    let actors: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Actor).collect();
    let cases: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Ellipse).collect();
    let systems: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Boundary).collect();
    let ids = idents(actors.iter().chain(&cases).copied(), |e| e.text.trim());
    let mut out = Dialect::PlantUml.header(diagram, "");
    out.push_str("left to right direction\n");
    for actor in &actors {
        out.push_str(&format!(
            "actor \"{}\" as {}\n",
            safe_line(&actor.text),
            ids[&actor.id]
        ));
    }
    let system_of = |e: &Element| {
        systems
            .iter()
            .position(|s| s.bounds.contains(e.bounds.center()))
    };
    let case = |e: &Element| format!("usecase \"{}\" as {}", safe_line(&e.text), ids[&e.id]);
    for (i, element) in systems.iter().enumerate() {
        out.push_str(&format!("rectangle \"{}\" {{\n", safe_line(&element.text)));
        for use_case in cases.iter().filter(|c| system_of(c) == Some(i)) {
            out.push_str(&format!("  {}\n", case(use_case)));
        }
        out.push_str("}\n");
    }
    for use_case in cases.iter().filter(|c| system_of(c).is_none()) {
        out.push_str(&format!("{}\n", case(use_case)));
    }
    for link in Link::all(diagram) {
        let (Some(from), Some(to)) = (ids.get(&link.a), ids.get(&link.element_id)) else {
            continue;
        };
        out.push_str(&format!(
            "{}\n",
            relation_line(link.relation(diagram), from, to, &link)
        ));
    }
    out.push_str(Dialect::PlantUml.footer());
    out
}

/// The relation a Mermaid use case operator draws.
fn relation_of(operator: &str) -> Relation {
    match operator {
        "..> : include" => Relation::Include,
        "..> : extend" => Relation::Extend,
        "--|>" => Relation::Generalization,
        _ => Relation::Association,
    }
}

/// The operator a line is written with when the text it came from said nothing more: include, extend and
/// generalization by their relation, anything else as an association with the arrowheads it draws.
fn plain_operator(relation: Option<Relation>, line: &Element) -> &'static str {
    let heads = line.line().map(|l| (l.a.arrow, l.line_end.arrow));
    match (relation, heads) {
        (Some(Relation::Include), _) => "..> : include",
        (Some(Relation::Extend), _) => "..> : extend",
        (Some(Relation::Generalization), _) => "--|>",
        (_, Some((false, true))) => "-->",
        (_, Some((true, false))) => "<--",
        _ => "--",
    }
}

/// A Mermaid label: a Markdown string when it was one, else a quoted string with quotes as entities.
fn mermaid_label(element: &Element) -> String {
    let text = element.text.trim();
    let markdown = element
        .extra
        .get(keys::MARKDOWN)
        .is_some_and(|v| v == "true");
    if markdown {
        format!("\"`{text}`\"")
    } else {
        format!("\"{}\"", one_line(text).replace('"', "#quot;"))
    }
}

/// The declaration of an actor, use case or boundary: its id, label, metadata, stereotype and classes.
fn declaration(element: &Element, id: &str, brackets: (&str, &str)) -> String {
    let mut out = id.to_string();
    let markdown = element.extra.contains_key(keys::MARKDOWN);
    if element.text.trim() != id || markdown {
        out.push_str(&format!(
            "{}{}{}",
            brackets.0,
            mermaid_label(element),
            brackets.1
        ));
    }
    if let Some(meta) = element.extra.get(keys::TYPE) {
        out.push_str(&format!("@{{ {meta} }}"));
    }
    if let Some(stereotype) = element.extra.get(keys::STEREOTYPE) {
        out.push_str(&format!(" <<{stereotype}>>"));
    }
    if let Some(classes) = element.extra.get(keys::CLASS) {
        out.push_str(&format!(":::{classes}"));
    }
    out
}

/// Mermaid `usecase-beta` diagram: actors and use cases, one `systemBoundary` block per system boundary holding
/// what lies inside it, notes, the relationships, and the statements kept from Mermaid as written.
pub(super) fn mermaid(diagram: &Diagram) -> String {
    let actors: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Actor).collect();
    let cases: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Ellipse).collect();
    let systems: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Boundary).collect();
    let notes: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Note).collect();
    let named = actors.iter().chain(&cases).chain(&systems).copied();
    let ids = idents(named, |e| {
        e.extra.get(keys::ID).map_or(e.text.trim(), String::as_str)
    });
    let mut out = Dialect::Mermaid.header(diagram, "usecase-beta");
    if let Some(direction) = diagram.extra.get(keys::DIRECTION) {
        out.push_str(&format!("direction {direction}\n"));
    }
    let system_of = |e: &Element| {
        systems
            .iter()
            .position(|s| s.id != e.id && s.bounds.contains(e.bounds.center()))
    };
    let line = |e: &Element| {
        let id = ids.get(&e.id).map_or("", String::as_str);
        let rectangle = e.extra.get(keys::SHAPE).is_some_and(|s| s == "[]");
        let decl = declaration(e, id, [("(", ")"), ("[", "]")][rectangle as usize]);
        match shapes::def(shape_id(e).unwrap_or("")).map(|d| d.glyph) {
            Some(Glyph::Actor) => format!("actor {decl}"),
            _ => decl,
        }
    };
    let members: Vec<&Element> = actors.iter().chain(&cases).copied().collect();
    for (i, system) in systems.iter().enumerate() {
        let id = ids.get(&system.id).map_or("", String::as_str);
        out.push_str(&format!(
            "systemBoundary {}\n",
            declaration(system, id, ("[", "]"))
        ));
        for member in members.iter().filter(|m| system_of(m) == Some(i)) {
            out.push_str(&format!("  {}\n", line(member)));
        }
        out.push_str("end\n");
    }
    for element in diagram.elements.iter() {
        if members.iter().any(|m| m.id == element.id) && system_of(element).is_none() {
            out.push_str(&format!("{}\n", line(element)));
        }
    }
    let mut noted = Vec::new();
    for link in Link::all(diagram) {
        let Some(note) = notes.iter().find(|n| n.id == link.a) else {
            continue;
        };
        let Some(target) = ids.get(&link.element_id) else {
            continue;
        };
        out.push_str(&format!("note for {target} {}\n", mermaid_label(note)));
        noted.push(link.line.id);
    }
    for link in Link::all(diagram) {
        let (Some(from), Some(to)) = (ids.get(&link.a), ids.get(&link.element_id)) else {
            continue;
        };
        if noted.contains(&link.line.id) {
            continue;
        }
        let relation = link.relation(diagram);
        let special = |r: Option<Relation>| {
            matches!(
                r,
                Some(Relation::Include | Relation::Extend | Relation::Generalization)
            )
        };
        let kept = link.line.extra.get(keys::ARROW).filter(|op| {
            let read = Some(relation_of(op));
            read == relation || !special(read) && !special(relation)
        });
        let operator = kept.map_or(plain_operator(relation, link.line), String::as_str);
        let edge = link
            .line
            .extra
            .get(keys::EDGE)
            .map_or(String::new(), |e| format!("{e}@"));
        let text = link.text();
        let line = match (operator.strip_prefix("-- "), text) {
            (Some(close), text) => format!(
                "{from} {edge}-- \"{}\" {close} {to}",
                text.unwrap_or_default()
            ),
            (None, Some(text)) if !operator.starts_with("..>") => {
                let close = ["--", "-->"][operator.ends_with('>') as usize];
                format!("{from} {edge}-- \"{text}\" {close} {to}")
            }
            (None, _) => format!("{from} {edge}{operator} {to}"),
        };
        out.push_str(&line);
        out.push('\n');
    }
    if let Some(statements) = diagram.extra.get(keys::STATEMENTS) {
        out.push_str(statements);
        out.push('\n');
    }
    out
}
