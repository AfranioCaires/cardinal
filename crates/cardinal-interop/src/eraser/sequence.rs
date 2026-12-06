use std::collections::{HashMap, HashSet};

use cardinal_core::extra::{eraser as keys, mermaid};
use cardinal_core::uml::{self, Relation};
use cardinal_core::{Diagram, DiagramKind, Element, ElementId, ElementKind, Line, LineEnd, Rect};

use super::lex::{self, Node, Statement};
use super::{
    after_colon, bracket, connector, draw_connector, names, props_of, props_text, quote_name,
    Context, Look,
};
use crate::mermaid_kinds::shape_of;

/// Left edge of the first lifeline.
const LEFT: f32 = 40.0;
/// Top of the lifelines.
const TOP: f32 = 40.0;
/// Distance between the centers of two lifelines.
const SPACING: f32 = 180.0;
const LIFELINE_W: f32 = 140.0;
/// Height of the first row: below the lifeline heads.
const FIRST_ROW: f32 = 110.0;
const MESSAGE_ROW: f32 = 40.0;
const SELF_ROW: f32 = 60.0;
const HEADER_ROW: f32 = 30.0;
const END_ROW: f32 = 20.0;
const ACTIVATION_W: f32 = 14.0;
/// Shortest activation bar drawn, for one opened and closed with no message between.
const MIN_ACTIVATION: f32 = 20.0;

/// Block types, and the keyword of the block that may follow each as another section.
const BLOCKS: &[(&str, Option<&str>)] = &[
    ("loop", None),
    ("alt", Some("else")),
    ("opt", None),
    ("par", Some("and")),
    ("break", None),
];

struct Column {
    name: String,
    props: Vec<(String, String)>,
}

struct Message {
    from: String,
    to: String,
    connector: String,
    text: String,
    props: Vec<(String, String)>,
    y: f32,
}

/// A block and the sections that follow it, such as an `alt` and its `else`.
struct Fragment {
    kind: String,
    props: Vec<(String, String)>,
    top: f32,
    bottom: f32,
    /// Keyword, properties and height of each later section.
    sections: Vec<(String, Vec<(String, String)>, f32)>,
    touched: HashSet<String>,
}

struct Activation {
    name: String,
    top: f32,
    bottom: f32,
    depth: usize,
}

struct Reader<'a> {
    context: &'a mut Context,
    columns: Vec<Column>,
    order: Vec<String>,
    messages: Vec<Message>,
    fragments: Vec<Fragment>,
    activations: Vec<Activation>,
    active: HashMap<String, Vec<f32>>,
    /// Fragments open around the statement being read.
    open: Vec<usize>,
    /// The fragment that closed right before, which an `else` or `and` block continues.
    closed: Option<usize>,
    y: f32,
    last_message: Option<f32>,
}

impl Reader<'_> {
    fn block(&mut self, nodes: &[Node]) {
        for node in nodes {
            let continues = self.closed.take();
            if self.context.common(node) {
                continue;
            }
            let (word, rest) = lex::keyword(&node.text);
            let word = word.to_ascii_lowercase();
            if let Some(body) = &node.body {
                let props = lex::props(lex::bracketed(rest).1.unwrap_or(""));
                self.fragment(node, &word, props, body, continues);
                continue;
            }
            match word.as_str() {
                "activate" if !rest.is_empty() => self.activate(&lex::unquote(rest)),
                "deactivate" if !rest.is_empty() => self.deactivate(node, &lex::unquote(rest)),
                "order" if !rest.is_empty() => {
                    self.order = lex::split(rest, ',')
                        .into_iter()
                        .map(lex::unquote)
                        .collect();
                }
                _ => self.statement(node),
            }
        }
    }

    fn statement(&mut self, node: &Node) {
        match lex::statement(&node.text) {
            Some(Statement::Names(declared)) => {
                for named in declared {
                    self.column(&named.name(), named.props);
                }
            }
            Some(Statement::Connection(connection)) => {
                let stops: Vec<Vec<String>> = connection
                    .stops
                    .into_iter()
                    .map(|stop| {
                        stop.into_iter()
                            .map(|named| {
                                let name = named.name();
                                self.column(&name, named.props);
                                name
                            })
                            .collect()
                    })
                    .collect();
                for (i, operator) in connection.connectors.iter().enumerate() {
                    let (Some(sources), Some(targets)) = (stops.get(i), stops.get(i + 1)) else {
                        continue;
                    };
                    for from in sources {
                        for to in targets {
                            self.message(from, to, operator, &connection.label, &connection.props);
                        }
                    }
                }
            }
            None => self.context.unknown(node),
        }
    }

    /// The column named `name`, made on first use, with `props` merged into its properties.
    fn column(&mut self, name: &str, props: Vec<(String, String)>) {
        for i in &self.open {
            if let Some(fragment) = self.fragments.get_mut(*i) {
                fragment.touched.insert(name.to_string());
            }
        }
        let Some(column) = self.columns.iter_mut().find(|c| c.name == name) else {
            self.columns.push(Column {
                name: name.to_string(),
                props,
            });
            return;
        };
        for (key, value) in props {
            match column.props.iter_mut().find(|(k, _)| *k == key) {
                Some(pair) => pair.1 = value,
                None => column.props.push((key, value)),
            }
        }
    }

    fn message(
        &mut self,
        from: &str,
        to: &str,
        connector: &str,
        text: &str,
        props: &[(String, String)],
    ) {
        let y = self.y;
        self.messages.push(Message {
            from: from.to_string(),
            to: to.to_string(),
            connector: connector.to_string(),
            text: text.to_string(),
            props: props.to_vec(),
            y,
        });
        self.last_message = Some(y);
        self.y += if from == to { SELF_ROW } else { MESSAGE_ROW };
    }

    fn activate(&mut self, name: &str) {
        let top = self.last_message.unwrap_or(self.y);
        self.column(name, Vec::new());
        self.active.entry(name.to_string()).or_default().push(top);
    }

    fn deactivate(&mut self, node: &Node, name: &str) {
        let bottom = self.last_message.unwrap_or(self.y);
        let Some(top) = self.active.get_mut(name).and_then(Vec::pop) else {
            self.context.unknown(node);
            return;
        };
        let depth = self.active.get(name).map_or(0, Vec::len);
        self.activations.push(Activation {
            name: name.to_string(),
            top,
            bottom: bottom.max(top + MIN_ACTIVATION),
            depth,
        });
    }

    /// Reads a block: a new fragment, or another section of the one that just closed when `word` continues it.
    fn fragment(
        &mut self,
        node: &Node,
        word: &str,
        props: Vec<(String, String)>,
        body: &[Node],
        continues: Option<usize>,
    ) {
        let section = continues.filter(|i| {
            self.fragments.get(*i).is_some_and(|f| {
                BLOCKS
                    .iter()
                    .any(|(kind, next)| *kind == f.kind && *next == Some(word))
            })
        });
        let index = match section {
            Some(i) => {
                if let Some(fragment) = self.fragments.get_mut(i) {
                    fragment.sections.push((word.to_string(), props, self.y));
                }
                i
            }
            None if BLOCKS.iter().any(|(kind, _)| *kind == word) => {
                self.fragments.push(Fragment {
                    kind: word.to_string(),
                    props,
                    top: self.y,
                    bottom: self.y,
                    sections: Vec::new(),
                    touched: HashSet::new(),
                });
                self.fragments.len() - 1
            }
            None => {
                self.context.unknown(node);
                return;
            }
        };
        self.y += HEADER_ROW;
        self.last_message = None;
        self.open.push(index);
        self.block(body);
        self.open.pop();
        if let Some(fragment) = self.fragments.get_mut(index) {
            fragment.bottom = self.y;
        }
        self.y += END_ROW;
        self.last_message = None;
        self.closed = Some(index);
    }

    fn build(mut self) {
        let open: Vec<(String, f32)> = self
            .active
            .iter()
            .flat_map(|(name, tops)| tops.iter().map(|t| (name.clone(), *t)))
            .collect();
        for (name, top) in open {
            self.activations.push(Activation {
                name,
                top,
                bottom: self.y.max(top + MIN_ACTIVATION),
                depth: 0,
            });
        }
        let mut columns: Vec<&Column> = Vec::new();
        for name in &self.order {
            if let Some(column) = self.columns.iter().find(|c| c.name == *name) {
                columns.push(column);
            }
        }
        for column in &self.columns {
            if !self.order.contains(&column.name) {
                columns.push(column);
            }
        }
        let index: HashMap<&str, usize> = columns
            .iter()
            .enumerate()
            .map(|(i, c)| (c.name.as_str(), i))
            .collect();
        let center = |i: usize| LEFT + LIFELINE_W / 2.0 + i as f32 * SPACING;
        let x_of = |name: &str| index.get(name).map_or(center(0), |i| center(*i));
        let diagram = &mut self.context.diagram;
        diagram.kind = DiagramKind::Sequence;
        for fragment in &self.fragments {
            let xs: Vec<f32> = if fragment.touched.is_empty() {
                (0..columns.len()).map(center).collect()
            } else {
                fragment.touched.iter().map(|name| x_of(name)).collect()
            };
            let left = xs.iter().copied().fold(f32::INFINITY, f32::min) - LIFELINE_W / 2.0 - 10.0;
            let right =
                xs.iter().copied().fold(f32::NEG_INFINITY, f32::max) + LIFELINE_W / 2.0 + 10.0;
            let (left, right) = if left.is_finite() {
                (left, right)
            } else {
                (LEFT, LEFT + LIFELINE_W)
            };
            let look = Look::of(&fragment.props);
            let mut text = guarded(&fragment.kind, &look);
            let mut extras = Vec::new();
            for (word, props, _) in &fragment.sections {
                let section = Look::of(props);
                text.push('\n');
                text.push_str(&guarded(word, &section));
                let mut kept: Vec<(String, String)> = section.rest.clone();
                if let Some(color) = &section.color {
                    kept.insert(0, ("color".into(), color.clone()));
                }
                if let Some(icon) = &section.icon {
                    kept.insert(0, ("icon".into(), icon.clone()));
                }
                extras.push(props_text(&kept));
            }
            let bounds = Rect::new(
                left,
                fragment.top,
                right - left,
                fragment.bottom - fragment.top,
            );
            let id = shape(diagram, "uml_fragment", bounds, String::new());
            let Some(element) = diagram.get_mut(id) else {
                continue;
            };
            Look {
                label: None,
                ..look
            }
            .dress(element);
            element.text = text;
            if !fragment.sections.is_empty() {
                let offsets: Vec<String> = fragment
                    .sections
                    .iter()
                    .map(|(_, _, y)| (y - fragment.top).to_string())
                    .collect();
                element
                    .extra
                    .insert(mermaid::SECTIONS.into(), offsets.join(","));
            }
            if extras.iter().any(|e| !e.is_empty()) {
                element
                    .extra
                    .insert(keys::SECTION_PROPS.into(), extras.join("\n"));
            }
        }
        let bottom = self.y + MESSAGE_ROW;
        let mut lifelines = HashMap::new();
        for (i, column) in columns.iter().enumerate() {
            let bounds = Rect::new(LEFT + i as f32 * SPACING, TOP, LIFELINE_W, bottom - TOP);
            let id = shape(diagram, "uml_lifeline", bounds, column.name.clone());
            lifelines.insert(column.name.clone(), id);
            let Some(element) = diagram.get_mut(id) else {
                continue;
            };
            Look::of(&column.props).dress(element);
            if element.text != column.name {
                element.extra.insert(keys::NAME.into(), column.name.clone());
            }
        }
        for activation in &self.activations {
            let x = x_of(&activation.name) - ACTIVATION_W / 2.0 + activation.depth as f32 * 5.0;
            let bounds = Rect::new(
                x,
                activation.top,
                ACTIVATION_W,
                activation.bottom - activation.top,
            );
            shape(diagram, "uml_activation", bounds, String::new());
        }
        for message in &self.messages {
            let (Some(&from), Some(&to)) =
                (lifelines.get(&message.from), lifelines.get(&message.to))
            else {
                continue;
            };
            let id = line(diagram, from, to, message.text.clone());
            let relation = match message.connector.as_str() {
                ">" => Some(Relation::SyncMessage),
                "-->" => Some(Relation::Reply),
                _ => None,
            };
            match relation {
                Some(relation) => {
                    if let Some(element) = diagram.get_mut(id) {
                        relation.apply(element);
                    }
                }
                None => draw_connector(diagram, id, &message.connector),
            }
            let Some(element) = diagram.get_mut(id) else {
                continue;
            };
            Look::of(&message.props).dress(element);
            uml::set_message_height(element, message.y);
        }
    }
}

/// A fragment's or section's text: its keyword, then its label.
fn guarded(word: &str, look: &Look) -> String {
    match &look.label {
        Some(label) if !label.is_empty() => format!("{word} {}", label.replace('\n', " ")),
        _ => word.to_string(),
    }
}

/// Builds a sequence diagram from the statements of an Eraser sequence diagram: columns become lifelines, blocks
/// fragments whose `else` and `and` blocks are sections, and messages lines at their heights.
pub(super) fn read(context: &mut Context, nodes: &[Node]) {
    let mut reader = Reader {
        context,
        columns: Vec::new(),
        order: Vec::new(),
        messages: Vec::new(),
        fragments: Vec::new(),
        activations: Vec::new(),
        active: HashMap::new(),
        open: Vec::new(),
        closed: None,
        y: FIRST_ROW,
        last_message: None,
    };
    reader.block(nodes);
    reader.build();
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

/// One step of the sequence, ordered by height.
enum Step {
    /// A block opens: its keyword and properties.
    Open(String, Vec<(String, String)>),
    /// A section of the open block begins, such as `else`.
    Section(String, Vec<(String, String)>),
    Close,
    Message(String),
    Activate(String),
    Deactivate(String),
}

/// The block keyword and properties of one line of a fragment's text, such as `alt if complete`.
fn block_of(text: &str, kept: &str) -> (String, Vec<(String, String)>) {
    let (word, label) = lex::keyword(text);
    let mut props = Vec::new();
    if !label.is_empty() {
        props.push(("label".to_string(), label.to_string()));
    }
    props.extend(lex::props(kept));
    (word.to_ascii_lowercase(), props)
}

/// Writes `diagram` as an Eraser sequence diagram: every lifeline declared in order, then the messages, activations
/// and blocks from top to bottom. A message belongs to the lifeline nearest its end, horizontally.
pub(super) fn write(diagram: &Diagram, out: &mut String) {
    let glyph_of = |e: &Element| shape_of(e).map(str::to_string);
    let mut lifelines: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| glyph_of(e).as_deref() == Some("uml_lifeline"))
        .collect();
    lifelines.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
    let named = names(lifelines.iter().copied());
    let name_of = |id: ElementId| {
        named
            .get(&id)
            .map(|(n, _)| quote_name(n))
            .unwrap_or_default()
    };
    let nearest = |x: f32| {
        lifelines
            .iter()
            .min_by(|a, b| {
                (a.bounds.center().x - x)
                    .abs()
                    .total_cmp(&(b.bounds.center().x - x).abs())
            })
            .map(|l| name_of(l.id))
    };
    let owner = |id: ElementId| nearest(diagram.get(id)?.bounds.center().x);
    for lifeline in &lifelines {
        let mut first = Vec::new();
        if let Some((_, Some(label))) = named.get(&lifeline.id) {
            first.push(("label".to_string(), label.clone()));
        }
        let props = props_of(lifeline, first, lifeline.style.border);
        out.push_str(&format!("{}{}\n", name_of(lifeline.id), bracket(&props)));
    }
    let mut steps: Vec<(f32, u8, Step)> = Vec::new();
    for fragment in diagram
        .elements
        .iter()
        .filter(|e| glyph_of(e).as_deref() == Some("uml_fragment"))
    {
        let mut texts = fragment.text.lines();
        let (kind, mut props) = block_of(texts.next().unwrap_or("opt"), "");
        let kind = if BLOCKS.iter().any(|(k, _)| *k == kind) {
            kind
        } else {
            props.retain(|(key, _)| key != "label");
            props.insert(
                0,
                (
                    "label".into(),
                    fragment.text.lines().next().unwrap_or("").to_string(),
                ),
            );
            "opt".to_string()
        };
        let props = props_of(fragment, props, fragment.style.border);
        steps.push((fragment.bounds.y, 0, Step::Open(kind, props)));
        let offsets: Vec<f32> = fragment
            .extra
            .get(mermaid::SECTIONS)
            .map(|s| s.split(',').filter_map(|o| o.trim().parse().ok()).collect())
            .unwrap_or_default();
        let kept: Vec<&str> = fragment
            .extra
            .get(keys::SECTION_PROPS)
            .map(|s| s.split('\n').collect())
            .unwrap_or_default();
        let sections: Vec<&str> = texts.collect();
        let count = sections.len() as f32 + 1.0;
        for (i, text) in sections.into_iter().enumerate() {
            let (word, props) = block_of(text, kept.get(i).copied().unwrap_or(""));
            let offset = offsets
                .get(i)
                .copied()
                .unwrap_or(fragment.bounds.h * (i as f32 + 1.0) / count);
            steps.push((fragment.bounds.y + offset, 0, Step::Section(word, props)));
        }
        steps.push((fragment.bounds.bottom(), 3, Step::Close));
    }
    for bar in diagram
        .elements
        .iter()
        .filter(|e| glyph_of(e).as_deref() == Some("uml_activation"))
    {
        let Some(name) = owner(bar.id) else {
            continue;
        };
        steps.push((bar.bounds.y, 2, Step::Activate(name.clone())));
        steps.push((bar.bounds.bottom(), 2, Step::Deactivate(name)));
    }
    for element in &diagram.elements {
        let Some(drawn) = element.line() else {
            continue;
        };
        let (Some(from), Some(to)) = (drawn.a.element, drawn.line_end.element) else {
            continue;
        };
        let (Some(source), Some(target)) = (owner(from), owner(to)) else {
            continue;
        };
        let y = cardinal_core::layout::route(diagram, element)
            .first()
            .map_or(0.0, |p| p.y);
        let message = format!(
            "{source} {} {target}{}",
            connector(drawn),
            after_colon(element)
        );
        steps.push((y, 1, Step::Message(message)));
    }
    steps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut depth = 0;
    for (_, _, step) in steps {
        let pad = "  ".repeat(depth);
        let outer = "  ".repeat(depth.saturating_sub(1));
        match step {
            Step::Open(kind, props) => {
                out.push_str(&format!("{pad}{kind}{} {{\n", bracket(&props)));
                depth += 1;
            }
            Step::Section(word, props) => {
                out.push_str(&format!("{outer}}}\n{outer}{word}{} {{\n", bracket(&props)));
            }
            Step::Close => {
                out.push_str(&format!("{outer}}}\n"));
                depth = depth.saturating_sub(1);
            }
            Step::Message(text) => out.push_str(&format!("{pad}{text}\n")),
            Step::Activate(name) => out.push_str(&format!("{pad}activate {name}\n")),
            Step::Deactivate(name) => out.push_str(&format!("{pad}deactivate {name}\n")),
        }
    }
}
