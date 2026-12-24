//! Eraser's diagram-as-code language (<https://docs.eraser.io/docs/diagram-as-code>), both ways, for its five
//! kinds: cloud architecture diagrams become system designs, flow charts flowcharts, entity relationship diagrams
//! logical models, sequence diagrams UML sequence diagrams and BPMN diagrams BPMN ones.
//!
//! Eraser text names no kind. The writer opens with a `// <diagramType>` comment, which Eraser ignores and the
//! reader takes as the kind; without it the kind is guessed from the statements ([`eraser_kind`]). What the model
//! cannot hold is kept in `cardinal_core::extra::eraser` keys, so a round trip loses nothing.

use std::collections::{HashMap, HashSet};

use cardinal_core::extra::{
    eraser as keys, flow_direction, set_flow_direction, set_or_remove, set_style_preset,
    style_preset, FlowDirection, StylePreset,
};
use cardinal_core::{Color, Diagram, DiagramKind, Element, ElementId, Line};
use cardinal_i18n::tr;

use crate::dsl::ParseError;

/// Pools, lanes and flow objects.
mod bpmn;
/// Entities, their attributes and relationships, through the text DSL.
mod erd;
/// Cloud architecture diagrams and flow charts: nodes, nested groups and connections.
mod graph;
mod lex;
/// Columns, messages, activations and blocks.
mod sequence;
/// Colors and icons.
mod style;

use lex::Node;

/// The five kinds of Eraser diagram-as-code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraserKind {
    CloudArchitecture,
    Flowchart,
    EntityRelationship,
    Sequence,
    Bpmn,
}

impl EraserKind {
    pub const ALL: [EraserKind; 5] = [
        EraserKind::CloudArchitecture,
        EraserKind::Flowchart,
        EraserKind::EntityRelationship,
        EraserKind::Sequence,
        EraserKind::Bpmn,
    ];

    /// The `diagramType` Eraser's API names the kind with, such as `cloud-architecture-diagram`.
    pub fn diagram_type(self) -> &'static str {
        match self {
            EraserKind::CloudArchitecture => "cloud-architecture-diagram",
            EraserKind::Flowchart => "flowchart-diagram",
            EraserKind::EntityRelationship => "entity-relationship-diagram",
            EraserKind::Sequence => "sequence-diagram",
            EraserKind::Bpmn => "bpmn-diagram",
        }
    }

    /// The kind a diagram of `kind` is written as; kinds with no Eraser counterpart are written as flow charts.
    pub fn of(kind: DiagramKind) -> EraserKind {
        match kind {
            DiagramKind::SystemDesign => EraserKind::CloudArchitecture,
            DiagramKind::Logical => EraserKind::EntityRelationship,
            DiagramKind::Sequence => EraserKind::Sequence,
            DiagramKind::Bpmn => EraserKind::Bpmn,
            _ => EraserKind::Flowchart,
        }
    }
}

/// A diagram read from Eraser text, and what was skipped while reading it.
#[derive(Debug)]
pub struct EraserRead {
    pub diagram: Diagram,
    pub warnings: Vec<ParseError>,
}

/// Reads Eraser text as the kind its `// <diagramType>` comment names, or as [`eraser_kind`] guesses.
///
/// # Errors
///
/// Fails only when the text holds no statement; statements that cannot be read are skipped with a warning.
pub fn parse_eraser(text: &str) -> Result<EraserRead, Vec<ParseError>> {
    parse_eraser_as(text, eraser_kind(text))
}

/// Reads Eraser text as a diagram of `kind`.
///
/// # Errors
///
/// Fails only when the text holds no statement.
pub fn parse_eraser_as(text: &str, kind: EraserKind) -> Result<EraserRead, Vec<ParseError>> {
    let mut warnings = Vec::new();
    let nodes = lex::tree(text, &mut warnings);
    if nodes.is_empty() {
        return Err(vec![ParseError::new(1, 1, tr!("interop.eraser.empty"))]);
    }
    let mut context = Context {
        diagram: Diagram::new(DiagramKind::Flowchart, ""),
        kept: Vec::new(),
        warnings,
    };
    match kind {
        EraserKind::CloudArchitecture | EraserKind::Flowchart => {
            graph::read(&mut context, &nodes, kind);
        }
        EraserKind::EntityRelationship => erd::read(&mut context, &nodes),
        EraserKind::Sequence => sequence::read(&mut context, &nodes),
        EraserKind::Bpmn => bpmn::read(&mut context, &nodes),
    }
    Ok(context.finish())
}

/// Reads Eraser text anew and gives the elements that survive the places they had in `existing`, so re-applying the
/// text keeps what the user moved; new elements are laid out below the drawing. Sequence diagrams are laid out by
/// their order alone and are taken as read, as is text of another kind than `existing`.
///
/// # Errors
///
/// Fails only when the text holds no statement.
pub fn apply_eraser(text: &str, existing: &Diagram) -> Result<EraserRead, Vec<ParseError>> {
    let mut read = parse_eraser(text)?;
    if read.diagram.kind == existing.kind && read.diagram.kind != DiagramKind::Sequence {
        crate::carry::keep_positions(&mut read.diagram, existing);
    }
    Ok(read)
}

/// The kind of Eraser text: the one its first line names as `// <diagramType>`, else the one its statements point
/// to. BPMN `type` properties, sequence keywords and blocks, attribute rows and `table.column` relationships give
/// their kinds away; then cloud provider icons make a cloud architecture diagram, flow chart shapes and chains a
/// flow chart, other icons a cloud architecture diagram, and anything else is a flow chart.
pub fn eraser_kind(text: &str) -> EraserKind {
    if let Some(kind) = named_kind(text) {
        return kind;
    }
    let nodes = lex::tree(text, &mut Vec::new());
    let mut clues = Clues::default();
    clues.gather(&nodes, false);
    if clues.bpmn {
        return EraserKind::Bpmn;
    }
    if clues.sequence {
        return EraserKind::Sequence;
    }
    if clues.erd {
        return EraserKind::EntityRelationship;
    }
    if clues.cloud {
        return EraserKind::CloudArchitecture;
    }
    if clues.flowchart || !clues.icons {
        return EraserKind::Flowchart;
    }
    EraserKind::CloudArchitecture
}

/// Whether pasted `text` reads as Eraser: a `// <diagramType>` first line, or a property or statement only Eraser
/// writes, in text that reads without a warning.
pub fn looks_like_eraser(text: &str) -> bool {
    if named_kind(text).is_some() {
        return true;
    }
    let nodes = lex::tree(text, &mut Vec::new());
    let mut clues = Clues::default();
    clues.gather(&nodes, false);
    clues.marked
        && parse_eraser(text)
            .is_ok_and(|read| read.warnings.is_empty() && !read.diagram.elements.is_empty())
}

/// `diagram` as Eraser text of the kind that fits it ([`EraserKind::of`]).
pub fn eraser(diagram: &Diagram) -> String {
    let kind = EraserKind::of(diagram.kind);
    let mut out = preamble(diagram, kind);
    match kind {
        EraserKind::CloudArchitecture | EraserKind::Flowchart => {
            graph::write(diagram, kind, &mut out);
        }
        EraserKind::EntityRelationship => erd::write(diagram, &mut out),
        EraserKind::Sequence => sequence::write(diagram, &mut out),
        EraserKind::Bpmn => bpmn::write(diagram, &mut out),
    }
    if let Some(legend) = diagram.extra.get(keys::LEGEND) {
        out.push_str(legend);
        out.push('\n');
    }
    out
}

/// The kind the first line names as `// <diagramType>`.
fn named_kind(text: &str) -> Option<EraserKind> {
    let first = text
        .trim_start_matches('\u{feff}')
        .lines()
        .find(|l| !l.trim().is_empty())?;
    let name = first.trim().strip_prefix("//")?.trim();
    EraserKind::ALL
        .into_iter()
        .find(|k| k.diagram_type() == name)
}

/// Words that open a statement of their own instead of naming a node, in any kind.
const KEYWORDS: &[&str] = &[
    "title",
    "direction",
    "legend",
    "colormode",
    "stylemode",
    "typeface",
    "textsize",
    "layout",
    "wrap",
    "connectorstyle",
    "notation",
    "order",
    "column",
    "actor",
    "activate",
    "deactivate",
    "else",
    "and",
    "autonumber",
    "loop",
    "alt",
    "opt",
    "par",
    "break",
];

/// Diagram statements kept as written, and the values each takes.
const STYLES: &[(&str, &[&str])] = &[
    ("colormode", &["pastel", "bold", "outline"]),
    ("stylemode", &["shadow", "plain", "watercolor"]),
    ("typeface", &["rough", "clean", "mono"]),
    ("textsize", &["small", "medium", "large"]),
    ("wrap", &["on", "off"]),
    ("connectorstyle", &["elbow", "straight", "arc"]),
    ("layout", &["compact", "sequential"]),
    ("notation", &["chen", "crows-foot"]),
    ("autonumber", &["on", "off", "nested"]),
];

/// Properties only Eraser writes.
const PROPERTIES: &[&str] = &[
    "icon",
    "color",
    "label",
    "shape",
    "type",
    "colormode",
    "stylemode",
    "typeface",
    "textsize",
    "link",
    "wrap",
    "connectorstyle",
];

/// Prefixes of the icons of cloud providers.
const CLOUDS: &[&str] = &["aws-", "gcp-", "azure-", "oci-", "k8s-", "alibaba-"];

/// Data types that tell an attribute row from a node whose name has two words.
const TYPES: &[&str] = &[
    "string",
    "int",
    "integer",
    "bigint",
    "smallint",
    "text",
    "varchar",
    "char",
    "uuid",
    "bool",
    "boolean",
    "date",
    "datetime",
    "timestamp",
    "time",
    "decimal",
    "numeric",
    "float",
    "double",
    "real",
    "json",
    "jsonb",
    "number",
    "serial",
    "blob",
    "binary",
    "enum",
    "money",
];

/// What the statements of some Eraser text point to.
#[derive(Default)]
struct Clues {
    bpmn: bool,
    sequence: bool,
    erd: bool,
    flowchart: bool,
    icons: bool,
    /// Icons of a cloud provider.
    cloud: bool,
    /// Something only Eraser writes.
    marked: bool,
}

impl Clues {
    fn gather(&mut self, nodes: &[Node], in_block: bool) {
        for node in nodes {
            let (word, rest) = lex::keyword(&node.text);
            let word = word.to_ascii_lowercase();
            if let Some(body) = &node.body {
                self.sequence |=
                    ["loop", "alt", "opt", "par", "break", "else", "and"].contains(&word.as_str());
                self.marked |= word == "legend";
                self.props(&node.text);
                self.gather(body, true);
                continue;
            }
            self.sequence |=
                ["activate", "deactivate", "order", "autonumber"].contains(&word.as_str());
            self.erd |= word == "notation";
            self.marked |= STYLES
                .iter()
                .any(|(key, values)| *key == word && values.contains(&rest));
            self.props(&node.text);
            match lex::statement(&node.text) {
                Some(lex::Statement::Connection(connection)) => {
                    self.flowchart |= connection.stops.len() > 2;
                    self.erd |= connection
                        .stops
                        .iter()
                        .flatten()
                        .all(|n| lex::split(&n.raw, '.').len() == 2);
                }
                _ if in_block => self.erd |= is_attribute(&node.text),
                _ => {}
            }
        }
    }

    fn props(&mut self, text: &str) {
        let props = match lex::statement(text) {
            Some(lex::Statement::Names(names)) => names.into_iter().flat_map(|n| n.props).collect(),
            Some(lex::Statement::Connection(c)) => c
                .stops
                .into_iter()
                .flatten()
                .flat_map(|n| n.props)
                .chain(c.props)
                .collect(),
            None => Vec::new(),
        };
        for (key, value) in props {
            let key = key.to_ascii_lowercase();
            self.marked |= PROPERTIES.contains(&key.as_str());
            self.bpmn |=
                key == "type" && ["activity", "event", "gateway"].contains(&value.as_str());
            self.flowchart |= key == "shape";
            self.icons |= key == "icon";
            self.cloud |= key == "icon" && CLOUDS.iter().any(|p| value.starts_with(p));
        }
    }
}

/// Whether a line inside a block reads as an attribute row: a name, then a known data type or a key mark.
fn is_attribute(text: &str) -> bool {
    if lex::bracketed(text).1.is_some() {
        return false;
    }
    let words = lex::words(text);
    let Some(kind) = words.get(1) else {
        return false;
    };
    let base = kind.split('(').next().unwrap_or("").to_ascii_lowercase();
    TYPES.contains(&base.as_str())
        || words
            .iter()
            .skip(1)
            .any(|w| matches!(w.to_ascii_lowercase().as_str(), "pk" | "fk"))
}

/// What reading has built so far, shared by the kinds: the diagram, the statements kept as written and the
/// warnings.
struct Context {
    diagram: Diagram,
    kept: Vec<String>,
    warnings: Vec<ParseError>,
}

impl Context {
    /// Reads `node` when it is a statement every kind shares: `title`, `direction`, the styling statements and
    /// `legend`. Returns whether it was one.
    fn common(&mut self, node: &Node) -> bool {
        let (word, rest) = lex::keyword(&node.text);
        let word = word.to_ascii_lowercase();
        if node.body.is_some() {
            if word != "legend" {
                return false;
            }
            let mut legend = String::new();
            render(node, 0, &mut legend);
            self.diagram
                .extra
                .insert(keys::LEGEND.into(), legend.trim_end().to_string());
            return true;
        }
        if rest.is_empty() {
            return false;
        }
        match word.as_str() {
            "title" => self.diagram.name = lex::unquote(rest),
            "direction" => match FlowDirection::parse(rest) {
                Some(direction) => set_flow_direction(&mut self.diagram.extra, Some(direction)),
                None => self.kept.push(node.text.clone()),
            },
            "colormode" | "stylemode" if self.preset(rest) => {}
            _ if STYLES.iter().any(|(key, _)| *key == word) => {
                self.kept.push(node.text.clone());
            }
            _ => return false,
        }
        true
    }

    /// Draws the diagram in the preset `value` names, unless a `colorMode` or `styleMode` already chose one: Cardinal
    /// draws one preset, so the second statement is kept as written. Returns whether the preset was set.
    fn preset(&mut self, value: &str) -> bool {
        if style_preset(&self.diagram.extra) != StylePreset::Standard {
            return false;
        }
        let value = value.trim().to_ascii_lowercase();
        let Some(preset) = StylePreset::ALL
            .into_iter()
            .find(|p| *p != StylePreset::Standard && p.id() == value)
        else {
            return false;
        };
        set_style_preset(&mut self.diagram.extra, preset);
        true
    }

    /// Warns that `node` was not understood and is skipped.
    fn unknown(&mut self, node: &Node) {
        self.warnings.push(ParseError::new(
            node.number,
            1,
            tr!("interop.eraser.unknown_line", line = node.text),
        ));
    }

    fn finish(mut self) -> EraserRead {
        set_or_remove(
            &mut self.diagram.extra,
            keys::STATEMENTS,
            self.kept.join("\n"),
        );
        EraserRead {
            diagram: self.diagram,
            warnings: self.warnings,
        }
    }
}

/// Writes `node` and its block back as text, indented `depth` levels.
fn render(node: &Node, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    let Some(body) = &node.body else {
        out.push_str(&format!("{pad}{}\n", node.text));
        return;
    };
    out.push_str(&format!("{pad}{} {{\n", node.text));
    for child in body {
        render(child, depth + 1, out);
    }
    out.push_str(&format!("{pad}}}\n"));
}

/// The properties of a node, block or connection, sorted into what the model holds and what it keeps as written.
#[derive(Default)]
struct Look {
    label: Option<String>,
    color: Option<String>,
    icon: Option<String>,
    /// A `link` to a web address; links to other Eraser diagrams or figures stay with the rest.
    link: Option<String>,
    /// A `wrap` of `on` or `off`; other values stay with the rest.
    wrap: Option<bool>,
    shape: Option<String>,
    /// A BPMN flow object's `type`.
    kind: Option<String>,
    rest: Vec<(String, String)>,
}

impl Look {
    fn of(props: &[(String, String)]) -> Look {
        let mut look = Look::default();
        for (key, value) in props {
            let value = value.clone();
            match key.to_ascii_lowercase().as_str() {
                "label" => look.label = Some(value),
                "color" => look.color = Some(value),
                "icon" => look.icon = Some(value),
                "link" if is_web_address(&value) => look.link = Some(value),
                "wrap" if wrap_value(&value).is_some() => look.wrap = wrap_value(&value),
                "shape" => look.shape = Some(value),
                "type" => look.kind = Some(value),
                _ => look.rest.push((key.clone(), value)),
            }
        }
        look
    }

    /// Gives `element` its label, its color and its icon name, and keeps the other properties in its extra, merged
    /// with those it already keeps.
    fn dress(&self, element: &mut Element) {
        if let Some(label) = &self.label {
            element.text = label.clone();
        }
        if let Some(value) = &self.color {
            if let Some(color) = style::color(value) {
                element.style.border = Some(color);
            }
            element.extra.insert(keys::COLOR.into(), value.clone());
        }
        if let Some(icon) = &self.icon {
            element.extra.insert(keys::ICON.into(), icon.clone());
        }
        if let Some(link) = &self.link {
            element.link = link.clone();
        }
        if let Some(wrap) = self.wrap {
            element.style.wrap = (!wrap).then_some(false);
        }
        if self.rest.is_empty() {
            return;
        }
        let mut kept = kept_props(element);
        for (key, value) in &self.rest {
            match kept.iter_mut().find(|(k, _)| k == key) {
                Some(pair) => pair.1 = value.clone(),
                None => kept.push((key.clone(), value.clone())),
            }
        }
        element.extra.insert(keys::PROPS.into(), props_text(&kept));
    }
}

/// The properties `element` keeps as written.
fn kept_props(element: &Element) -> Vec<(String, String)> {
    element
        .extra
        .get(keys::PROPS)
        .map(|p| lex::props(p))
        .unwrap_or_default()
}

/// `pairs` as a property list without its brackets.
fn props_text(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(key, value)| format!("{key}: {}", quote_value(value)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `pairs` as a property list after a space, or nothing when there are none.
fn bracket(pairs: &[(String, String)]) -> String {
    if pairs.is_empty() {
        return String::new();
    }
    format!(" [{}]", props_text(pairs))
}

/// The `color` property of `element` drawn in `color`: the value it was read with while that still names the color,
/// else the color's own name or code.
fn color_of(element: &Element, color: Option<Color>) -> Option<String> {
    let color = color?;
    let written = element
        .extra
        .get(keys::COLOR)
        .filter(|w| style::color(w) == Some(color));
    Some(written.cloned().unwrap_or_else(|| style::color_name(color)))
}

/// The properties `element` is written with: `first` (its label, shape or type...), then its icon and its color
/// drawn as `color`, then those it keeps as written.
fn props_of(
    element: &Element,
    mut first: Vec<(String, String)>,
    color: Option<Color>,
) -> Vec<(String, String)> {
    if let Some(icon) = element.extra.get(keys::ICON) {
        first.push(("icon".into(), icon.clone()));
    }
    if let Some(color) = color_of(element, color) {
        first.push(("color".into(), color));
    }
    let linked = is_web_address(&element.link);
    if linked {
        first.push(("link".into(), element.link.clone()));
    }
    if element.style.wrap == Some(false) {
        first.push(("wrap".into(), "off".into()));
    }
    first.extend(kept_props(element).into_iter().filter(|(key, value)| {
        let stale_link = linked && key.eq_ignore_ascii_case("link");
        let stale_wrap = key.eq_ignore_ascii_case("wrap") && wrap_value(value).is_some();
        !(stale_link || stale_wrap)
    }));
    first
}

/// Whether an Eraser `wrap` value turns wrapping on or off, or `None` when it is neither.
fn wrap_value(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "on" | "true" => Some(true),
        "off" | "false" => Some(false),
        _ => None,
    }
}

/// Whether `text` is a web address, the only kind of Eraser `link` an element's link badge can follow.
fn is_web_address(text: &str) -> bool {
    let text = text.trim().to_ascii_lowercase();
    text.starts_with("https://") || text.starts_with("http://")
}

/// `text` written as a label: line breaks as `\n`, quoted when it holds a character Eraser reserves.
fn quote_value(text: &str) -> String {
    let reserved =
        text.contains([',', ':', ';', '"', '[', ']', '{', '}', '\n']) || text.contains("//");
    let text = text
        .replace('"', "'")
        .replace("\r\n", "\n")
        .replace('\n', "\\n");
    if reserved {
        format!("\"{text}\"")
    } else {
        text
    }
}

/// `name` as written in a statement, quoted when it holds a reserved character or starts with a keyword.
fn quote_name(name: &str) -> String {
    let first = name
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let reserved = name.contains([
        ',', ':', ';', '"', '[', ']', '{', '}', '<', '>', '.', '/', '\n',
    ]) || name.contains("//")
        || name.contains(" - ")
        || name.contains(" -- ")
        || name.starts_with('-')
        || name.ends_with('-')
        || KEYWORDS.contains(&first.as_str());
    if reserved {
        format!("\"{}\"", name.replace('"', "'").replace('\n', "\\n"))
    } else {
        name.to_string()
    }
}

/// The unique name each of `elements` is written with, and the label it needs when its text is not that name: the
/// name kept from Eraser, or the first line of its text.
fn names<'a>(
    elements: impl Iterator<Item = &'a Element>,
) -> HashMap<ElementId, (String, Option<String>)> {
    let elements: Vec<&Element> = elements.collect();
    let base = |e: &Element| {
        let kept = e.extra.get(keys::NAME).cloned();
        let first = e.text.lines().next().unwrap_or("").trim().to_string();
        let name = kept.unwrap_or(first);
        if name.is_empty() {
            "node".to_string()
        } else {
            name
        }
    };
    let mut used: HashSet<String> = HashSet::new();
    let mut out = HashMap::new();
    for element in elements {
        let wanted = base(element);
        let mut name = wanted.clone();
        let mut suffix = 2;
        while used.contains(&name) {
            name = format!("{wanted}_{suffix}");
            suffix += 1;
        }
        used.insert(name.clone());
        let label = (element.text != name).then(|| element.text.clone());
        out.insert(element.id, (name, label));
    }
    out
}

/// Opens the text of a diagram of `kind`: its kind comment, title, direction and the statements kept as written.
fn preamble(diagram: &Diagram, kind: EraserKind) -> String {
    let mut out = format!("// {}\n", kind.diagram_type());
    if !diagram.name.trim().is_empty() {
        out.push_str(&format!("title {}\n", diagram.name.replace('\n', " ")));
    }
    if let Some(direction) = flow_direction(&diagram.extra) {
        out.push_str(&format!("direction {}\n", direction.word()));
    }
    let preset = match style_preset(&diagram.extra) {
        StylePreset::Standard => None,
        p @ (StylePreset::Pastel | StylePreset::Bold | StylePreset::Outline) => {
            Some(("colorMode", p))
        }
        p @ (StylePreset::Shadow | StylePreset::Watercolor) => Some(("styleMode", p)),
    };
    if let Some((word, preset)) = preset {
        out.push_str(&format!("{word} {}\n", preset.id()));
    }
    for statement in diagram
        .extra
        .get(keys::STATEMENTS)
        .into_iter()
        .flat_map(|s| s.lines())
        .filter(|s| preset.is_none_or(|(word, _)| !lex::keyword(s).0.eq_ignore_ascii_case(word)))
    {
        out.push_str(statement);
        out.push('\n');
    }
    out
}

/// What connection `line` is written with after its ends: `: label [props]`, `: [props]` or nothing.
fn after_colon(line: &Element) -> String {
    let props = props_of(line, Vec::new(), line.style.border);
    let label = quote_value(line.text.trim());
    match (label.is_empty(), props.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!(":{}", bracket(&props)),
        (false, _) => format!(": {label}{}", bracket(&props)),
    }
}

/// The arrowheads at the start and the end of a connector, and whether it is dashed.
fn ends(connector: &str) -> (bool, bool, bool) {
    match connector {
        ">" => (false, true, false),
        "<" => (true, false, false),
        "<>" => (true, true, false),
        "--" => (false, false, true),
        "-->" => (false, true, true),
        "<--" => (true, false, true),
        "<-->" => (true, true, true),
        _ => (false, false, false),
    }
}

/// The connector that draws `line`.
fn connector(line: &Line) -> &'static str {
    match (line.a.arrow, line.line_end.arrow, line.dashed) {
        (false, true, false) => ">",
        (true, false, false) => "<",
        (true, true, false) => "<>",
        (false, false, true) => "--",
        (false, true, true) => "-->",
        (true, false, true) => "<--",
        (true, true, true) => "<-->",
        (false, false, false) => "-",
    }
}

/// Gives the line `id` the arrowheads and dashes of `connector`.
fn draw_connector(diagram: &mut Diagram, id: ElementId, connector: &str) {
    let (tail, head, dashed) = ends(connector);
    if let Some(line) = diagram.get_mut(id).and_then(Element::line_mut) {
        line.a.arrow = tail;
        line.line_end.arrow = head;
        line.dashed = dashed;
        line.open_arrow = !(tail || head);
    }
}
