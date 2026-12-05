use std::collections::HashMap;

use cardinal_core::extra::{mermaid as keys, set_or_remove};
use cardinal_core::{shapes, Diagram, DiagramKind, Element, ElementId, Rect};
use cardinal_i18n::tr;

use super::{
    add, body, connect, fit, ids, label, lines, members, place, shape_of, shift, straighten,
    unknown, Statement, GAP, INSET,
};
use crate::dsl::ParseError;
use crate::flowchart::{default_shape, form_of, links, node, FORMS};
use crate::util::mermaid_title;

/// The size of one grid cell.
const CELL: (f32, f32) = (120.0, 50.0);
/// The shape of a composite block.
const COMPOSITE: &str = "free_container";
/// How a block arrow is marked in [`keys::SHAPE`], before its directions.
const ARROW: &str = "<[]>";

/// What reading has built so far.
struct Reader {
    diagram: Diagram,
    named: HashMap<String, ElementId>,
    kept: Vec<String>,
    /// The open composite blocks, innermost last, with the line that opened them.
    open: Vec<(ElementId, usize)>,
    /// Empty columns waiting for the next block.
    space: usize,
}

impl Reader {
    fn holder(&self) -> Option<ElementId> {
        self.open.last().map(|(id, _)| *id)
    }

    /// Gives the next block the empty columns before it.
    fn take_space(&mut self, id: ElementId) {
        let space = std::mem::take(&mut self.space);
        if let Some(element) = self.diagram.get_mut(id).filter(|_| space > 0) {
            element.extra.insert(keys::SPACE.into(), space.to_string());
        }
    }

    /// Leaves the empty columns after the last block of `holder` in its extra.
    fn close(&mut self, holder: Option<ElementId>) {
        let space = std::mem::take(&mut self.space);
        let text = if space > 0 {
            space.to_string()
        } else {
            String::new()
        };
        let extra = match holder.and_then(|id| self.diagram.get_mut(id)) {
            Some(element) => &mut element.extra,
            None => &mut self.diagram.extra,
        };
        set_or_remove(extra, keys::SPACE_AFTER, text);
    }

    /// Sets the text, id and shape of the block `id`, named `name` and written with `shape`.
    fn dress(&mut self, id: ElementId, name: &str, shape: Option<(String, usize)>) {
        let (text, form) = shape.unwrap_or_else(|| (name.to_string(), 0));
        let def = default_shape(DiagramKind::Free, form);
        let def = match def.id {
            shapes::IMAGE => shapes::def("free_rectangle").unwrap_or(def),
            _ => def,
        };
        let Some(element) = self.diagram.get_mut(id) else {
            return;
        };
        element.kind = cardinal_core::ElementKind::Shape {
            shape: def.id.to_string(),
        };
        element.text = text;
        let kept_id = if element.text == name {
            String::new()
        } else {
            name.to_string()
        };
        set_or_remove(&mut element.extra, keys::ID, kept_id);
        let drawn = form_of(element);
        let brackets = FORMS
            .get(form)
            .filter(|_| drawn != form)
            .map(|f| format!("{}{}", f.open, f.close))
            .unwrap_or_default();
        set_or_remove(&mut element.extra, keys::SHAPE, brackets);
    }

    /// The block named `name`, added at the current level when the text has not named it yet.
    fn block(&mut self, name: &str) -> ElementId {
        if let Some(id) = self.named.get(name) {
            return *id;
        }
        let holder = self.holder();
        let id = add(&mut self.diagram, "free_rectangle", name, holder);
        self.named.insert(name.to_string(), id);
        id
    }

    /// Reads one block, `space` or block arrow of a line of blocks.
    fn token(&mut self, token: &str) -> Option<()> {
        if let Some(count) = token.strip_prefix("space") {
            let count = match count.strip_prefix(':') {
                Some(n) => n.parse().ok()?,
                None if count.is_empty() => 1,
                None => return None,
            };
            self.space += count;
            return Some(());
        }
        let (name, shape, rest) = node(token);
        if name.is_empty() {
            return None;
        }
        let (arrow, rest) = match rest.strip_prefix("<[") {
            Some(inner) => {
                let (text, after) = inner.split_once("]>")?;
                let (directions, after) = after.strip_prefix('(')?.split_once(')')?;
                (Some((label(text), directions.trim().to_string())), after)
            }
            None => (None, rest),
        };
        let span = match rest.strip_prefix(':') {
            Some(n) => n.parse::<usize>().ok()?,
            None if rest.is_empty() => 1,
            None => return None,
        };
        let holder = self.holder();
        let id = add(&mut self.diagram, "free_rectangle", name, holder);
        self.named.insert(name.to_string(), id);
        self.dress(id, name, shape);
        self.take_space(id);
        let element = self.diagram.get_mut(id)?;
        if let Some((text, directions)) = arrow {
            element.text = text;
            if element.text != name {
                element.extra.insert(keys::ID.into(), name.into());
            }
            element
                .extra
                .insert(keys::SHAPE.into(), format!("{ARROW}({directions})"));
        }
        if span > 1 {
            element.extra.insert(keys::SPAN.into(), span.to_string());
        }
        Some(())
    }

    /// Opens a composite block: `block`, `block:id` or `block:id:span`.
    fn open(&mut self, text: &str, number: usize) -> Option<()> {
        let mut parts = text.split(':');
        parts.next();
        let name = parts.next().map(str::trim).filter(|n| !n.is_empty());
        let span = parts
            .next()
            .map(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(Some(1))?;
        let holder = self.holder();
        let id = add(&mut self.diagram, COMPOSITE, "", holder);
        self.take_space(id);
        let element = self.diagram.get_mut(id)?;
        if let Some(name) = name {
            element.extra.insert(keys::ID.into(), name.into());
            self.named.insert(name.to_string(), id);
        }
        if span > 1 {
            element.extra.insert(keys::SPAN.into(), span.to_string());
        }
        self.open.push((id, number));
        Some(())
    }

    /// Draws the links of a statement in the flowchart link syntax, declaring the blocks it names.
    fn link(&mut self, text: &str) -> Option<()> {
        let (named, found) = links(text)?;
        for (name, shape) in named {
            let id = self.block(&name);
            if shape.is_some() {
                self.dress(id, &name, shape);
            }
        }
        for link in found {
            let (from, to) = (self.block(&link.from), self.block(&link.to));
            let id = connect(&mut self.diagram, from, to, link.tail, link.head);
            let element = self.diagram.get_mut(id)?;
            element.text = link.label;
            if let Some(line) = element.line_mut() {
                line.dashed = link.dashed;
            }
        }
        Some(())
    }

    /// Reads one statement.
    fn statement(&mut self, statement: &Statement) -> Option<()> {
        let text = statement.text;
        let word = text.split_whitespace().next().unwrap_or("");
        match word {
            "columns" => {
                let value = text["columns".len()..].trim().to_string();
                let extra = match self.holder().and_then(|id| self.diagram.get_mut(id)) {
                    Some(element) => &mut element.extra,
                    None => &mut self.diagram.extra,
                };
                extra.insert(keys::COLUMNS.into(), value);
                Some(())
            }
            "end" => {
                let holder = self.holder();
                self.close(holder);
                self.open.pop().map(|_| ())
            }
            "style" | "classDef" | "class" => {
                self.kept.push(text.to_string());
                Some(())
            }
            _ if word == "block" || word.starts_with("block:") => self.open(word, statement.number),
            _ if ["--", "==", "-."].iter().any(|op| text.contains(op)) => self.link(text),
            _ => tokens(text).into_iter().try_for_each(|t| self.token(t)),
        }
    }
}

/// Splits a line of blocks at the spaces outside quotes and brackets.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut from, mut depth, mut quoted) = (0, 0i32, false);
    for (i, character) in text.char_indices() {
        match character {
            '"' => quoted = !quoted,
            '(' | '[' | '{' if !quoted => depth += 1,
            ')' | ']' | '}' if !quoted => depth -= 1,
            c if c.is_whitespace() && !quoted && depth <= 0 => {
                out.push(&text[from..i]);
                from = i + 1;
                depth = 0;
            }
            _ => {}
        }
    }
    out.push(&text[from..]);
    out.into_iter().filter(|t| !t.is_empty()).collect()
}

/// Builds a free diagram from `block` text: blocks become shapes of their bracket form laid out in their columns,
/// composite blocks containers, block arrows rectangles that keep their directions, links lines. Spans, empty columns
/// and the forms the free shapes cannot draw are kept in extra, styles as written.
pub(super) fn read(text: &str) -> Result<Diagram, Vec<ParseError>> {
    let mut reader = Reader {
        diagram: Diagram::new(DiagramKind::Free, ""),
        named: HashMap::new(),
        kept: Vec::new(),
        open: Vec::new(),
        space: 0,
    };
    let mut errors = Vec::new();
    for statement in body(text).1 {
        if reader.statement(&statement).is_none() {
            errors.push(unknown(&statement));
        }
    }
    if let Some((_, number)) = reader.open.last() {
        errors.push(ParseError::new(
            *number,
            1,
            tr!("interop.mermaid.unclosed_block"),
        ));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    reader.close(None);
    let mut diagram = reader.diagram;
    set_or_remove(&mut diagram.extra, keys::STATEMENTS, reader.kept.join("\n"));
    grid(&mut diagram, None);
    for element in members(&diagram, None)
        .iter()
        .map(|e| e.id)
        .collect::<Vec<_>>()
    {
        shift(&mut diagram, element, 40.0, 40.0);
    }
    straighten(&mut diagram);
    Ok(diagram)
}

/// A number kept in an extra, or `default`.
fn count(element: &Element, key: &str, default: usize) -> usize {
    element
        .extra
        .get(key)
        .and_then(|n| n.parse().ok())
        .unwrap_or(default)
}

/// Lays the blocks of `holder` out in its columns from the origin, composite blocks around their own blocks first.
/// Returns the size of the grid.
fn grid(diagram: &mut Diagram, holder: Option<ElementId>) -> (f32, f32) {
    let extra = match holder.and_then(|id| diagram.get(id)) {
        Some(element) => &element.extra,
        None => &diagram.extra,
    };
    let columns = extra
        .get(keys::COLUMNS)
        .and_then(|c| c.parse::<usize>().ok())
        .filter(|c| *c > 0)
        .unwrap_or(usize::MAX);
    let items: Vec<(ElementId, usize, usize, bool)> = members(diagram, holder)
        .iter()
        .map(|e| {
            let span = count(e, keys::SPAN, 1);
            (
                e.id,
                count(e, keys::SPACE, 0),
                span,
                shapes::holds_others(e),
            )
        })
        .collect();
    let (mut column, mut x, mut y, mut row, mut width) = (0usize, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (id, space, span, composite) in items {
        let cells = span.min(columns);
        let wide = cells as f32 * CELL.0 + cells.saturating_sub(1) as f32 * GAP;
        let size = if composite {
            let inner = grid(diagram, Some(id));
            for member in members(diagram, Some(id))
                .iter()
                .map(|e| e.id)
                .collect::<Vec<_>>()
            {
                shift(diagram, member, INSET.0, INSET.1);
            }
            fit(diagram, id, inner);
            let bounds = diagram.get(id).map_or(Rect::default(), |e| e.bounds);
            (bounds.w.max(wide), bounds.h)
        } else {
            (wide, CELL.1)
        };
        if let Some(element) = diagram.get_mut(id) {
            element.bounds.w = size.0;
            element.bounds.h = size.1;
        }
        column += space;
        let wraps = column >= columns || (column > 0 && column + cells > columns);
        if wraps {
            column = if column >= columns {
                column % columns
            } else {
                0
            };
            (x, y, row) = (0.0, y + row + GAP, 0.0);
        }
        let at = x.max(column as f32 * (CELL.0 + GAP));
        place(diagram, id, at, y);
        x = at + size.0 + GAP;
        row = row.max(size.1);
        width = width.max(at + size.0);
        column += cells;
    }
    (width, y + row)
}

/// A label in quotes, with quotes and line breaks written as Mermaid codes.
fn quoted(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('"', "#quot;");
    format!("\"{}\"", text.replace('\n', "<br>"))
}

/// What writing needs to know about the diagram.
struct Writer<'a> {
    diagram: &'a Diagram,
    names: &'a HashMap<ElementId, String>,
}

impl Writer<'_> {
    /// The line of `element` as a block.
    fn block(&self, element: &Element) -> String {
        let name = &self.names[&element.id];
        let span = element
            .extra
            .get(keys::SPAN)
            .map(|s| format!(":{s}"))
            .unwrap_or_default();
        let shape = element.extra.get(keys::SHAPE).map(String::as_str);
        if let Some(directions) = shape.and_then(|s| s.strip_prefix(ARROW)) {
            return format!("{name}<[{}]>{directions}{span}", quoted(&element.text));
        }
        let form = shape
            .and_then(|s| {
                FORMS
                    .iter()
                    .position(|f| format!("{}{}", f.open, f.close) == s)
            })
            .unwrap_or_else(|| form_of(element));
        if form == 0 && *name == element.text {
            return format!("{name}{span}");
        }
        let brackets = &FORMS[form];
        format!(
            "{name}{}{}{}{span}",
            brackets.open,
            quoted(&element.text),
            brackets.close
        )
    }

    /// Writes the blocks of `holder` at `depth`, composite blocks with their own.
    fn level(&self, holder: Option<ElementId>, depth: usize, out: &mut String) {
        let pad = "  ".repeat(depth);
        let extra = match holder.and_then(|id| self.diagram.get(id)) {
            Some(element) => &element.extra,
            None => &self.diagram.extra,
        };
        if let Some(columns) = extra.get(keys::COLUMNS) {
            out.push_str(&format!("{pad}columns {columns}\n"));
        }
        for element in members(self.diagram, holder) {
            if let Some(space) = element.extra.get(keys::SPACE) {
                out.push_str(&format!("{pad}space:{space}\n"));
            }
            if !shapes::holds_others(element) {
                out.push_str(&format!("{pad}{}\n", self.block(element)));
                continue;
            }
            let mut open = String::from("block");
            if let Some(name) = element.extra.get(keys::ID) {
                open.push_str(&format!(":{name}"));
                if let Some(span) = element.extra.get(keys::SPAN) {
                    open.push_str(&format!(":{span}"));
                }
            }
            out.push_str(&format!("{pad}{open}\n"));
            // The depth bound stops an owner cycle in a corrupted file from recursing forever.
            if depth < 64 {
                self.level(Some(element.id), depth + 1, out);
            }
            out.push_str(&format!("{pad}end\n"));
        }
        if let Some(space) = extra.get(keys::SPACE_AFTER) {
            out.push_str(&format!("{pad}space:{space}\n"));
        }
    }
}

/// `diagram` as `block` text: containers as composite blocks, other shapes as blocks of their bracket form, lines
/// between them as links, with the columns, spans and empty columns kept from Mermaid.
pub(super) fn write(diagram: &Diagram, keyword: &str) -> String {
    let names = ids(diagram.elements.iter().filter(|e| shape_of(e).is_some()));
    let mut out = mermaid_title(diagram) + keyword + "\n";
    Writer {
        diagram,
        names: &names,
    }
    .level(None, 1, &mut out);
    for (line, from, to) in lines(diagram) {
        let (Some(source), Some(target), Some(drawn)) =
            (names.get(&from), names.get(&to), line.line())
        else {
            continue;
        };
        let body = if drawn.dashed { "-.-" } else { "--" };
        let tail = if drawn.a.arrow { "<" } else { "" };
        let head = match (drawn.line_end.arrow, drawn.dashed) {
            (true, _) => ">",
            (false, true) => "",
            (false, false) => "-",
        };
        let operator = if line.text.is_empty() {
            format!("{tail}{body}{head}")
        } else {
            let opening = if drawn.dashed { "-." } else { "--" };
            let closing = if drawn.dashed { ".-" } else { "--" };
            format!("{tail}{opening} {} {closing}{head}", quoted(&line.text))
        };
        out.push_str(&format!("  {source} {operator} {target}\n"));
    }
    for statement in diagram
        .extra
        .get(keys::STATEMENTS)
        .into_iter()
        .flat_map(|s| s.lines())
    {
        out.push_str(&format!("  {statement}\n"));
    }
    out
}
