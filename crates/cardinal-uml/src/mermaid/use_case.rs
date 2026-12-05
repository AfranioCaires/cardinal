use std::collections::HashMap;

use cardinal_core::edit::create_shape;
use cardinal_core::extra::mermaid as keys;
use cardinal_core::uml::Relation;
use cardinal_core::{shapes, Diagram, DiagramKind, ElementId, ElementKind, Line, Point, Rect};

/// Left edge of the actor column.
const LEFT: f32 = 40.0;
const TOP: f32 = 40.0;
/// Distance between two rows of actors or use cases.
const ROW: f32 = 110.0;
/// Space between the columns: actors, boundaries, loose use cases, notes.
const COLUMN: f32 = 280.0;
/// Space around the use cases inside a boundary, and under its title.
const INSET: f32 = 30.0;

/// An actor or use case declaration: `ID`, `ID("Label")`, `ID[Label]` or `"Label"`, then `@{ ... }`, `<<...>>` and
/// `:::classes`.
#[derive(Default)]
struct Decl {
    id: String,
    label: Option<String>,
    markdown: bool,
    rectangle: bool,
    meta: String,
    stereotype: String,
    classes: String,
}

/// The text between `open` at the start of `text` and its matching `close`, quotes respected, and what follows.
fn enclosed(text: &str, open: char, close: char) -> Option<(&str, &str)> {
    let rest = text.strip_prefix(open)?;
    let (mut depth, mut quote) = (1usize, false);
    for (i, character) in rest.char_indices() {
        match character {
            '"' => quote = !quote,
            c if c == open && !quote => depth += 1,
            c if c == close && !quote => {
                depth -= 1;
                if depth == 0 {
                    return Some((rest.get(..i)?, rest.get(i + 1..)?));
                }
            }
            _ => {}
        }
    }
    None
}

/// A label without its quotes or the backticks of a Markdown string, and whether it was Markdown.
fn label(raw: &str) -> (String, bool) {
    let raw = raw.trim();
    let quoted = raw
        .strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(raw);
    match quoted.strip_prefix('`').and_then(|r| r.strip_suffix('`')) {
        Some(markdown) => (markdown.to_string(), true),
        None => (quoted.to_string(), false),
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Reads a declaration; `None` when it does not start with an identifier or a quoted label.
fn decl(text: &str) -> Option<Decl> {
    let text = text.trim();
    let mut out = Decl::default();
    let mut rest;
    if text.starts_with('"') {
        let close = text.get(1..)?.find('"')? + 1;
        let (title, markdown) = label(text.get(..=close)?);
        out.id = title
            .chars()
            .map(|c| [c, '_'][!is_word(c) as usize])
            .collect();
        out.label = Some(title);
        out.markdown = markdown;
        rest = text.get(close + 1..)?;
    } else {
        let end = text.find(|c: char| !is_word(c)).unwrap_or(text.len());
        out.id = text.get(..end)?.to_string();
        rest = text.get(end..)?;
        let bracket = [('(', ')'), ('[', ']')]
            .into_iter()
            .find_map(|(open, close)| Some((open, enclosed(rest, open, close)?)));
        if let Some((open, (inner, after))) = bracket {
            let (text, markdown) = label(inner);
            out.label = Some(text);
            out.markdown = markdown;
            out.rectangle = open == '[';
            rest = after;
        }
    }
    if out.id.is_empty() {
        return None;
    }
    rest = rest.trim_start();
    if let Some((meta, after)) = rest.strip_prefix('@').and_then(|r| enclosed(r, '{', '}')) {
        out.meta = meta.trim().to_string();
        rest = after.trim_start();
    }
    if let Some(inner) = rest.strip_prefix("<<") {
        let close = inner.find(">>")?;
        out.stereotype = inner.get(..close)?.trim().to_string();
        rest = inner.get(close + 2..)?.trim_start();
    }
    if let Some(classes) = rest.strip_prefix(":::") {
        out.classes = classes.trim().to_string();
        rest = "";
    }
    rest.trim().is_empty().then_some(out)
}

/// The words of a statement, quoted strings kept whole.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quote) = (None, false);
    for (i, character) in text.char_indices() {
        match character {
            '"' => {
                quote = !quote;
                start.get_or_insert(i);
            }
            c if c.is_whitespace() && !quote => {
                if let Some(from) = start.take() {
                    out.extend(text.get(from..i));
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
    }
    out.extend(start.and_then(|from| text.get(from..)));
    out
}

/// Whether `word` is an association operator: dashes with an optional `<`, `>`, `o`, `x` or `|>` end.
fn is_operator(word: &str) -> bool {
    let body = word
        .strip_prefix(['<', 'o', 'x'])
        .unwrap_or(word)
        .trim_end_matches(['>', 'o', 'x', '|']);
    body.len() >= 2 && body.chars().all(|c| c == '-')
}

/// A relationship: `A --> B`, `A -- "label" --> B`, `A ..> : include B`, `A --|> B`, with an optional `id@` before
/// the operator.
struct Link {
    from: String,
    to: String,
    operator: String,
    edge: String,
    text: String,
}

fn link(statement: &str) -> Option<Link> {
    let words = words(statement);
    let from = words.first()?.to_string();
    let second = words.get(1)?;
    let (edge, operator) = match second.split_once('@') {
        Some((edge, op)) => (edge.to_string(), op.to_string()),
        None => (String::new(), second.to_string()),
    };
    if operator == "..>" {
        let (colon, word, to) = (words.get(2)?, words.get(3)?, words.get(4)?);
        let relation = matches!(*word, "include" | "extend").then_some(*word)?;
        return (*colon == ":" && words.len() == 5).then(|| Link {
            from,
            to: to.to_string(),
            operator: format!("..> : {relation}"),
            edge,
            text: String::new(),
        });
    }
    if !is_operator(&operator) {
        return None;
    }
    if words.len() == 3 {
        return Some(Link {
            from,
            to: words.get(2)?.to_string(),
            operator,
            edge,
            text: String::new(),
        });
    }
    let close = words
        .iter()
        .rposition(|w| is_operator(w))
        .filter(|&i| i > 2)?;
    let middle = words.get(2..close)?.join(" ");
    (operator == "--" && close + 2 == words.len()).then(|| Link {
        from,
        to: words
            .get(close + 1)
            .map_or(String::new(), |w| w.to_string()),
        operator: format!("-- {}", words.get(close).unwrap_or(&"-->")),
        edge,
        text: label(&middle).0,
    })
}

/// The relation an operator draws: include, extend and generalization; an association otherwise.
fn relation_of(operator: &str) -> Relation {
    match operator {
        "..> : include" => Relation::Include,
        "..> : extend" => Relation::Extend,
        "--|>" => Relation::Generalization,
        _ => Relation::Association,
    }
}

/// Which ends of an association an operator draws an arrowhead at: `<--` the source, `-->` the target.
fn heads(operator: &str) -> (bool, bool) {
    let source = operator.starts_with('<');
    (source, !source && operator.ends_with("->"))
}

/// The operator the writer gives a line of `relation` with arrowheads `heads` when nothing was kept from the text.
fn plain_operator(relation: Relation, heads: (bool, bool)) -> &'static str {
    match (relation, heads) {
        (Relation::Include, _) => "..> : include",
        (Relation::Extend, _) => "..> : extend",
        (Relation::Generalization, _) => "--|>",
        (_, (false, true)) => "-->",
        (_, (true, false)) => "<--",
        _ => "--",
    }
}

/// Joins the physical lines of `lines` into statements: a quoted string, an `@{ ... }` block, a JSON object or an
/// `accDescr { ... }` block may run over several lines.
fn statements(lines: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let (mut quote, mut depth) = (false, 0i32);
    for line in lines {
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
        for character in line.chars() {
            match character {
                '"' => quote = !quote,
                '{' if !quote => depth += 1,
                '}' if !quote => depth -= 1,
                _ => {}
            }
        }
        if !quote && depth <= 0 {
            out.push(std::mem::take(&mut current));
            depth = 0;
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

/// Whether a statement is kept as written: styling, accessibility, JSON tables and metadata given apart.
fn kept_as_written(statement: &str) -> bool {
    let first = statement.split_whitespace().next().unwrap_or("");
    let standalone_meta = statement.find("@{").is_some_and(|at| {
        statement
            .get(..at)
            .is_some_and(|id| id.chars().all(is_word))
    });
    matches!(first, "classDef" | "class" | "style" | "json")
        || first.starts_with("accTitle")
        || first.starts_with("accDescr")
        || standalone_meta
}

/// Reads the statements of a `usecase-beta` diagram, after its keyword, into a use case diagram named `name`.
/// Returns the diagram and how many statements could not be read.
pub(super) fn read(name: &str, lines: &[&str]) -> (Diagram, usize) {
    let mut diagram = Diagram::new(DiagramKind::UseCase, name);
    let mut decls: Vec<(Decl, bool, Option<usize>)> = Vec::new();
    let mut boundaries: Vec<Decl> = Vec::new();
    let mut links: Vec<Link> = Vec::new();
    let mut notes: Vec<(String, String, bool)> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    let mut open: Option<usize> = None;
    let mut skipped = 0;
    for statement in statements(lines) {
        let text = statement.trim();
        if text.is_empty() || text.starts_with("%%") {
            continue;
        }
        if let Some(direction) = text.strip_prefix("direction ") {
            diagram
                .extra
                .insert(keys::DIRECTION.into(), direction.trim().into());
            continue;
        }
        if text == "end" {
            open = None;
            continue;
        }
        if kept_as_written(text) {
            kept.push(text.to_string());
            continue;
        }
        if let Some(rest) = text.strip_prefix("systemBoundary ") {
            match decl(rest) {
                Some(boundary) => {
                    boundaries.push(boundary);
                    open = Some(boundaries.len() - 1);
                }
                None => skipped += 1,
            }
            continue;
        }
        if let Some(rest) = text.strip_prefix("note for ") {
            let (target, body) = rest.split_once(' ').unwrap_or((rest, ""));
            let (body, markdown) = label(body);
            notes.push((target.to_string(), body, markdown));
            continue;
        }
        if let Some(found) = link(text) {
            links.push(found);
            continue;
        }
        let (actor, rest) = match text.strip_prefix("actor ") {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        match decl(rest) {
            Some(found) => decls.push((found, actor, open)),
            None => skipped += 1,
        }
    }
    for link in &links {
        for end in [&link.from, &link.to] {
            if !decls.iter().any(|(d, _, _)| d.id == *end) {
                let implicit = Decl {
                    id: end.clone(),
                    ..Decl::default()
                };
                decls.push((implicit, false, None));
            }
        }
    }
    let mut ids: HashMap<String, ElementId> = HashMap::new();
    let mut rows = [0usize; 2];
    let mut boundary_ids = Vec::new();
    let mut boundary_top = TOP;
    for (i, boundary) in boundaries.iter().enumerate() {
        let Some(def) = shapes::def("uml_system") else {
            continue;
        };
        let id = create_shape(&mut diagram, def, Point::new(0.0, 0.0));
        let members: Vec<&Decl> = decls
            .iter()
            .filter(|(_, _, b)| *b == Some(i))
            .map(|(d, _, _)| d)
            .collect();
        let h = INSET * 2.0 + 20.0 + members.len().max(1) as f32 * ROW;
        let frame = Rect::new(LEFT + COLUMN - INSET, boundary_top, 200.0 + INSET * 2.0, h);
        boundary_top += h + INSET;
        if let Some(element) = diagram.get_mut(id) {
            element.bounds = frame;
            element.container = true;
            element.set_text(
                boundary
                    .label
                    .clone()
                    .unwrap_or_else(|| boundary.id.clone()),
            );
            store(&mut element.extra, boundary);
        }
        ids.insert(boundary.id.clone(), id);
        boundary_ids.push((id, frame));
    }
    let mut inside = vec![0usize; boundaries.len()];
    for (found, actor, boundary) in &decls {
        let shape = ["uml_use_case", "uml_actor"][*actor as usize];
        let Some(def) = shapes::def(shape) else {
            continue;
        };
        let center = match boundary.and_then(|b| boundary_ids.get(b).map(|f| (b, f.1))) {
            Some((b, frame)) => {
                let row = inside.get(b).copied().unwrap_or(0);
                if let Some(count) = inside.get_mut(b) {
                    *count += 1;
                }
                Point::new(
                    frame.center().x,
                    frame.y + INSET + 20.0 + (row as f32 + 0.5) * ROW,
                )
            }
            None => {
                let column = !*actor as usize;
                let x = LEFT + def.size.0 / 2.0 + column as f32 * COLUMN * 2.0;
                let y = TOP + (rows[column] as f32 + 0.5) * ROW;
                rows[column] += 1;
                Point::new(x, y)
            }
        };
        let id = create_shape(&mut diagram, def, center);
        if let Some(element) = diagram.get_mut(id) {
            element.set_text(found.label.clone().unwrap_or_else(|| found.id.clone()));
            if found.rectangle {
                element.extra.insert(keys::SHAPE.into(), "[]".into());
            }
            store(&mut element.extra, found);
        }
        ids.insert(found.id.clone(), id);
    }
    let held: Vec<ElementId> = ids.values().copied().collect();
    diagram.adopt(&held);
    for found in &links {
        let (Some(&from), Some(&to)) = (ids.get(&found.from), ids.get(&found.to)) else {
            continue;
        };
        let id = connect(&mut diagram, from, to, &found.text);
        let relation = relation_of(&found.operator);
        if let Some(element) = diagram.get_mut(id) {
            relation.apply(element);
            let mut drawn = (false, false);
            if let Some(line) = element
                .line_mut()
                .filter(|_| relation == Relation::Association)
            {
                drawn = heads(&found.operator);
                (line.a.arrow, line.line_end.arrow) = drawn;
                line.open_arrow = drawn.0 || drawn.1;
            }
            if found.operator != plain_operator(relation, drawn) {
                element
                    .extra
                    .insert(keys::ARROW.into(), found.operator.clone());
            }
            if !found.edge.is_empty() {
                element.extra.insert(keys::EDGE.into(), found.edge.clone());
            }
        }
    }
    let mut note_row = 0.0;
    for (target, body, markdown) in notes {
        let (Some(&to), Some(def)) = (ids.get(&target), shapes::def("uml_use_case_note")) else {
            skipped += 1;
            continue;
        };
        let at = Point::new(
            LEFT + COLUMN * 3.0 + def.size.0 / 2.0,
            TOP + note_row * ROW + 40.0,
        );
        note_row += 1.0;
        let note = create_shape(&mut diagram, def, at);
        if let Some(element) = diagram.get_mut(note) {
            element.set_text(body);
            if markdown {
                element.extra.insert(keys::MARKDOWN.into(), "true".into());
            }
        }
        let line = connect(&mut diagram, note, to, "");
        if let Some(element) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
            element.dashed = true;
        }
    }
    if !kept.is_empty() {
        diagram
            .extra
            .insert(keys::STATEMENTS.into(), kept.join("\n"));
    }
    (diagram, skipped)
}

/// Adds a line from `from` to `to` with `text`, and returns it.
fn connect(diagram: &mut Diagram, from: ElementId, to: ElementId, text: &str) -> ElementId {
    let mut line = Line::default();
    line.a.element = Some(from);
    line.line_end.element = Some(to);
    line.smart = true;
    diagram.add(ElementKind::Line(line), Rect::default(), text.to_string())
}

/// Keeps what a declaration says beyond its label in `extra`.
fn store(extra: &mut std::collections::BTreeMap<String, String>, found: &Decl) {
    let label = found.label.as_deref().unwrap_or(&found.id);
    let pairs = [
        (
            keys::ID,
            if found.id != label {
                found.id.as_str()
            } else {
                ""
            },
        ),
        (keys::TYPE, found.meta.as_str()),
        (keys::STEREOTYPE, found.stereotype.as_str()),
        (keys::CLASS, found.classes.as_str()),
        (keys::MARKDOWN, if found.markdown { "true" } else { "" }),
    ];
    for (key, value) in pairs {
        if !value.is_empty() {
            extra.insert(key.into(), value.into());
        }
    }
}
