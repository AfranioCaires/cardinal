use cardinal_core::Diagram;

use super::*;

/// How a state machine node is written.
enum Node {
    /// Initial and final pseudo-states, which both read `[*]`.
    Terminal,
    /// A named state or a `<<choice>>` / `<<fork>>` pseudo-state, under its identifier.
    Named(String),
}

/// A state machine in the `stateDiagram-v2` syntax that Mermaid and PlantUML both accept: named states
/// declared with their label, choice and fork pseudo-states with their stereotype, and one
/// `from --> to : text` line per transition, with `[*]` for the initial and final states.
pub(super) fn write(diagram: &Diagram, dialect: Dialect) -> String {
    let named: Vec<&Element> = shapes_drawn(diagram, |g| {
        matches!(g, Glyph::Rounded | Glyph::Diamond | Glyph::Bar)
    })
    .collect();
    let ids = idents(named.iter().copied(), |e| match glyph_in(diagram, e) {
        Some(Glyph::Diamond) => "choice",
        Some(Glyph::Bar) => "fork",
        _ => e.text.trim(),
    });
    let mut out = dialect.header(diagram, "stateDiagram-v2");
    for state in &named {
        let id = &ids[&state.id];
        match glyph_in(diagram, state) {
            Some(Glyph::Diamond) => out.push_str(&format!("    state {id} <<choice>>\n")),
            Some(Glyph::Bar) => out.push_str(&format!("    state {id} <<fork>>\n")),
            _ => out.push_str(&format!(
                "    state \"{}\" as {id}\n",
                safe_line(&state.text)
            )),
        }
    }
    let node = |id: ElementId| -> Option<Node> {
        if let Some(name) = ids.get(&id) {
            return Some(Node::Named(name.clone()));
        }
        diagram
            .get(id)
            .and_then(|e| glyph_in(diagram, e))
            .filter(|g| matches!(g, Glyph::Dot | Glyph::Bullseye))
            .map(|_| Node::Terminal)
    };
    let text = |n: Node| match n {
        Node::Terminal => "[*]".to_string(),
        Node::Named(name) => name,
    };
    for link in Link::all(diagram) {
        let (Some(from), Some(to)) = (node(link.a), node(link.element_id)) else {
            continue;
        };
        let label = link.text().map(|t| format!(" : {t}")).unwrap_or_default();
        out.push_str(&format!("    {} --> {}{label}\n", text(from), text(to)));
    }
    out.push_str(dialect.footer());
    out
}
