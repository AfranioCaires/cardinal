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
