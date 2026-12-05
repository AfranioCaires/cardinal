use std::collections::{HashMap, HashSet};

use cardinal_core::extra::mermaid as keys;
use cardinal_core::uml::{self, Relation};
use cardinal_core::{Color, Diagram, DiagramKind, ElementId, ElementKind, Line, LineEnd, Rect};

/// Left edge of the first lifeline.
const LEFT: f32 = 40.0;
/// Top of the lifelines.
const TOP: f32 = 40.0;
/// Distance between the centers of two lifelines.
const SPACING: f32 = 180.0;
const LIFELINE_W: f32 = 140.0;
/// Height of the first row: below the lifeline heads.
const FIRST_ROW: f32 = 110.0;
/// Rows a message, a note, a fragment header and a fragment end take.
const MESSAGE_ROW: f32 = 40.0;
const SELF_ROW: f32 = 60.0;
const NOTE_H: f32 = 36.0;
const HEADER_ROW: f32 = 30.0;
const END_ROW: f32 = 20.0;
const ACTIVATION_W: f32 = 14.0;
/// Shortest activation bar drawn, for one opened and closed with no message between.
const MIN_ACTIVATION: f32 = 20.0;

/// Fragment keywords and the keyword that divides each into sections.
const FRAGMENTS: &[(&str, Option<&str>)] = &[
    ("loop", None),
    ("alt", Some("else")),
    ("opt", None),
    ("par", Some("and")),
    ("critical", Some("option")),
    ("break", None),
    ("rect", None),
];

/// Message arrows, longest first so `-->>` is not read as `-->`.
const ARROWS: &[&str] = &[
    "<<-->>", "<<->>", "-->>", "->>", "--x", "-x", "--)", "-)", "-->", "->",
];

/// The relation a message arrow stands for: dotted ones are replies, `)` ones asynchronous, the rest calls.
fn relation_of(arrow: &str) -> Relation {
    if arrow.contains(')') {
        Relation::AsyncMessage
    } else if arrow.contains("--") {
        Relation::Reply
    } else {
        Relation::SyncMessage
    }
}

struct Participant {
    id: String,
    label: String,
    actor: bool,
    props: String,
    box_text: Option<String>,
}

struct Message {
    from: String,
    to: String,
    arrow: String,
    text: String,
    y: f32,
}

struct Note {
    placement: String,
    over: Vec<String>,
    text: String,
    y: f32,
}

struct Fragment {
    operator: String,
    guard: String,
    color: String,
    top: f32,
    bottom: f32,
    /// Divider keyword, guard and height.
    sections: Vec<(String, String, f32)>,
    /// Participants the fragment's messages and notes touch.
    touched: HashSet<String>,
}

struct Activation {
    id: String,
    top: f32,
    bottom: f32,
    depth: usize,
}

/// A block `end` closes.
enum Block {
    Box,
    Fragment(usize),
}

#[derive(Default)]
struct Reader {
    participants: Vec<Participant>,
    messages: Vec<Message>,
    notes: Vec<Note>,
    fragments: Vec<Fragment>,
    activations: Vec<Activation>,
    /// Open activations by participant: their tops.
    active: HashMap<String, Vec<f32>>,
    blocks: Vec<Block>,
    box_text: Option<String>,
    autonumber: Option<String>,
    y: f32,
    /// Height of the last message, where `activate` and `deactivate` take effect.
    last_message: Option<f32>,
    skipped: usize,
}

/// Reads the statements of a `sequenceDiagram`, without its header, comments and title, into a diagram named `name`.
///
/// Returns the diagram and how many statements were not understood.
pub(super) fn read(name: &str, body: &[String]) -> (Diagram, usize) {
    let mut reader = Reader {
        y: FIRST_ROW,
        ..Reader::default()
    };
    for line in body {
        reader.statement(line.trim());
    }
    let skipped = reader.skipped;
    (reader.build(name), skipped)
}

impl Reader {
    fn statement(&mut self, line: &str) {
        let word = line.split_whitespace().next().unwrap_or("");
        let rest = line[word.len()..].trim();
        match word {
            "" | "accTitle" | "accTitle:" | "accDescr" | "accDescr:" | "link" | "links"
            | "properties" | "details" | "destroy" => {}
            "participant" | "actor" => self.declare(rest, word == "actor"),
            "create" => self.statement(rest),
            "autonumber" => self.autonumber = Some(line.to_string()),
            "activate" => self.activate(rest),
            "deactivate" => self.deactivate(rest),
            "box" => {
                self.box_text = Some(rest.to_string());
                self.blocks.push(Block::Box);
            }
            "end" => self.end(),
            _ if word.eq_ignore_ascii_case("note") => self.note(rest),
            _ if FRAGMENTS.iter().any(|(k, _)| *k == word) => self.open(word, rest),
            _ if self.divides(word) => self.divide(word, rest),
            _ => self.message(line),
        }
    }

    /// The participant named `id`, declared on first use as Mermaid does.
    fn participant(&mut self, id: &str) -> usize {
        if let Some(i) = self.participants.iter().position(|p| p.id == id) {
            return i;
        }
        self.participants.push(Participant {
            id: id.to_string(),
            label: id.to_string(),
            actor: false,
            props: String::new(),
            box_text: None,
        });
        self.participants.len() - 1
    }

    /// Reads `A`, `A as Alice` or `A@{ "type": "database" }` after `participant` or `actor`.
    fn declare(&mut self, rest: &str, actor: bool) {
        let (head, label) = match rest.split_once(" as ") {
            Some((id, label)) => (id.trim(), Some(label.trim())),
            None => (rest, None),
        };
        let (id, props) = match head.split_once("@{") {
            Some((id, props)) => (id.trim(), format!("@{{{props}")),
            None => (head, String::new()),
        };
        if id.is_empty() {
            self.skipped += 1;
            return;
        }
        let i = self.participant(id);
        let Some(participant) = self.participants.get_mut(i) else {
            return;
        };
        participant.actor = actor;
        participant.props = props;
        participant.box_text = self.box_text.clone();
        if let Some(label) = label {
            participant.label = label.to_string();
        }
    }

    fn touch(&mut self, id: &str) {
        self.participant(id);
        for block in &self.blocks {
            if let Block::Fragment(i) = block {
                if let Some(fragment) = self.fragments.get_mut(*i) {
                    fragment.touched.insert(id.to_string());
                }
            }
        }
    }

    fn activate(&mut self, id: &str) {
        let top = self.last_message.unwrap_or(self.y);
        self.touch(id);
        self.active.entry(id.to_string()).or_default().push(top);
    }

    fn deactivate(&mut self, id: &str) {
        let bottom = self.last_message.unwrap_or(self.y);
        let Some(stack) = self.active.get_mut(id) else {
            self.skipped += 1;
            return;
        };
        let Some(top) = stack.pop() else {
            self.skipped += 1;
            return;
        };
        let depth = stack.len();
        self.activations.push(Activation {
            id: id.to_string(),
            top,
            bottom: bottom.max(top + MIN_ACTIVATION),
            depth,
        });
    }

    fn end(&mut self) {
        match self.blocks.pop() {
            Some(Block::Box) => self.box_text = None,
            Some(Block::Fragment(i)) => {
                if let Some(fragment) = self.fragments.get_mut(i) {
                    fragment.bottom = self.y;
                }
                self.y += END_ROW;
                self.last_message = None;
            }
            None => self.skipped += 1,
        }
    }

    fn open(&mut self, operator: &str, rest: &str) {
        let (guard, color) = match operator {
            "rect" => (String::new(), rest.to_string()),
            _ => (rest.to_string(), String::new()),
        };
        self.fragments.push(Fragment {
            operator: operator.to_string(),
            guard,
            color,
            top: self.y,
            bottom: self.y,
            sections: Vec::new(),
            touched: HashSet::new(),
        });
        self.blocks.push(Block::Fragment(self.fragments.len() - 1));
        self.y += HEADER_ROW;
        self.last_message = None;
    }

    /// Whether `word` divides the innermost open fragment, as `else` divides an `alt`.
    fn divides(&self, word: &str) -> bool {
        let Some(Block::Fragment(i)) = self.blocks.last() else {
            return false;
        };
        let Some(fragment) = self.fragments.get(*i) else {
            return false;
        };
        FRAGMENTS
            .iter()
            .any(|(k, divider)| *k == fragment.operator && *divider == Some(word))
    }

    fn divide(&mut self, word: &str, rest: &str) {
        let Some(Block::Fragment(i)) = self.blocks.last() else {
            return;
        };
        if let Some(fragment) = self.fragments.get_mut(*i) {
            fragment
                .sections
                .push((word.to_string(), rest.to_string(), self.y));
        }
        self.y += HEADER_ROW;
        self.last_message = None;
    }

    /// Reads `right of A: text`, `left of A: text` or `over A,B: text` after `Note`.
    fn note(&mut self, rest: &str) {
        let Some((placement, text)) = rest.split_once(':') else {
            self.skipped += 1;
            return;
        };
        let placement = placement.trim();
        let ids = ["right of", "left of", "over"]
            .iter()
            .find_map(|p| placement.strip_prefix(p))
            .unwrap_or(placement);
        let over: Vec<String> = ids
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if over.is_empty() {
            self.skipped += 1;
            return;
        }
        for id in &over {
            self.touch(id);
        }
        self.notes.push(Note {
            placement: placement.to_string(),
            over,
            text: text.trim().replace("<br/>", "\n").replace("<br>", "\n"),
            y: self.y,
        });
        self.y += NOTE_H + 10.0;
        self.last_message = None;
    }

    /// Reads `A->>+B: text`, with any arrow and the `+` / `-` activation marks.
    fn message(&mut self, line: &str) {
        let found = ARROWS
            .iter()
            .filter_map(|a| line.find(a).map(|i| (i, *a)))
            .min_by_key(|(i, a)| (*i, std::cmp::Reverse(a.len())));
        let Some((at, arrow)) = found else {
            self.skipped += 1;
            return;
        };
        let from = line[..at].trim();
        let after = line[at + arrow.len()..].trim_start();
        let (activates, deactivates, after) = match after.chars().next() {
            Some('+') => (true, false, &after[1..]),
            Some('-') => (false, true, &after[1..]),
            _ => (false, false, after),
        };
        let (to, text) = match after.split_once(':') {
            Some((to, text)) => (to.trim(), text.trim()),
            None => (after.trim(), ""),
        };
        if from.is_empty() || to.is_empty() {
            self.skipped += 1;
            return;
        }
        self.touch(from);
        self.touch(to);
        let y = self.y;
        self.messages.push(Message {
            from: from.to_string(),
            to: to.to_string(),
            arrow: arrow.to_string(),
            text: text.to_string(),
            y,
        });
        self.last_message = Some(y);
        self.y += if from == to { SELF_ROW } else { MESSAGE_ROW };
        if activates {
            self.activate(to);
        }
        if deactivates {
            self.deactivate(from);
        }
    }

    fn build(mut self, name: &str) -> Diagram {
        let open: Vec<(String, f32)> = self
            .active
            .iter()
            .flat_map(|(id, tops)| tops.iter().map(|t| (id.clone(), *t)))
            .collect();
        for (id, top) in open {
            self.activations.push(Activation {
                id,
                top,
                bottom: self.y.max(top + MIN_ACTIVATION),
                depth: 0,
            });
        }
        let mut diagram = Diagram::new(DiagramKind::Sequence, name);
        if let Some(statement) = &self.autonumber {
            diagram
                .extra
                .insert(keys::AUTONUMBER.into(), statement.clone());
        }
        let bottom = self.y + MESSAGE_ROW;
        let center = |i: usize| LEFT + LIFELINE_W / 2.0 + i as f32 * SPACING;
        let index: HashMap<&str, usize> = self
            .participants
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.as_str(), i))
            .collect();
        let x_of = |id: &str| index.get(id).map_or(center(0), |i| center(*i));
        let end = self.y;
        for fragment in self.fragments.iter_mut().filter(|f| f.bottom <= f.top) {
            fragment.bottom = end;
        }
        for fragment in &self.fragments {
            let xs: Vec<f32> = if fragment.touched.is_empty() {
                (0..self.participants.len()).map(center).collect()
            } else {
                fragment.touched.iter().map(|id| x_of(id)).collect()
            };
            let left = xs.iter().copied().fold(f32::INFINITY, f32::min) - LIFELINE_W / 2.0 - 10.0;
            let right =
                xs.iter().copied().fold(f32::NEG_INFINITY, f32::max) + LIFELINE_W / 2.0 + 10.0;
            let (left, right) = if left.is_finite() {
                (left, right)
            } else {
                (LEFT, LEFT + LIFELINE_W)
            };
            let mut text = fragment.operator.clone();
            if !fragment.guard.is_empty() {
                text = format!("{text} {}", fragment.guard);
            }
            for (divider, guard, _) in &fragment.sections {
                text.push('\n');
                text.push_str(divider);
                if !guard.is_empty() {
                    text = format!("{text} {guard}");
                }
            }
            let bounds = Rect::new(
                left,
                fragment.top,
                right - left,
                fragment.bottom - fragment.top,
            );
            let id = shape(&mut diagram, "uml_fragment", bounds, text);
            let Some(element) = diagram.get_mut(id) else {
                continue;
            };
            if !fragment.sections.is_empty() {
                let offsets: Vec<String> = fragment
                    .sections
                    .iter()
                    .map(|(_, _, y)| (y - fragment.top).to_string())
                    .collect();
                element
                    .extra
                    .insert(keys::SECTIONS.into(), offsets.join(","));
            }
            if !fragment.color.is_empty() {
                element.style.fill = css_color(&fragment.color);
                element
                    .extra
                    .insert(keys::COLOR.into(), fragment.color.clone());
            }
        }
        let mut lifelines = HashMap::new();
        for (i, participant) in self.participants.iter().enumerate() {
            let bounds = Rect::new(LEFT + i as f32 * SPACING, TOP, LIFELINE_W, bottom - TOP);
            let id = shape(
                &mut diagram,
                "uml_lifeline",
                bounds,
                participant.label.clone(),
            );
            lifelines.insert(participant.id.clone(), id);
            let Some(element) = diagram.get_mut(id) else {
                continue;
            };
            if participant.label != participant.id {
                element
                    .extra
                    .insert(keys::ID.into(), participant.id.clone());
            }
            if participant.actor {
                element
                    .extra
                    .insert(keys::PARTICIPANT.into(), "actor".into());
            }
            if !participant.props.is_empty() {
                element
                    .extra
                    .insert(keys::TYPE.into(), participant.props.clone());
            }
            if let Some(text) = &participant.box_text {
                element.extra.insert(keys::BOX.into(), text.clone());
            }
        }
        for activation in &self.activations {
            let x = x_of(&activation.id) - ACTIVATION_W / 2.0 + activation.depth as f32 * 5.0;
            let bounds = Rect::new(
                x,
                activation.top,
                ACTIVATION_W,
                activation.bottom - activation.top,
            );
            shape(&mut diagram, "uml_activation", bounds, String::new());
        }
        for note in &self.notes {
            let xs: Vec<f32> = note.over.iter().map(|id| x_of(id)).collect();
            let (low, high) = xs
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), x| {
                    (lo.min(*x), hi.max(*x))
                });
            let (x, w) = if note.placement.starts_with("right of") {
                (low + 20.0, 140.0)
            } else if note.placement.starts_with("left of") {
                (low - 160.0, 140.0)
            } else {
                (low - 60.0, high - low + 120.0)
            };
            let bounds = Rect::new(x, note.y, w, NOTE_H);
            let id = shape(&mut diagram, "uml_sequence_note", bounds, note.text.clone());
            if let Some(element) = diagram.get_mut(id) {
                element
                    .extra
                    .insert(keys::NOTE.into(), note.placement.clone());
            }
        }
        for message in &self.messages {
            let (Some(&from), Some(&to)) =
                (lifelines.get(&message.from), lifelines.get(&message.to))
            else {
                continue;
            };
            let id = line(&mut diagram, from, to, message.text.clone());
            let Some(element) = diagram.get_mut(id) else {
                continue;
            };
            let relation = relation_of(&message.arrow);
            relation.apply(element);
            if message.arrow != canonical(relation) {
                element
                    .extra
                    .insert(keys::ARROW.into(), message.arrow.clone());
            }
            uml::set_message_height(element, message.y);
        }
        diagram
    }
}

/// The arrow the writer gives a message of `relation` when the text named none.
fn canonical(relation: Relation) -> &'static str {
    match relation {
        Relation::AsyncMessage => "-)",
        Relation::Reply => "-->>",
        _ => "->>",
    }
}

fn shape(diagram: &mut Diagram, shape: &str, bounds: Rect, text: String) -> ElementId {
    diagram.add(
        ElementKind::Shape {
            shape: shape.into(),
        },
        bounds,
        text,
    )
}

fn line(diagram: &mut Diagram, from: ElementId, to: ElementId, text: String) -> ElementId {
    let line = Line {
        a: LineEnd {
            element: Some(from),
            ..LineEnd::default()
        },
        line_end: LineEnd {
            element: Some(to),
            ..LineEnd::default()
        },
        ..Line::default()
    };
    diagram.add(ElementKind::Line(line), Rect::default(), text)
}

/// A `rect` color: `rgb(r, g, b)`, `rgba(r, g, b, a)` or hex.
fn css_color(text: &str) -> Option<Color> {
    let text = text.trim();
    if text.starts_with('#') {
        return Color::from_hex(text);
    }
    let inner = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    let channel = |i: usize| parts.get(i)?.parse::<u8>().ok();
    let alpha = match parts.get(3) {
        Some(a) => (a.parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u8,
        None => 255,
    };
    Some(Color(channel(0)?, channel(1)?, channel(2)?, alpha))
}
