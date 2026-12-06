use std::collections::{HashMap, HashSet};

use cardinal_core::extra::{mermaid as keys, set_or_remove, FlowDirection};
use cardinal_core::uml::{class_size, compartments, is_stereotype};
use cardinal_core::{Diagram, DiagramKind, Element, ElementId, Point};
use cardinal_i18n::tr;

use super::{add, body, connect, is_word, lines, shape_of, unknown, Statement};
use crate::dsl::ParseError;
use crate::flowchart::place;
use crate::util::mermaid_title;

/// The keywords that open a requirement or an element block.
const KINDS: &[&str] = &[
    "requirement",
    "functionalRequirement",
    "interfaceRequirement",
    "performanceRequirement",
    "physicalRequirement",
    "designConstraint",
    "element",
];

const BOX: &str = "uml_class";

/// A block being read: its classifier, the line that opened it and its property lines.
struct Open {
    id: ElementId,
    number: usize,
    props: Vec<String>,
}

/// What reading has built so far.
struct Reader {
    diagram: Diagram,
    named: HashMap<String, ElementId>,
    kept: Vec<String>,
    open: Option<Open>,
}

/// A name without its quotes, and whether it had them.
fn unquote(name: &str) -> (&str, bool) {
    let name = name.trim();
    match name.strip_prefix('"').and_then(|n| n.strip_suffix('"')) {
        Some(inner) => (inner, true),
        None => (name, false),
    }
}

impl Reader {
    /// Opens the block `head {`: `requirement name:::classes`.
    fn open(&mut self, head: &str, number: usize) -> Option<()> {
        let (kind, rest) = head.split_once(char::is_whitespace)?;
        if !KINDS.contains(&kind) {
            return None;
        }
        let (name, classes) = rest.split_once(":::").unwrap_or((rest, ""));
        let (name, quoted) = unquote(name);
        let id = add(&mut self.diagram, BOX, &format!("<<{kind}>>\n{name}"), None);
        let element = self.diagram.get_mut(id)?;
        set_or_remove(&mut element.extra, keys::CLASS, classes.trim().to_string());
        if quoted {
            element.extra.insert(keys::MARKDOWN.into(), "true".into());
        }
        self.named.insert(name.to_string(), id);
        self.open = Some(Open {
            id,
            number,
            props: Vec::new(),
        });
        Some(())
    }

    /// Closes the open block, writing its properties below its name.
    fn close(&mut self) -> Option<()> {
        let open = self.open.take()?;
        let element = self.diagram.get_mut(open.id)?;
        if !open.props.is_empty() {
            element.text = format!("{}\n--\n{}", element.text, open.props.join("\n"));
        }
        let (w, h) = class_size(&element.text);
        element.bounds.w = w.max(element.bounds.w);
        element.bounds.h = h;
        Some(())
    }

    /// Draws `a - type -> b` or `b <- type - a`.
    fn relate(&mut self, text: &str) -> Option<()> {
        let (from, kind, to, reversed) = if let Some((to, rest)) = text.split_once("<-") {
            let (kind, from) = rest.split_once('-')?;
            (from, kind, to, true)
        } else {
            let (rest, to) = text.split_once("->")?;
            let (from, kind) = rest.split_once('-')?;
            (from, kind, to, false)
        };
        let from = *self.named.get(unquote(from).0)?;
        let to = *self.named.get(unquote(to).0)?;
        let id = connect(&mut self.diagram, from, to, false, true);
        let element = self.diagram.get_mut(id)?;
        element.text = kind.trim().to_string();
        if let Some(line) = element.line_mut() {
            line.dashed = true;
        }
        if reversed {
            element.extra.insert(keys::ARROW.into(), "<-".into());
        }
        Some(())
    }

    /// Reads one statement.
    fn statement(&mut self, statement: &Statement) -> Option<()> {
        let text = statement.text;
        if let Some(open) = self.open.as_mut() {
            if text == "}" {
                return self.close();
            }
            open.props.push(text.to_string());
            return Some(());
        }
        let word = text.split_whitespace().next().unwrap_or("");
        match word {
            "direction" => {
                let direction = text["direction".len()..].trim().to_string();
                self.diagram.extra.insert(keys::DIRECTION.into(), direction);
                Some(())
            }
            "style" | "classDef" | "class" | "accTitle:" | "accDescr:" => {
                self.kept.push(text.to_string());
                Some(())
            }
            _ => match text.strip_suffix('{') {
                Some(head) => self.open(head.trim(), statement.number),
                None => self.relate(text),
            },
        }
    }
}

/// Builds a UML class diagram from `requirementDiagram` text: each requirement or element becomes a classifier whose
/// stereotype is its keyword and whose compartment holds its properties as written; relationships become dashed
/// arrows labelled with their type.
pub(super) fn read(text: &str) -> Result<Diagram, Vec<ParseError>> {
    let mut reader = Reader {
        diagram: Diagram::new(DiagramKind::Class, ""),
        named: HashMap::new(),
        kept: Vec::new(),
        open: None,
    };
    let mut errors = Vec::new();
    for statement in body(text).1 {
        if reader.statement(&statement).is_none() {
            errors.push(unknown(&statement));
        }
    }
    if let Some(open) = &reader.open {
        errors.push(ParseError::new(
            open.number,
            1,
            tr!("interop.mermaid.unclosed_block"),
        ));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut diagram = reader.diagram;
    set_or_remove(&mut diagram.extra, keys::STATEMENTS, reader.kept.join("\n"));
    let fresh: HashSet<ElementId> = diagram.elements.iter().map(|e| e.id).collect();
    let pairs: Vec<(ElementId, ElementId)> = lines(&diagram)
        .into_iter()
        .map(|(_, from, to)| (from, to))
        .collect();
    let direction = diagram
        .extra
        .get(keys::DIRECTION)
        .and_then(|word| place::mermaid_direction(word))
        .unwrap_or(FlowDirection::Down);
    place::arrange(
        &mut diagram,
        &fresh,
        &pairs,
        direction,
        Point::new(40.0, 40.0),
    );
    Ok(diagram)
}

/// The keyword, name and property lines of a classifier.
fn parts(element: &Element) -> (String, String, Vec<&str>) {
    let blocks = compartments(&element.text);
    let head = blocks.first().cloned().unwrap_or_default();
    let kind = head
        .iter()
        .find(|l| is_stereotype(l))
        .map(|s| {
            s.trim()
                .trim_start_matches("<<")
                .trim_end_matches(">>")
                .trim_start_matches('«')
                .trim_end_matches('»')
                .to_string()
        })
        .filter(|k| KINDS.contains(&k.as_str()))
        .unwrap_or_else(|| KINDS[0].to_string());
    let name = head
        .iter()
        .filter(|l| !is_stereotype(l))
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" ");
    let props = blocks
        .into_iter()
        .skip(1)
        .flatten()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    (kind, name, props)
}

/// `diagram` as `requirementDiagram` text: every shape a requirement or element block, the lines between them
/// relationships named by their label.
pub(super) fn write(diagram: &Diagram, keyword: &str) -> String {
    let mut out = mermaid_title(diagram) + keyword + "\n";
    if let Some(direction) = diagram.extra.get(keys::DIRECTION) {
        out.push_str(&format!("    direction {direction}\n"));
    }
    let mut names: HashMap<ElementId, String> = HashMap::new();
    for element in diagram.elements.iter().filter(|e| shape_of(e).is_some()) {
        let (kind, name, props) = parts(element);
        let markdown = element.extra.contains_key(keys::MARKDOWN);
        let name = if markdown || !is_word(&name) {
            format!("\"{}\"", name.replace('"', "'"))
        } else {
            name
        };
        let classes = element
            .extra
            .get(keys::CLASS)
            .map(|c| format!(":::{c}"))
            .unwrap_or_default();
        out.push_str(&format!("    {kind} {name}{classes} {{\n"));
        for prop in props {
            out.push_str(&format!("        {prop}\n"));
        }
        out.push_str("    }\n");
        names.insert(element.id, name);
    }
    for (line, from, to) in lines(diagram) {
        let (Some(source), Some(target)) = (names.get(&from), names.get(&to)) else {
            continue;
        };
        let kind = match line.text.trim() {
            "" => "traces",
            kind => kind,
        };
        let relation = match line.extra.get(keys::ARROW).map(String::as_str) {
            Some("<-") => format!("{target} <- {kind} - {source}"),
            _ => format!("{source} - {kind} -> {target}"),
        };
        out.push_str(&format!("    {relation}\n"));
    }
    for statement in diagram
        .extra
        .get(keys::STATEMENTS)
        .into_iter()
        .flat_map(|s| s.lines())
    {
        out.push_str(&format!("    {statement}\n"));
    }
    out
}
