//! Mermaid `classDiagram`, `sequenceDiagram`, `stateDiagram`, `usecase-beta` and C4 text.
//!
//! Class and state diagrams are close to their PlantUML counterparts, so each line is rewritten in PlantUML form
//! and read by [`crate::plantuml`]: Mermaid's type-first members (`+String name`, `+area() double`), `~T~`
//! generics and `class A["Label"]` differ; relations and state syntax are the same. C4 diagrams use the
//! C4-PlantUML macros and are read by the same reader. Sequence and use case diagrams are read by their own
//! modules. The front matter configuration and `%%{init}%%` directives of every kind go to the diagram's extra.

use cardinal_core::extra::mermaid as keys;
use cardinal_i18n::tr;

use crate::plantuml::{self, Kind};
use crate::{plantuml_c4, Error, Import, Page};

/// `sequenceDiagram` statements read straight into a diagram, with fragments, notes, boxes and activations.
mod sequence;
/// `usecase-beta` statements: actors, use cases, system boundaries, notes and their relationships.
mod use_case;

/// The diagram keywords this module reads, as the start of the first statement.
const KINDS: &[&str] = &[
    "classDiagram",
    "sequenceDiagram",
    "stateDiagram",
    "usecase-beta",
    "C4Context",
    "C4Container",
    "C4Component",
    "C4Dynamic",
    "C4Deployment",
];

/// The Mermaid diagram type of `text`, when it is one this module reads.
pub fn kind(text: &str) -> Option<&'static str> {
    let mut front = false;
    let text = keys::without_directives(text);
    let first = text
        .lines()
        .map(str::trim)
        .enumerate()
        .find(|(i, l)| {
            if *l == "---" && (*i == 0 || front) {
                front = !front;
                return false;
            }
            !front && !l.is_empty() && !l.starts_with("%%")
        })?
        .1;
    KINDS.iter().find(|k| first.starts_with(**k)).copied()
}

/// Reads a Mermaid class, sequence, state, use case or C4 diagram into one page.
pub fn read(text: &str) -> Result<Import, Error> {
    let mut import = read_body(text)?;
    for page in &mut import.pages {
        keys::read_preamble(text, &mut page.diagram.extra);
    }
    Ok(import)
}

fn read_body(source: &str) -> Result<Import, Error> {
    let kind = kind(source).ok_or(Error::Empty)?;
    let text = keys::without_directives(source);
    let c4 = kind.starts_with("C4");
    // A front matter block (`---\ntitle: X\n---`) gives the title.
    let mut title = None;
    let mut body = Vec::new();
    let mut raw_body = Vec::new();
    let mut front = false;
    let mut started = false;
    for raw in text.lines() {
        let line = raw.trim();
        if !started && line == "---" {
            front = !front;
            continue;
        }
        if front {
            if let Some(value) = line.strip_prefix("title:") {
                title = Some(value.trim().trim_matches('"').to_string());
            }
            continue;
        }
        if !started {
            if line.starts_with(kind) {
                started = true;
            }
            continue;
        }
        raw_body.push(raw);
        let text = match line.find("%%") {
            Some(position) => line[..position].trim(),
            None => line,
        };
        if text.is_empty() || (kind != "sequenceDiagram" && !c4 && is_style(text)) {
            continue;
        }
        if let Some(value) = text.strip_prefix("title ") {
            title = Some(value.trim().to_string());
            continue;
        }
        body.push(text.to_string());
    }
    let name = title.unwrap_or_default();
    let warn = |skipped: usize| -> Vec<String> {
        (skipped > 0)
            .then(|| tr!("uml.warn.unparsed_definitions", count = skipped))
            .into_iter()
            .collect()
    };
    if kind == "sequenceDiagram" {
        let (diagram, skipped) = sequence::read(&name, &body);
        let page = Page { name, diagram };
        return Import::of(vec![page], warn(skipped));
    }
    if kind == "usecase-beta" {
        let (diagram, skipped) = use_case::read(&name, &raw_body);
        let page = Page { name, diagram };
        return Import::of(vec![page], warn(skipped));
    }
    if c4 {
        let mut diagram = plantuml_c4::read(&body, &name).ok_or(Error::Empty)?;
        diagram.extra.insert(keys::HEADER.into(), kind.into());
        let page = Page { name, diagram };
        return Import::of(vec![page], Vec::new());
    }
    let lines: Vec<String> = match kind {
        "classDiagram" => class_lines(&body),
        _ => body.iter().map(|l| state_line(l)).collect(),
    };
    let plantuml_kind = match kind {
        "classDiagram" => Kind::Class,
        _ => Kind::State,
    };
    let mut pages = Vec::new();
    let mut warnings = Vec::new();
    plantuml::read_lines(plantuml_kind, &name, &lines, &mut pages, &mut warnings);
    Import::of(pages, warnings)
}

fn is_style(line: &str) -> bool {
    let text = line.split_whitespace().next().unwrap_or("");
    matches!(
        text,
        "classDef"
            | "class:"
            | "style"
            | "cssClass"
            | "click"
            | "link"
            | "callback"
            | "direction"
            | "accTitle"
            | "accDescr"
            | "linkStyle"
    ) || line.starts_with("accTitle")
        || line.starts_with("accDescr")
}

/// `~T~` generics in PlantUML's angle brackets.
fn generics(text: &str) -> String {
    let mut out = String::new();
    let mut open = false;
    for character in text.chars() {
        if character == '~' {
            out.push(if open { '>' } else { '<' });
            open = !open;
        } else {
            out.push(character);
        }
    }
    out
}

/// A Mermaid member (`+String name`, `+area()$ double`, `-List~int~ items`) in PlantUML form.
fn member(raw: &str) -> String {
    let text = generics(raw.trim());
    let (vis, rest) = match text.chars().next() {
        Some(sign @ ('+' | '-' | '#' | '~')) => (sign.to_string(), text[1..].trim().to_string()),
        _ => (String::new(), text.clone()),
    };
    let mut tags = String::new();
    let mut rest = rest;
    // `$` marks static and `*` abstract, after the name or the parameter list.
    for (mark, tag) in [('$', "{static} "), ('*', "{abstract} ")] {
        if let Some(position) = rest.find(&format!("){mark}")) {
            rest.remove(position + 1);
            tags += tag;
        } else if rest.ends_with(mark) {
            rest.pop();
            tags += tag;
        }
    }
    if let (Some(open), Some(close)) = (rest.find('('), rest.rfind(')')) {
        let name = rest[..open].trim();
        let params: Vec<String> = rest[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| match p.rsplit_once(' ') {
                Some((param_type, param_name)) if !p.contains(':') => {
                    format!("{param_name}: {param_type}")
                }
                _ => p.to_string(),
            })
            .collect();
        let ret = rest[close + 1..].trim().trim_start_matches(':').trim();
        let ret = if ret.is_empty() {
            String::new()
        } else {
            format!(" : {ret}")
        };
        return format!("{tags}{vis}{name}({}){ret}", params.join(", "));
    }
    match rest.trim().rsplit_once(' ') {
        Some((type_name, name)) if !rest.contains(':') => {
            format!("{tags}{vis}{name} : {type_name}")
        }
        _ => format!("{tags}{vis}{rest}"),
    }
}

fn class_lines(body: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_class: Option<String> = None;
    for line in body {
        let line = line.as_str();
        if let Some(class) = &in_class {
            if line.starts_with('}') {
                in_class = None;
                out.push("}".into());
            } else if let Some(st) = line.strip_prefix("<<") {
                out.push(format!("class {class} <<{}", st));
            } else {
                out.push(member(line));
            }
            continue;
        }
        if line.starts_with("namespace ") || line == "}" {
            continue;
        }
        // `<<interface>> Animal`
        if let Some(rest) = line.strip_prefix("<<") {
            if let Some((st, name)) = rest.split_once(">>") {
                out.push(format!("class {} <<{st}>>", generics(name.trim())));
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let rest = generics(rest.trim());
            let opens = rest.ends_with('{');
            let rest = rest.trim_end_matches('{').trim();
            // `class A["Label"]`
            let (decl, key) = match rest.find("[\"") {
                Some(i) => {
                    let id = rest[..i].trim();
                    let label = rest[i + 2..].trim_end_matches(']').trim_end_matches('"');
                    (format!("class \"{label}\" as {id}"), id.to_string())
                }
                None => (
                    format!("class {rest}"),
                    rest.split_whitespace().next().unwrap_or("").to_string(),
                ),
            };
            // `class Shape:::css` styling.
            let decl = decl.split(":::").next().unwrap_or(&decl).to_string();
            if opens {
                out.push(format!("{decl} {{"));
                in_class = Some(key);
            } else {
                out.push(decl);
            }
            continue;
        }
        // `Animal : +int age`, but not a relation's label.
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '~')
            {
                let text = value.trim();
                if let Some(st) = text.strip_prefix("<<") {
                    out.push(format!("class {} <<{st}", generics(name)));
                } else {
                    out.push(format!("{} : {}", generics(name), member(text)));
                }
                continue;
            }
        }
        out.push(generics(line));
    }
    // Stereotypes declared on their own line inside a body were written as separate declarations; PlantUML
    // reads a body only after an opening declaration, so move them after the body.
    let mut fixed = Vec::new();
    let mut later = Vec::new();
    let mut depth = 0;
    for line in out {
        if line.ends_with('{') {
            depth += 1;
        }
        if depth > 0 && line.starts_with("class ") && !line.ends_with('{') {
            later.push(line);
            continue;
        }
        if line == "}" && depth > 0 {
            depth -= 1;
            fixed.push(line);
            if depth == 0 {
                fixed.append(&mut later);
            }
            continue;
        }
        fixed.push(line);
    }
    fixed
}

fn state_line(text: &str) -> String {
    text.split(":::").next().unwrap_or(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{DiagramKind, ElementKind};

    fn page(src: &str) -> cardinal_core::Diagram {
        read(src).expect("reads").pages.remove(0).diagram
    }

    fn lines(diagram: &cardinal_core::Diagram) -> usize {
        diagram
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Line(_)))
            .count()
    }

    #[test]
    fn class_diagrams() {
        let diagram = page(
            "---\ntitle: Animals\n---\nclassDiagram\n  class Animal {\n    <<abstract>>\n    +String name\n    +move(int distance)$ bool\n  }\n\
             Animal <|-- Duck\n  Duck : +swim()\n  class Pond~T~\n  Duck \"1\" --> \"*\" Pond~T~ : lives in\n",
        );
        assert_eq!(diagram.kind, DiagramKind::Class);
        assert_eq!(diagram.name, "Animals");
        let texts: Vec<&str> = diagram.elements.iter().map(|e| e.text.as_str()).collect();
        assert!(
            texts
                .iter()
                .any(|t| t.contains("name: String") && t.contains("move(distance: int): bool")),
            "{texts:?}"
        );
        assert!(texts.iter().any(|t| t.contains("swim()")));
        assert!(texts.iter().any(|t| t.contains("Pond<T>")));
        assert_eq!(lines(&diagram), 2);
    }

    #[test]
    fn sequence_diagrams() {
        let diagram = page(
            "sequenceDiagram\n  participant A as Alice\n  actor B as Bob\n  A->>+B: Hello\n  loop Every minute\n  B-->>-A: Hi\n  end\n  A-)B: bye\n",
        );
        assert_eq!(diagram.kind, DiagramKind::Sequence);
        assert!(diagram.elements.iter().any(|e| e.text == "Alice"));
        assert_eq!(lines(&diagram), 3);
    }

    #[test]
    fn state_diagrams() {
        let diagram =
            page("stateDiagram-v2\n  [*] --> Still\n  Still --> Moving : push\n  Moving --> [*]\n");
        assert_eq!(diagram.kind, DiagramKind::State);
        assert_eq!(lines(&diagram), 3);
    }

    #[test]
    fn other_mermaid_is_not_taken() {
        assert_eq!(kind("erDiagram\n A ||--o{ B : x"), None);
        assert_eq!(kind("flowchart TD\n A --> B"), None);
        assert_eq!(kind("%% c\nclassDiagram\n"), Some("classDiagram"));
    }
}
