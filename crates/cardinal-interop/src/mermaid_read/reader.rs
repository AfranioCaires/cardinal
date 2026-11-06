//! Parser for Mermaid `erDiagram` text.
//!
//! Understands the subset that [`crate::mermaid`] writes plus common hand-written forms: quoted
//! names, entity aliases (`id["label"]`), crow's-foot and word cardinalities, and one attribute per line.
//! Messages go through `tr!`, so errors are localized.

use std::collections::HashMap;

use cardinal_i18n::tr;

use super::model::{Attr, Model, Rel};
use crate::dsl::ParseError;

/// Crow's-foot marks valid on the left of a relationship line, with their cardinality.
const LEFT: &[(&str, &str)] = &[
    ("|o", "(0,1)"),
    ("||", "(1,1)"),
    ("}o", "(0,n)"),
    ("}|", "(1,n)"),
];
/// Crow's-foot marks valid on the right of a relationship line, with their cardinality.
const RIGHT: &[(&str, &str)] = &[
    ("o|", "(0,1)"),
    ("||", "(1,1)"),
    ("o{", "(0,n)"),
    ("|{", "(1,n)"),
];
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
fn lookup(table: &[(&str, &'static str)], k: &str) -> Option<&'static str> {
    table.iter().find(|(m, _)| *m == k).map(|(_, c)| *c)
}

/// Builds a parse error at column 1 of `line` (1-based).
fn err(line: usize, msg: impl Into<String>) -> ParseError {
    ParseError::new(line, 1, msg)
}

/// Reads an entity name from the start of `s`: a quoted string, a bare word, or `id["label"]`.
///
/// Returns `(id, label, rest)`; for the first two forms the id and label are the same.
fn take_name(s: &str) -> Option<(String, String, &str)> {
    let s = s.trim_start();
    if let Some(r) = s.strip_prefix('"') {
        let end = r.find('"')?;
        let n = r[..end].to_string();
        return Some((n.clone(), n, &r[end + 1..]));
    }
    let end = s
        .find(|c: char| c.is_whitespace() || c == '{' || c == '[' || c == ':')
        .unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    let id = s[..end].to_string();
    let rest = &s[end..];
    if let Some(r) = rest.strip_prefix("[\"") {
        let close = r.find("\"]")?;
        return Some((id, r[..close].to_string(), &r[close + 2..]));
    }
    Some((id.clone(), id, rest))
}

/// Parses a relationship line, in crow's-foot form (`A ||--o{ B : label`) or word form (`A one to many B`).
///
/// Entity ids are mapped back to labels through `names`. Returns `None` when the line is not a relationship.
fn relation(line: &str, names: &HashMap<String, String>) -> Option<Rel> {
    let (head, label) = match line.split_once(':') {
        Some((h, l)) => (h, l.trim().trim_matches('"').to_string()),
        None => (line, String::new()),
    };
    let (a, _, rest) = take_name(head)?;
    let rest = rest.trim();
    let (marks, b) = rest.rsplit_once(char::is_whitespace)?;
    let marks = marks.trim();
    let b = b.trim_matches('"');
    let (ca, cb) = match marks.find("--").or_else(|| marks.find("..")) {
        Some(i) if marks.len() == i + 4 && i == 2 => {
            (lookup(LEFT, &marks[..2])?, lookup(RIGHT, &marks[4..])?)
        }
        _ => {
            let (l, r) = marks
                .split_once(" optionally to ")
                .or_else(|| marks.split_once(" to "))?;
            (lookup(WORDS, l.trim())?, lookup(WORDS, r.trim())?)
        }
    };
    let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_string());
    Some(Rel {
        a: name(&a),
        b: name(b),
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
    let mut a = Attr {
        ty: restore_type(&ty),
        name,
        pk: false,
        fk: false,
        uk: false,
        comment,
        card: None,
        optional: false,
    };
    for k in words {
        match k.to_ascii_uppercase().as_str() {
            "PK" => a.pk = true,
            "FK" => a.fk = true,
            "UK" => a.uk = true,
            _ => return None,
        }
    }
    restore(&mut a);
    Some(a)
}

/// Inverse of `crate::mermaid`: `VARCHAR_80` → `VARCHAR(80)`, and `text` (`texto` before) stands for "no type".
// Inverse of `crate::mermaid`: `VARCHAR_80` → `VARCHAR(80)`, and `text` (`texto` before) stands for "no type".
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
// Inverse of the attribute comment written by `crate::mermaid`.
fn restore(a: &mut Attr) {
    let comment = std::mem::take(&mut a.comment);
    let same = |s: &str| crate::mermaid::word(s, "") == a.name;
    let rest = match comment.split_once(": ") {
        Some((head, rest)) if same(head) => {
            a.name = head.to_string();
            rest.to_string()
        }
        _ if !comment.is_empty() && same(&comment) => {
            a.name = comment.clone();
            String::new()
        }
        _ => comment,
    };
    let mut notes = Vec::new();
    for part in rest.split("; ").filter(|s| !s.is_empty()) {
        if matches!(part, "optional" | "opcional") {
            a.optional = true;
            continue;
        }
        match part
            .strip_prefix("multivalued ")
            .or_else(|| part.strip_prefix("multivalorado "))
        {
            Some(c) if c.starts_with('(') && c.ends_with(')') => a.card = Some(c.replace(' ', "")),
            _ => notes.push(part),
        }
    }
    a.comment = notes.join("; ");
}

/// Parses a whole `erDiagram` document, collecting every error before failing.
///
/// Skips `%%` comments, the title in the YAML front matter and `direction` lines. Fails with a "no entity"
/// error when the document declares nothing.
pub(super) fn read(text: &str) -> Result<Model, Vec<ParseError>> {
    let mut m = Model::default();
    let mut errors = Vec::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut open: Option<String> = None;
    let mut front = false;
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.split("%%").next().unwrap_or("").trim();
        if line == "---" {
            front = !front;
            continue;
        }
        if front {
            if let Some(t) = line.strip_prefix("title:") {
                m.title = t.trim().trim_matches('"').to_string();
            }
            continue;
        }
        if line.is_empty() || line == "erDiagram" || line.starts_with("direction ") {
            continue;
        }
        if let Some(owner) = open.clone() {
            if line == "}" {
                open = None;
                continue;
            }
            match attribute(line) {
                Some(a) => m.attrs.get_mut(&owner).expect("opened").push(a),
                None => errors.push(err(
                    n,
                    tr!("interop.mermaid.unknown_attribute", line = line),
                )),
            }
            continue;
        }
        let Some((id, name, rest)) = take_name(line) else {
            errors.push(err(n, tr!("interop.mermaid.unknown_line", line = line)));
            continue;
        };
        let rest = rest.trim();
        if rest.is_empty() || rest.starts_with('{') {
            names.insert(id, name.clone());
            m.entity(&name);
            match rest.trim_start_matches('{').trim() {
                "" if rest.starts_with('{') => open = Some(name),
                "" | "}" => {}
                _ => errors.push(err(n, tr!("interop.mermaid.one_attribute_per_line"))),
            }
            continue;
        }
        match relation(line, &names) {
            Some(r) => {
                m.entity(&r.a);
                m.entity(&r.b);
                m.rels.push(r);
            }
            None => errors.push(err(n, tr!("interop.mermaid.unknown_relation", line = line))),
        }
    }
    if open.is_some() {
        errors.push(err(
            text.lines().count().max(1),
            tr!("interop.mermaid.unclosed_block"),
        ));
    }
    if m.order.is_empty() && errors.is_empty() {
        errors.push(err(1, tr!("interop.mermaid.no_entity")));
    }
    if errors.is_empty() {
        Ok(m)
    } else {
        Err(errors)
    }
}
