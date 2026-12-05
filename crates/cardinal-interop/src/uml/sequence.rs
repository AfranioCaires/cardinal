use std::collections::{HashMap, HashSet};

use cardinal_core::extra::mermaid as keys;
use cardinal_core::uml::Relation;
use cardinal_core::Diagram;

use super::*;

/// Fragment operators both formats know. Any other operator is written as `opt` in Mermaid and `group` in PlantUML.
const OPERATORS: &[&str] = &["alt", "opt", "loop", "par", "break", "critical", "rect"];

/// Keywords that divide a fragment into sections: `else` in `alt`, `and` in `par`, `option` in `critical`.
const DIVIDERS: &[&str] = &["else", "and", "option"];

/// One participant, left to right.
struct Participant {
    id: String,
    label: String,
    actor: bool,
    /// `@{ ... }` properties kept from Mermaid.
    props: String,
    /// The text after `box` of the Mermaid box holding it.
    box_text: Option<String>,
}

/// One step of the sequence, ordered by height.
enum Step {
    /// A combined fragment opens: its operator, guard and, for `rect`, its color.
    Open(String, String, String),
    /// A divider inside a fragment, such as `else`, and its guard.
    Section(String, String),
    /// A message from one participant to another, with the Mermaid arrow kept from the text.
    Message {
        from: String,
        to: String,
        relation: Option<Relation>,
        arrow: Option<String>,
        text: String,
    },
    /// A note: where it sits (`right of A`, `over A,B`) and its text.
    Note(String, String),
    Activate(String),
    Deactivate(String),
    Close,
}

/// The relation a Mermaid message arrow stands for: dotted ones are replies, `)` ones asynchronous, the rest calls.
fn relation_of(arrow: &str) -> Relation {
    if arrow.contains(')') {
        Relation::AsyncMessage
    } else if arrow.contains("--") {
        Relation::Reply
    } else {
        Relation::SyncMessage
    }
}

/// Identifiers for the lifelines: the Mermaid id kept in each when it is unique, else one derived from the label.
fn lifeline_ids(lifelines: &[&Element]) -> HashMap<ElementId, String> {
    let derived = idents(lifelines.iter().copied(), |e| {
        e.text.trim().trim_start_matches(':')
    });
    let kept = |e: &Element| {
        e.extra
            .get(keys::ID)
            .filter(|id| !id.is_empty() && !id.contains(char::is_whitespace))
            .cloned()
    };
    let mut count: HashMap<String, usize> = HashMap::new();
    for id in lifelines.iter().filter_map(|e| kept(e)) {
        *count.entry(id).or_default() += 1;
    }
    let mut used: HashSet<String> = HashSet::new();
    let mut ids = HashMap::new();
    for element in lifelines {
        let id = kept(element).filter(|id| count.get(id) == Some(&1));
        if let Some(id) = id {
            used.insert(id.clone());
            ids.insert(element.id, id);
        }
    }
    for element in lifelines {
        if ids.contains_key(&element.id) {
            continue;
        }
        let base = derived.get(&element.id).cloned().unwrap_or_default();
        let mut id = base.clone();
        let mut n = 2;
        while used.contains(&id) {
            id = format!("{base}_{n}");
            n += 1;
        }
        used.insert(id.clone());
        ids.insert(element.id, id);
    }
    ids
}

/// The participants, left to right, and the steps of the diagram, top to bottom.
///
/// A message, note or activation bar belongs to the lifeline whose center is nearest horizontally. Messages with
/// a free end are left out. At one height, a fragment opens before a message, activations change after it and
/// a fragment closes last.
fn read(diagram: &Diagram) -> (Vec<Participant>, Vec<Step>) {
    let mut lifelines: Vec<&Element> = shapes_drawn(diagram, |g| g == Glyph::Lifeline).collect();
    lifelines.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
    let ids = lifeline_ids(&lifelines);
    let nearest = |x: f32| -> Option<String> {
        lifelines
            .iter()
            .min_by(|a, b| {
                (a.bounds.center().x - x)
                    .abs()
                    .total_cmp(&(b.bounds.center().x - x).abs())
            })
            .and_then(|l| ids.get(&l.id).cloned())
    };
    let owner = |id: ElementId| -> Option<String> { nearest(diagram.get(id)?.bounds.center().x) };
    let mut steps: Vec<(f32, u8, Step)> = Vec::new();
    for fragment in shapes_drawn(diagram, |g| g == Glyph::Fragment) {
        let mut lines = fragment.text.lines();
        let first = lines.next().unwrap_or("").trim();
        let (op, guard) = first.split_once(' ').unwrap_or((first, ""));
        let op = op.to_lowercase();
        let color = fragment.extra.get(keys::COLOR).cloned().unwrap_or_else(|| {
            fragment
                .style
                .fill
                .map(|c| format!("rgb({}, {}, {})", c.0, c.1, c.2))
                .unwrap_or_default()
        });
        let top = fragment.bounds.y;
        steps.push((top, 0, Step::Open(op, safe_line(guard), color)));
        let sections: Vec<(String, String)> = lines
            .map(str::trim)
            .filter_map(|line| {
                let (word, guard) = line.split_once(' ').unwrap_or((line, ""));
                DIVIDERS
                    .contains(&word)
                    .then(|| (word.to_string(), safe_line(guard)))
            })
            .collect();
        let offsets: Vec<f32> = fragment
            .extra
            .get(keys::SECTIONS)
            .map(|s| s.split(',').filter_map(|o| o.trim().parse().ok()).collect())
            .unwrap_or_default();
        let count = sections.len() as f32 + 1.0;
        for (i, (word, guard)) in sections.into_iter().enumerate() {
            let offset = offsets
                .get(i)
                .copied()
                .unwrap_or(fragment.bounds.h * (i as f32 + 1.0) / count);
            steps.push((top + offset, 0, Step::Section(word, guard)));
        }
        steps.push((fragment.bounds.bottom(), 3, Step::Close));
    }
    for note in shapes_drawn(diagram, |g| g == Glyph::Note) {
        let placement = note
            .extra
            .get(keys::NOTE)
            .cloned()
            .or_else(|| nearest(note.bounds.center().x).map(|id| format!("over {id}")));
        let Some(placement) = placement else {
            continue;
        };
        let text = plain_quote(&note.text.trim().replace('\n', "<br/>"));
        steps.push((note.bounds.y, 1, Step::Note(placement, text)));
    }
    let bars = diagram
        .elements
        .iter()
        .filter(|e| shape_id(e) == Some("uml_activation") && glyph_in(diagram, e).is_some());
    for bar in bars {
        let Some(id) = owner(bar.id) else {
            continue;
        };
        steps.push((bar.bounds.y, 2, Step::Activate(id.clone())));
        steps.push((bar.bounds.bottom(), 2, Step::Deactivate(id)));
    }
    for link in Link::all(diagram) {
        let (Some(from), Some(to)) = (owner(link.a), owner(link.element_id)) else {
            continue;
        };
        let y = cardinal_core::layout::route(diagram, link.line)
            .first()
            .map_or(0.0, |p| p.y);
        let relation = link.relation(diagram);
        let arrow = link
            .line
            .extra
            .get(keys::ARROW)
            .filter(|a| relation == Some(relation_of(a)))
            .cloned();
        steps.push((
            y,
            1,
            Step::Message {
                from,
                to,
                relation,
                arrow,
                text: link.text().unwrap_or_default(),
            },
        ));
    }
    steps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let participants = lifelines
        .iter()
        .map(|l| Participant {
            id: ids.get(&l.id).cloned().unwrap_or_default(),
            label: safe_line(&l.text),
            actor: l.extra.get(keys::PARTICIPANT).is_some_and(|p| p == "actor"),
            props: l.extra.get(keys::TYPE).cloned().unwrap_or_default(),
            box_text: l.extra.get(keys::BOX).cloned(),
        })
        .collect();
    (participants, steps.into_iter().map(|(_, _, s)| s).collect())
}

/// Mermaid `sequenceDiagram`. Synchronous messages are `->>`, asynchronous ones `-)` and replies `-->>`, unless the
/// message keeps the arrow it was read with.
pub(super) fn mermaid(diagram: &Diagram) -> String {
    let (participants, steps) = read(diagram);
    let mut out = Dialect::Mermaid.header(diagram, "sequenceDiagram");
    if let Some(statement) = diagram.extra.get(keys::AUTONUMBER) {
        out.push_str(&format!("    {statement}\n"));
    }
    let mut open_box: Option<&str> = None;
    for participant in &participants {
        let wanted = participant.box_text.as_deref();
        if open_box.is_some() && open_box != wanted {
            out.push_str("    end\n");
            open_box = None;
        }
        if let Some(text) = wanted.filter(|_| open_box.is_none()) {
            out.push_str(&format!("    box {text}\n"));
            open_box = Some(text);
        }
        let keyword = if participant.actor {
            "actor"
        } else {
            "participant"
        };
        let id = &participant.id;
        let declaration = if !participant.props.is_empty() {
            format!("{keyword} {id}{}", participant.props)
        } else if participant.label == *id {
            format!("{keyword} {id}")
        } else {
            format!("{keyword} {id} as {}", participant.label)
        };
        out.push_str(&format!("    {declaration}\n"));
    }
    if open_box.is_some() {
        out.push_str("    end\n");
    }
    let mut depth = 1;
    for step in steps {
        let pad = "    ".repeat(depth);
        match step {
            Step::Open(op, guard, color) => {
                let line = match op.as_str() {
                    "rect" => format!("rect {color}"),
                    known if OPERATORS.contains(&known) => format!("{op} {guard}"),
                    _ => format!("opt {guard}"),
                };
                out.push_str(&format!("{pad}{}\n", line.trim_end()));
                depth += 1;
            }
            Step::Section(word, guard) => {
                let pad = "    ".repeat(depth.saturating_sub(1).max(1));
                out.push_str(&format!("{pad}{}\n", format!("{word} {guard}").trim_end()));
            }
            Step::Close => {
                depth = depth.saturating_sub(1).max(1);
                out.push_str(&format!("{}end\n", "    ".repeat(depth)));
            }
            Step::Note(placement, text) => {
                out.push_str(&format!("{pad}Note {placement}: {text}\n"))
            }
            Step::Activate(id) => out.push_str(&format!("{pad}activate {id}\n")),
            Step::Deactivate(id) => out.push_str(&format!("{pad}deactivate {id}\n")),
            Step::Message {
                from,
                to,
                relation,
                arrow,
                text,
            } => {
                let arrow = arrow.unwrap_or_else(|| {
                    match relation {
                        Some(Relation::AsyncMessage) => "-)",
                        Some(Relation::Reply) => "-->>",
                        _ => "->>",
                    }
                    .to_string()
                });
                out.push_str(&format!("{pad}{from}{arrow}{to}: {text}\n"));
            }
        }
    }
    out
}

/// PlantUML sequence diagram. Synchronous messages are `->`, asynchronous ones `->>` and replies `-->`.
pub(super) fn plantuml(diagram: &Diagram) -> String {
    let (participants, steps) = read(diagram);
    let mut out = Dialect::PlantUml.header(diagram, "");
    if diagram.extra.contains_key(keys::AUTONUMBER) {
        out.push_str("autonumber\n");
    }
    for participant in participants {
        let keyword = if participant.actor {
            "actor"
        } else {
            "participant"
        };
        out.push_str(&format!(
            "{keyword} \"{}\" as {}\n",
            participant.label, participant.id
        ));
    }
    for step in steps {
        match step {
            Step::Open(op, guard, _) => {
                let op = if OPERATORS.contains(&op.as_str()) && op != "rect" {
                    op
                } else {
                    "group".into()
                };
                out.push_str(&format!("{}\n", format!("{op} {guard}").trim_end()));
            }
            Step::Section(_, guard) => {
                out.push_str(&format!("{}\n", format!("else {guard}").trim_end()))
            }
            Step::Close => out.push_str("end\n"),
            Step::Note(placement, text) => {
                out.push_str(&format!(
                    "note {} : {}\n",
                    placement.replace(',', ", "),
                    text.replace("<br/>", "\\n")
                ));
            }
            Step::Activate(id) => out.push_str(&format!("activate {id}\n")),
            Step::Deactivate(id) => out.push_str(&format!("deactivate {id}\n")),
            Step::Message {
                from,
                to,
                relation,
                text,
                ..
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
