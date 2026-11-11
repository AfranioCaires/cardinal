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
pub(super) fn write(d: &Diagram, dialect: Dialect) -> String {
    let named: Vec<&Element> = shapes(d, &["uml_state", "uml_choice", "uml_fork_join"]).collect();
    let ids = idents(named.iter().copied(), |e| match shape_id(e) {
        Some("uml_choice") => "choice",
        Some("uml_fork_join") => "fork",
        _ => e.text.trim(),
    });
    let mut out = dialect.header(d, "stateDiagram-v2");
    for e in &named {
        let id = &ids[&e.id];
        match shape_id(e) {
            Some("uml_choice") => out.push_str(&format!("    state {id} <<choice>>\n")),
            Some("uml_fork_join") => out.push_str(&format!("    state {id} <<fork>>\n")),
            _ => out.push_str(&format!("    state \"{}\" as {id}\n", one_line(&e.text))),
        }
    }
    let node = |id: ElementId| -> Option<Node> {
        if let Some(name) = ids.get(&id) {
            return Some(Node::Named(name.clone()));
        }
        d.get(id)
            .and_then(shape_id)
            .filter(|s| matches!(*s, "uml_initial_state" | "uml_final_state"))
            .map(|_| Node::Terminal)
    };
    let text = |n: Node| match n {
        Node::Terminal => "[*]".to_string(),
        Node::Named(s) => s,
    };
    for link in Link::all(d) {
        let (Some(a), Some(b)) = (node(link.a), node(link.b)) else {
            continue;
        };
        let label = link.text().map(|t| format!(" : {t}")).unwrap_or_default();
        out.push_str(&format!("    {} --> {}{label}\n", text(a), text(b)));
    }
    out.push_str(dialect.footer());
    out
}
