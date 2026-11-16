use cardinal_core::uml::Relation;
use cardinal_core::Diagram;

use super::*;

/// Fragment operators both formats know. Any other operator is written as `opt` in Mermaid and `group` in PlantUML.
const OPERATORS: &[&str] = &["alt", "opt", "loop", "par", "break", "critical"];

/// One step of the sequence, ordered by height.
enum Step {
    /// A combined fragment opens: its operator and guard.
    Open(String, String),
    /// A message from one participant to another.
    Message {
        from: String,
        to: String,
        relation: Option<Relation>,
        text: String,
    },
    Close,
}

/// The participants, left to right, and the steps of the diagram, top to bottom.
///
/// A message attached to an activation bar or another shape belongs to the lifeline whose center is nearest
/// horizontally. Messages with a free end are left out. A fragment opens before a message at the same height
/// and closes after it.
fn read(diagram: &Diagram) -> (Vec<(String, String)>, Vec<Step>) {
    let mut lifelines: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Lifeline).collect();
    lifelines.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
    let ids = idents(lifelines.iter().copied(), |e| {
        e.text.trim().trim_start_matches(':')
    });
    let owner = |id: ElementId| -> Option<String> {
        let x = diagram.get(id)?.bounds.center().x;
        lifelines
            .iter()
            .min_by(|a, b| {
                (a.bounds.center().x - x)
                    .abs()
                    .total_cmp(&(b.bounds.center().x - x).abs())
            })
            .map(|l| ids[&l.id].clone())
    };
    let mut steps: Vec<(f32, u8, Step)> = Vec::new();
    for fragment in shapes_drawn(diagram, |g| g == Glyph::Fragment) {
        let first = fragment.text.lines().next().unwrap_or("").trim();
        let (op, guard) = first.split_once(' ').unwrap_or((first, ""));
        steps.push((
            fragment.bounds.y,
            0,
            Step::Open(op.to_lowercase(), safe_line(guard)),
        ));
        steps.push((fragment.bounds.bottom(), 2, Step::Close));
    }
    for link in Link::all(diagram) {
        let (Some(from), Some(to)) = (owner(link.a), owner(link.element_id)) else {
            continue;
        };
        let y = cardinal_core::layout::route(diagram, link.line)
            .first()
            .map_or(0.0, |p| p.y);
        steps.push((
            y,
            1,
            Step::Message {
                from,
                to,
                relation: link.relation(diagram),
                text: link.text().unwrap_or_default(),
            },
        ));
    }
    steps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let participants = lifelines
        .iter()
        .map(|l| (ids[&l.id].clone(), safe_line(&l.text)))
        .collect();
    (participants, steps.into_iter().map(|(_, _, s)| s).collect())
}

/// Mermaid `sequenceDiagram`. Synchronous messages are `->>`, asynchronous ones `-)` and replies `-->>`.
pub(super) fn mermaid(diagram: &Diagram) -> String {
    let (participants, steps) = read(diagram);
    let mut out = Dialect::Mermaid.header(diagram, "sequenceDiagram");
    for (id, label) in participants {
        out.push_str(&format!("    participant {id} as {label}\n"));
    }
    let mut depth = 1;
    for step in steps {
        match step {
            Step::Open(op, guard) => {
                let op = if OPERATORS.contains(&op.as_str()) {
                    op
                } else {
                    "opt".into()
                };
                out.push_str(&format!("{}{op} {guard}\n", "    ".repeat(depth)));
                depth += 1;
            }
            Step::Close => {
                depth = depth.saturating_sub(1).max(1);
                out.push_str(&format!("{}end\n", "    ".repeat(depth)));
            }
            Step::Message {
                from,
                to,
                relation,
                text,
            } => {
                let arrow = match relation {
                    Some(Relation::AsyncMessage) => "-)",
                    Some(Relation::Reply) => "-->>",
                    _ => "->>",
                };
                out.push_str(&format!(
                    "{}{from}{arrow}{to}: {text}\n",
                    "    ".repeat(depth)
                ));
            }
        }
    }
    out
}

/// PlantUML sequence diagram. Synchronous messages are `->`, asynchronous ones `->>` and replies `-->`.
pub(super) fn plantuml(diagram: &Diagram) -> String {
    let (participants, steps) = read(diagram);
    let mut out = Dialect::PlantUml.header(diagram, "");
    for (id, label) in participants {
        out.push_str(&format!("participant \"{label}\" as {id}\n"));
    }
    for step in steps {
        match step {
            Step::Open(op, guard) => {
                let op = if OPERATORS.contains(&op.as_str()) {
                    op
                } else {
                    "group".into()
                };
                out.push_str(&format!("{op} {guard}\n"));
            }
            Step::Close => out.push_str("end\n"),
            Step::Message {
                from,
                to,
                relation,
                text,
            } => {
                let arrow = match relation {
                    Some(Relation::AsyncMessage) => "->>",
                    Some(Relation::Reply) => "-->",
                    _ => "->",
                };
                let label = if text.is_empty() {
                    String::new()
                } else {
                    format!(" : {text}")
                };
                out.push_str(&format!("{from} {arrow} {to}{label}\n"));
            }
        }
    }
    out.push_str(Dialect::PlantUml.footer());
    out
}
