//! Parser for Mermaid `erDiagram` text.
//!
//! Understands the subset that [`crate::mermaid`] writes plus common hand-written forms: quoted
//! names, entity aliases (`id["label"]`), crow's-foot and word cardinalities, and one attribute per line.
//! Messages go through `tr!`, so errors are localized.

use std::collections::HashMap;

use cardinal_i18n::tr;

use super::model::{Attr, Model, Rel};
use crate::dsl::ParseError;
use crate::util::{crow_left, crow_right};
use cardinal_core::Card;

/// The cardinality crow's-foot mark `mark` stands for, read with `marks`: [`crow_left`] or [`crow_right`].
fn crow(marks: fn(Card) -> &'static str, mark: &str) -> Option<&'static str> {
    Card::ALL
        .into_iter()
        .find(|&c| marks(c) == mark)
        .map(Card::label)
}

/// Word spellings of cardinalities from Mermaid's alias syntax (`one or more`, `1+`, ...).
const WORDS: &[(&str, &str)] = &[
    ("zero or one", "(0,1)"),
    ("one or zero", "(0,1)"),
    ("only one", "(1,1)"),
    ("1", "(1,1)"),
    ("zero or more", "(0,n)"),
    ("zero or many", "(0,n)"),
    ("many(0)", "(0,n)"),
    ("0+", "(0,n)"),
    ("one or more", "(1,n)"),
    ("one or many", "(1,n)"),
    ("many(1)", "(1,n)"),
    ("1+", "(1,n)"),
];

/// Finds the cardinality for a mark or word in one of the tables above.
fn lookup(table: &[(&str, &'static str)], text: &str) -> Option<&'static str> {
    table.iter().find(|(m, _)| *m == text).map(|(_, c)| *c)
}

/// Builds a parse error at column 1 of `line` (1-based).
fn err(line: usize, msg: impl Into<String>) -> ParseError {
    ParseError::new(line, 1, msg)
}

/// Reads an entity name from the start of `input`: a quoted string, a bare word, or `id["label"]`.
///
/// Returns `(id, label, rest)`; for the first two forms the id and label are the same.
fn take_name(input: &str) -> Option<(String, String, &str)> {
    let input = input.trim_start();
    if let Some(quoted) = input.strip_prefix('"') {
        let end = quoted.find('"')?;
        let text = quoted[..end].to_string();
        return Some((text.clone(), text, &quoted[end + 1..]));
    }
    let end = input
        .find(|c: char| c.is_whitespace() || c == '{' || c == '[' || c == ':')
        .unwrap_or(input.len());
    if end == 0 {
        return None;
    }
    let id = input[..end].to_string();
    let rest = &input[end..];
    if let Some(text) = rest.strip_prefix("[\"") {
        let close = text.find("\"]")?;
        return Some((id, text[..close].to_string(), &text[close + 2..]));
    }
    Some((id.clone(), id, rest))
}

/// Parses a relationship line, in crow's-foot form (`A ||--o{ B : label`) or word form (`A one to many B`).
///
/// Entity ids are mapped back to labels through `names`. Returns `None` when the line is not a relationship.
fn relation(line: &str, names: &HashMap<String, String>) -> Option<Rel> {
    let (head, label) = match line.split_once(':') {
        Some((head, label)) => (head, label.trim().trim_matches('"').to_string()),
        None => (line, String::new()),
    };
    let (source, _, rest) = take_name(head)?;
    let rest = rest.trim();
    let (marks, target) = rest.rsplit_once(char::is_whitespace)?;
    let marks = marks.trim();
    let text = target.trim_matches('"');
    let (ca, cb) = match marks.find("--").or_else(|| marks.find("..")) {
        Some(i) if marks.len() == i + 4 && i == 2 => (
            crow(crow_left, &marks[..2])?,
            crow(crow_right, &marks[4..])?,
        ),
        _ => {
            let (left, right) = marks
                .split_once(" optionally to ")
                .or_else(|| marks.split_once(" to "))?;
            (lookup(WORDS, left.trim())?, lookup(WORDS, right.trim())?)
        }
    };
    let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_string());
    Some(Rel {
        a: name(&source),
        text: name(text),
        ca,
        cb,
        label,
    })
}

/// Parses one attribute line: `type name [PK|FK|UK, ...] "comment"`. A leading `*` on the name is dropped.
///
/// Returns `None` on an unknown key marker or a missing name.
fn attribute(line: &str) -> Option<Attr> {
    let (body, comment) = match line.find('"') {
        Some(i) => (&line[..i], line[i..].trim().trim_matches('"').to_string()),
        None => (line, String::new()),
    };
    let mut words = body
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty());
    let ty = words.next()?.to_string();
    let name = words.next()?.trim_start_matches('*').to_string();
    let mut attr = Attr {
        ty: restore_type(&ty),
        name,
        pk: false,
        fk: false,
        uk: false,
        comment,
        card: None,
        optional: false,
    };
    for word in words {
        match word.to_ascii_uppercase().as_str() {
            "PK" => attr.pk = true,
            "FK" => attr.fk = true,
            "UK" => attr.uk = true,
            _ => return None,
        }
    }
    restore(&mut attr);
    Some(attr)
}

/// Inverse of `crate::mermaid`: `VARCHAR_80` → `VARCHAR(80)`, and `text` (`texto` before) stands for "no type".
fn restore_type(ty: &str) -> String {
    if matches!(ty, "text" | "texto") {
        return String::new();
    }
    let mut parts = ty.split('_');
    let base = parts.next().unwrap_or("");
    let args: Vec<&str> = parts.collect();
    let numeric = !args.is_empty()
        && args
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if numeric && !base.is_empty() {
        format!("{base}({})", args.join(","))
    } else {
        ty.to_string()
    }
}

/// Inverse of the attribute comment written by `crate::mermaid`.
fn restore(attr: &mut Attr) {
    let comment = std::mem::take(&mut attr.comment);
    let same = |s: &str| crate::mermaid::word(s, "") == attr.name;
    let rest = match comment.split_once(": ") {
        Some((head, rest)) if same(head) => {
            attr.name = head.to_string();
            rest.to_string()
        }
        _ if !comment.is_empty() && same(&comment) => {
            attr.name = comment.clone();
            String::new()
        }
        _ => comment,
    };
    let mut notes = Vec::new();
    for part in rest.split("; ").filter(|s| !s.is_empty()) {
        if matches!(part, "optional" | "opcional") {
            attr.optional = true;
            continue;
        }
        match part
            .strip_prefix("multivalued ")
            .or_else(|| part.strip_prefix("multivalorado "))
        {
            Some(card) if card.starts_with('(') && card.ends_with(')') => {
                attr.card = Some(card.replace(' ', ""))
            }
            _ => notes.push(part),
        }
    }
    attr.comment = notes.join("; ");
}

/// Mermaid diagram types other than `erDiagram` and flowcharts, named in the error instead of being read as ER lines.
const UNSUPPORTED: &[&str] = &[
    "classDiagram",
    "classDiagram-v2",
    "sequenceDiagram",
    "stateDiagram",
    "stateDiagram-v2",
    "gantt",
    "pie",
    "journey",
    "gitGraph",
    "mindmap",
    "timeline",
    "quadrantChart",
    "requirementDiagram",
    "C4Context",
    "C4Container",
    "C4Component",
    "C4Dynamic",
    "C4Deployment",
    "sankey-beta",
    "xychart-beta",
    "block-beta",
    "packet-beta",
    "architecture-beta",
    "kanban",
    "radar-beta",
    "zenuml",
];

/// Parses a whole `erDiagram` document, collecting every error before failing.
///
/// Skips `%%` comments, the title in the YAML front matter and `direction` lines. Fails with a "no entity"
/// error when the document declares nothing.
pub(super) fn read(text: &str) -> Result<Model, Vec<ParseError>> {
    let mut model = Model::default();
    let mut errors = Vec::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut open: Option<String> = None;
    let mut front = false;
    let mut seen_statement = false;
    for (i, raw) in text.lines().enumerate() {
        let line_number = i + 1;
        let line = raw.split("%%").next().unwrap_or("").trim();
        if line == "---" {
            front = !front;
            continue;
        }
        if front {
            if let Some(title) = line.strip_prefix("title:") {
                model.title = title.trim().trim_matches('"').to_string();
            }
            continue;
        }
        if line.is_empty() || line == "erDiagram" || line.starts_with("direction ") {
            continue;
        }
        if !seen_statement {
            seen_statement = true;
            let word = line.split(char::is_whitespace).next().unwrap_or_default();
            if UNSUPPORTED.contains(&word) {
                return Err(vec![err(
                    line_number,
                    tr!("interop.mermaid.unsupported_type", kind = word),
                )]);
            }
        }
        if let Some(owner) = open.clone() {
            if line == "}" {
                open = None;
                continue;
            }
            match attribute(line) {
                Some(attr) => model.attrs.entry(owner).or_default().push(attr),
                None => errors.push(err(
                    line_number,
                    tr!("interop.mermaid.unknown_attribute", line = line),
                )),
            }
            continue;
        }
        let first = line.split(|c: char| c.is_whitespace() || c == ':').next();
        if matches!(
            first,
            Some("style" | "classDef" | "class" | "accTitle" | "accDescr")
        ) {
            continue;
        }
        let Some((id, name, rest)) = take_name(line) else {
            errors.push(err(
                line_number,
                tr!("interop.mermaid.unknown_line", line = line),
            ));
            continue;
        };
        let rest = rest.trim();
        if rest.is_empty() || rest.starts_with('{') {
            names.insert(id, name.clone());
            model.entity(&name);
            match rest.trim_start_matches('{').trim() {
                "" if rest.starts_with('{') => open = Some(name),
                "" | "}" => {}
                _ => errors.push(err(
                    line_number,
                    tr!("interop.mermaid.one_attribute_per_line"),
                )),
            }
            continue;
        }
        match relation(line, &names) {
            Some(rel) => {
                model.entity(&rel.a);
                model.entity(&rel.text);
                model.rels.push(rel);
            }
            None => errors.push(err(
                line_number,
                tr!("interop.mermaid.unknown_relation", line = line),
            )),
        }
    }
    if open.is_some() {
        errors.push(err(
            text.lines().count().max(1),
            tr!("interop.mermaid.unclosed_block"),
        ));
    }
    if model.order.is_empty() && errors.is_empty() {
        errors.push(err(1, tr!("interop.mermaid.no_entity")));
    }
    if errors.is_empty() {
        Ok(model)
    } else {
        Err(errors)
    }
}
