//! PlantUML text (`.puml`, `.plantuml`, `.pu`, `.iuml`, `.wsd`).
//!
//! Each `@startuml … @enduml` block becomes one or more pages. The block's diagram type is judged from its
//! content, as PlantUML does: activity (`start`, `:action;`), state (`[*]`, `state`), class and component
//! (`class`, `interface`, `[Component]`...), use case (`(Use case)`, `usecase`) or sequence (`A -> B : text`).
//! The text is read into the shared UML [`Model`] and laid out automatically, since PlantUML stores no
//! positions. Styling (`skinparam`, colors, directions), notes and layout hints are left out.

use std::collections::HashMap;

use cardinal_core::DiagramKind;
use cardinal_i18n::tr;

use crate::model::{auto_pages, single_page, El, End, Feature, Model, Param};
use crate::{plantuml_c4, Error, Import, Page};

/// Whether `bytes` is PlantUML text.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = cardinal_readers::text::head(bytes, 4000);
    head.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('\''))
        .is_some_and(|l| l.starts_with("@start"))
}

pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let text = cardinal_readers::text::decode_text(bytes).replace(['\r', '\u{feff}'], "");
    let mut pages = Vec::new();
    let mut warnings = Vec::new();
    let mut block: Option<(String, String, Vec<String>)> = None;
    for raw in text.lines() {
        let text = raw.trim();
        if let Some(rest) = text.strip_prefix("@start") {
            let (what, name) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            block = Some((what.to_string(), name.trim().to_string(), Vec::new()));
            continue;
        }
        if text.starts_with("@end") {
            if let Some((what, name, lines)) = block.take() {
                read_block(&what, &name, &lines, &mut pages, &mut warnings);
            }
            continue;
        }
        if let Some((_, _, lines)) = block.as_mut() {
            lines.push(raw.to_string());
        }
    }
    if let Some((what, name, lines)) = block {
        read_block(&what, &name, &lines, &mut pages, &mut warnings);
    }
    Import::of(pages, warnings)
}

fn read_block(
    what: &str,
    name: &str,
    raw: &[String],
    pages: &mut Vec<Page>,
    warnings: &mut Vec<String>,
) {
    if what != "uml" {
        warnings.push(tr!("uml.warn.unsupported_block", what = what));
        return;
    }
    let (title, lines) = clean(raw);
    let title = title.or_else(|| (!name.is_empty()).then(|| name.to_string()));
    if plantuml_c4::looks_like(&lines) {
        let text = title.unwrap_or_else(|| "C4".into());
        match plantuml_c4::read(&lines, &text) {
            Some(diagram) => pages.push(Page {
                name: text,
                diagram,
            }),
            None => warnings.push(tr!("uml.warn.c4_empty").into()),
        }
        return;
    }
    draw(detect(&lines), title, &lines, pages, warnings);
}

/// Reads the lines of one diagram of type `kind` into pages.
pub(crate) fn read_lines(
    kind: Kind,
    name: &str,
    raw: &[String],
    pages: &mut Vec<Page>,
    warnings: &mut Vec<String>,
) {
    let (title, lines) = clean(raw);
    let title = title.or_else(|| (!name.is_empty()).then(|| name.to_string()));
    draw(kind, title, &lines, pages, warnings);
}

fn draw(
    kind: Kind,
    title: Option<String>,
    lines: &[String],
    pages: &mut Vec<Page>,
    warnings: &mut Vec<String>,
) {
    let model = match kind {
        Kind::Activity => activity(lines),
        Kind::OldActivity => old_activity(lines),
        Kind::State => state(lines),
        Kind::Sequence => sequence(lines, title.as_deref().unwrap_or("")),
        Kind::UseCase | Kind::Class => structure(lines, kind),
    };
    let mut got = match kind {
        // One PlantUML diagram may mix classes, components, actors and use cases; they stay together.
        Kind::UseCase | Kind::Class => {
            let uc = model.elems.values().any(|e| e.kind == "UseCase");
            let kind = if uc {
                DiagramKind::UseCase
            } else {
                DiagramKind::Class
            };
            let text = title
                .clone()
                .unwrap_or_else(|| if uc { "Use cases" } else { "Classes" }.into());
            single_page(&model, kind, &text).into_iter().collect()
        }
        _ => auto_pages(&model),
    };
    if let (Some(text), 1) = (title, got.len()) {
        got[0].name = text.clone();
        got[0].diagram.name = text;
    }
    if got.is_empty() {
        warnings.push(tr!("uml.warn.nothing_drawn").into());
    }
    pages.extend(got);
}

/// The block's lines without comments, styling, notes and other parts that draw nothing, and its title.
fn clean(raw: &[String]) -> (Option<String>, Vec<String>) {
    let mut out = Vec::new();
    let mut title = None;
    let mut skip_until: Option<&str> = None;
    let mut brace_skip = 0usize;
    let mut in_comment = false;
    for raw in raw {
        let mut line = raw.trim().to_string();
        if in_comment {
            let Some(i) = line.find("'/") else {
                continue;
            };
            in_comment = false;
            line = line[i + 2..].trim().to_string();
        }
        if let Some(i) = line.find("/'") {
            if let Some(j) = line[i..].find("'/") {
                line = format!("{}{}", &line[..i], &line[i + j + 2..])
                    .trim()
                    .to_string();
            } else {
                in_comment = true;
                line = line[..i].trim().to_string();
            }
        }
        if line.is_empty() || line.starts_with('\'') {
            continue;
        }
        if brace_skip > 0 {
            brace_skip += line.matches('{').count();
            brace_skip = brace_skip.saturating_sub(line.matches('}').count());
            continue;
        }
        if let Some(end) = skip_until {
            if line.to_ascii_lowercase().replace(' ', "").starts_with(end) {
                skip_until = None;
            }
            continue;
        }
        let low = line.to_ascii_lowercase();
        let word = low
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '!')
            .next()
            .unwrap_or("");
        match word {
            "skinparam" | "style" if line.ends_with('{') => {
                brace_skip = 1;
                continue;
            }
            "title" if !line.contains(':') || low.starts_with("title ") => {
                let text = line[5..].trim();
                if text.is_empty() {
                    skip_until = Some("endtitle");
                } else {
                    title = Some(text.to_string());
                }
                continue;
            }
            "legend" => {
                skip_until = Some("endlegend");
                continue;
            }
            "header" | "footer" | "caption" | "center" if !line.contains("->") => {
                if (word == "header" || word == "footer") && line.split_whitespace().count() == 1 {
                    skip_until = Some(if word == "header" {
                        "endheader"
                    } else {
                        "endfooter"
                    });
                }
                continue;
            }
            "note" | "hnote" | "rnote" => {
                // `note left of A : text` is one line; `note left of A` opens a block.
                if !line.contains(':') {
                    skip_until = Some("endnote");
                }
                continue;
            }
            "skinparam" | "hide" | "show" | "scale" | "left" | "top" | "autonumber"
            | "activate" | "deactivate" | "destroy" | "create" | "newpage" | "!include"
            | "!define" | "!theme" | "!pragma" | "!function" | "!procedure" | "!endfunction"
            | "!endprocedure" | "!if" | "!endif" | "!else" | "!ifdef" | "!ifndef" | "skin"
            | "allowmixing" | "set" | "remove" | "mainframe" | "footbox" | "hide footbox"
            | "box" | "together" | "sprite" | "ref" | "delay" => {
                if word == "ref" && !line.contains(':') {
                    skip_until = Some("endref");
                }
                continue;
            }
            _ => {}
        }
        if line.starts_with('!')
            || low == "end box"
            || line.starts_with("...")
            || line.starts_with("|||")
            || line.starts_with("==")
        {
            continue;
        }
        out.push(line);
    }
    (title, out)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Activity,
    OldActivity,
    State,
    Class,
    UseCase,
    Sequence,
}

fn first_word(text: &str) -> &str {
    text.split(|c: char| c.is_whitespace() || c == '(' || c == '{' || c == '"')
        .next()
        .unwrap_or("")
}

fn detect(lines: &[String]) -> Kind {
    let has = |f: &dyn Fn(&str) -> bool| lines.iter().any(|l| f(l));
    if has(&|l| {
        matches!(
            l,
            "start" | "stop" | "endif" | "end fork" | "repeat" | "endwhile"
        ) || (l.starts_with(':')
            && !l.starts_with("::")
            && take_name(l).is_none_or(|(_, _, rest)| rest.trim_start().starts_with(';')))
            || l.starts_with("if (")
            || l.starts_with("while (")
    }) {
        return Kind::Activity;
    }
    if has(&|l| l.contains("(*)")) {
        return Kind::OldActivity;
    }
    if has(&|l| l.contains("[*]") || first_word(l) == "state") {
        return Kind::State;
    }
    if has(&|l| {
        matches!(
            first_word(l),
            "class"
                | "interface"
                | "enum"
                | "abstract"
                | "annotation"
                | "entity"
                | "object"
                | "struct"
                | "exception"
                | "record"
                | "component"
                | "node"
                | "artifact"
                | "package"
                | "namespace"
                | "map"
                | "protocol"
                | "metaclass"
                | "dataclass"
        ) || l.contains("<|")
            || l.contains("|>")
            || (l.starts_with('[') && !l.starts_with("[*]"))
    }) {
        // `entity` and `database` also declare sequence participants.
        if !has(&|l| {
            matches!(
                first_word(l),
                "participant" | "boundary" | "control" | "collections" | "queue"
            )
        }) {
            return Kind::Class;
        }
    }
    if has(&|l| {
        first_word(l) == "usecase"
            || (l.starts_with('(') && !l.starts_with("(*)"))
            || l.contains(" (") && l.contains("--")
            || l.contains("-> (")
            || l.contains(":") && l.starts_with(':')
    }) {
        return Kind::UseCase;
    }
    if has(&|l| {
        matches!(
            first_word(l),
            "participant"
                | "actor"
                | "boundary"
                | "control"
                | "entity"
                | "database"
                | "collections"
                | "queue"
                | "alt"
                | "loop"
                | "opt"
                | "par"
                | "group"
                | "return"
        )
    }) || has(&|l| {
        relation(l)
            .is_some_and(|r| r.arrow.contains('>') && !r.arrow.contains("--") || r.label.is_some())
    }) {
        // Sequence arrows are short (`->`, `-->`); class diagrams use these too, but rarely with a message.
        if !has(&|l| {
            relation(l).is_some_and(|r| {
                r.arrow.contains("..")
                    || r.arrow.contains('*')
                    || r.arrow.contains('o') && r.arrow.len() > 2
            })
        }) {
            return Kind::Sequence;
        }
    }
    Kind::Class
}

// ---------------------------------------------------------------------------------------------------------
// Names and arrows.

#[derive(Clone, Copy, PartialEq, Debug)]
enum Form {
    Bare,
    Quoted,
    /// `(Use case)`
    Paren,
    /// `:Actor:`
    Colon,
    /// `[Component]`, `[*]`
    Bracket,
    /// `() Interface`
    Lollipop,
}

/// A name at the start of `input`: its text, how it was written and what follows.
fn take_name(input: &str) -> Option<(String, Form, &str)> {
    let input = input.trim_start();
    let closing = |open: char, close: char, form: Form| -> Option<(String, Form, &str)> {
        let text = input.strip_prefix(open)?;
        let end = text.find(close)?;
        Some((
            text[..end].trim().to_string(),
            form,
            &text[end + close.len_utf8()..],
        ))
    };
    match input.chars().next()? {
        '"' => closing('"', '"', Form::Quoted),
        '(' if input.starts_with("()") => {
            let (text, form, rest) = take_name(&input[2..])?;
            Some((
                text,
                if form == Form::Bare {
                    Form::Lollipop
                } else {
                    form
                },
                rest,
            ))
        }
        '(' => closing('(', ')', Form::Paren),
        '[' => closing('[', ']', Form::Bracket),
        ':' if !input.starts_with("::") => {
            closing(':', ':', Form::Colon).filter(|(n, _, _)| !n.is_empty())
        }
        _ => {
            let mut end = 0;
            let bytes = input.as_bytes();
            let it = input.char_indices().peekable();
            for (i, character) in it {
                let ok = character.is_alphanumeric()
                    || matches!(character, '_' | '.' | '$' | '\\' | '/')
                    || (character == ':' && bytes.get(i + 1) == Some(&b':'))
                    || (character == ':' && i > 0 && bytes[i - 1] == b':');
                // `-` inside a name (`my-service`) but not an arrow.
                let dash = character == '-'
                    && i > 0
                    && input[i + 1..].starts_with(|n: char| n.is_alphanumeric())
                    && !input[..i].ends_with([' ', '-', '.']);
                if !ok && !dash {
                    break;
                }
                end = i + character.len_utf8();
            }
            (end > 0).then(|| (input[..end].to_string(), Form::Bare, &input[end..]))
        }
    }
}

/// The key and display name of `name as alias`: the quoted one is the name shown and the other the key
/// (`class "Long name" as L`, `participant L as "Long name"`, `component Comp as C`).
fn aliased(name: String, alias: String, alias_form: Form) -> (String, String) {
    if alias_form == Form::Quoted {
        (name, alias)
    } else {
        (alias, name)
    }
}

/// A line `left ["m"] arrow ["m"] right [: label]`.
#[derive(Clone, Debug, Default)]
struct Rel {
    left: String,
    left_form: Option<Form>,
    left_mult: String,
    /// The arrow with colors, directions and lengths taken out (`<|--`, `..>`, `*--`).
    arrow: String,
    right_mult: String,
    right: String,
    right_form: Option<Form>,
    label: Option<String>,
}

fn quoted(input: &str) -> (String, &str) {
    let text = input.trim_start();
    if let Some(rest) = text.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (rest[..end].to_string(), &rest[end + 1..]);
        }
    }
    (String::new(), input)
}

/// The arrow at the start of `input`, normalized, and what follows.
fn take_arrow(input: &str) -> Option<(String, &str)> {
    let text = input.trim_start();
    let mut out = String::new();
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        if character == '[' && !out.is_empty() {
            // `-[#red,dashed]->`
            let end = rest.find(']')?;
            if rest[..end].contains("dashed") || rest[..end].contains("dotted") {
                out = out.replace('-', ".");
            }
            rest = &rest[end + 1..];
            continue;
        }
        if out.ends_with(['-', '.']) {
            if let Some(text) = ["up", "down", "left", "right", "u", "d", "l", "r"]
                .iter()
                .find(|w| rest.starts_with(**w) && rest[w.len()..].starts_with(['-', '.']))
            {
                rest = &rest[text.len()..];
                continue;
            }
        }
        if !"<>|*o#x+^-.=}{\\/".contains(character) {
            break;
        }
        // A letter `o` or `x` right before a name belongs to the name.
        if matches!(character, 'o' | 'x')
            && rest[1..].starts_with(|n: char| n.is_alphanumeric() || n == '_')
            && out.ends_with(['-', '.'])
        {
            break;
        }
        if matches!(character, 'o' | 'x') && out.is_empty() && !rest[1..].starts_with(['-', '.']) {
            break;
        }
        out.push(character);
        rest = &rest[character.len_utf8()..];
    }
    let line = out.contains('-') || out.contains('.');
    (line && out.len() >= 2 || out == "->" || out == "-" || out == "..").then_some((out, rest))
}

/// `name<T>`: generic parameters right after a name, when what is in the brackets is not an arrow.
fn with_generics(name: String, rest: &str) -> (String, &str) {
    if let Some(text) = rest.strip_prefix('<') {
        if let Some(end) = text.find('>') {
            let inner = &text[..end];
            if !inner.is_empty()
                && inner
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, ',' | ' ' | '_' | '?' | '.'))
            {
                return (format!("{name}<{inner}>"), &text[end + 1..]);
            }
        }
    }
    (name, rest)
}

fn relation(line: &str) -> Option<Rel> {
    let (left, lf, rest) = take_name(line)?;
    let (left, rest) = with_generics(left, rest);
    let (left_mult, rest) = quoted(rest);
    let (arrow, rest) = take_arrow(rest)?;
    // A quoted string after the arrow is a multiplicity only when a name follows it.
    let (right_mult, right, rf, rest) = match quoted(rest) {
        (mult, after) if !mult.is_empty() => match take_name(after) {
            Some((name, form, remainder)) => (mult, name, form, remainder),
            None => (String::new(), mult, Form::Quoted, after),
        },
        _ => {
            let (name, form, text) = take_name(rest)?;
            (String::new(), name, form, text)
        }
    };
    let (right, rest) = with_generics(right, rest);
    let rest = rest.trim();
    let label = rest
        .strip_prefix(':')
        .map(|l| l.trim().replace("\\n", "\n"))
        .filter(|l| !l.is_empty());
    if !rest.is_empty() && label.is_none() && !rest.starts_with('#') && !rest.starts_with("<<") {
        return None;
    }
    Some(Rel {
        left,
        left_form: Some(lf),
        left_mult,
        arrow,
        right_mult,
        right,
        right_form: Some(rf),
        label,
    })
}

/// The ends of an arrow: what is drawn at the left and right of its line.
fn heads(arrow: &str) -> (&str, &str, bool) {
    let start = arrow.find(['-', '.', '=']).unwrap_or(0);
    let end = arrow
        .rfind(['-', '.', '='])
        .map(|i| i + 1)
        .unwrap_or(arrow.len());
    (
        &arrow[..start],
        &arrow[end..],
        arrow[start..end].contains('.'),
    )
}

/// `«a»` stereotypes in `text`, and `text` without them.
fn stereotypes(text: &str) -> (Vec<String>, String) {
    let mut out = Vec::new();
    let mut rest = text.to_string();
    while let Some(i) = rest.find("<<") {
        let Some(j) = rest[i..].find(">>") else { break };
        for st in rest[i + 2..i + j].split(',') {
            let st = st.trim();
            // `<< (S,#FF7700) Singleton >>`: the spot is styling.
            let st = st.rsplit(')').next().unwrap_or(st).trim();
            if !st.is_empty() {
                out.push(st.to_string());
            }
        }
        rest = format!("{}{}", &rest[..i], &rest[i + j + 2..]);
    }
    (out, rest.trim().to_string())
}

/// Removes a trailing `#color`, `##[dashed]` or `{…}` tag list.
fn strip_style(input: &str) -> &str {
    let input = input.trim();
    let text = match input.find(" #") {
        Some(i) => &input[..i],
        None => input,
    };
    text.trim()
}

#[derive(Default)]
struct Builder {
    model: Model,
    keys: HashMap<String, String>,
    n: usize,
}

impl Builder {
    fn next(&mut self) -> String {
        self.n += 1;
        format!("p{}", self.n)
    }

    fn find(&self, key: &str) -> Option<String> {
        self.keys.get(key).cloned()
    }

    /// The element known as `key`, created as a `kind` named `name` the first time.
    fn node(&mut self, key: &str, kind: &str, name: &str) -> String {
        if let Some(id) = self.keys.get(key) {
            return id.clone();
        }
        let id = self.next();
        self.model.add(El {
            id: id.clone(),
            kind: kind.into(),
            name: name.replace("\\n", "\n"),
            ..El::default()
        });
        self.keys.insert(key.to_string(), id.clone());
        id
    }

    fn add(&mut self, mut el: El) -> String {
        el.id = self.next();
        let id = el.id.clone();
        self.model.add(el);
        id
    }

    fn el(&mut self, id: &str) -> &mut El {
        let Model { elems, order } = &mut self.model;
        elems.entry(id.to_string()).or_insert_with(|| {
            order.push(id.to_string());
            El {
                id: id.to_string(),
                ..El::default()
            }
        })
    }
}

// ---------------------------------------------------------------------------------------------------------
// Class, component and use case diagrams.

const DECLS: &[(&str, &str)] = &[
    ("abstract class", "Class"),
    ("abstract", "Class"),
    ("class", "Class"),
    ("interface", "Interface"),
    ("enum", "Enumeration"),
    ("annotation", "Class"),
    ("entity", "Class"),
    ("struct", "Class"),
    ("exception", "Class"),
    ("record", "Class"),
    ("dataclass", "Class"),
    ("protocol", "Interface"),
    ("metaclass", "Class"),
    ("stereotype", "Class"),
    ("object", "InstanceSpecification"),
    ("map", "InstanceSpecification"),
    ("json", "InstanceSpecification"),
    ("component", "Component"),
    ("artifact", "Artifact"),
    ("node", "Node"),
    ("database", "Node"),
    ("cloud", "Node"),
    ("storage", "Node"),
    ("queue", "Component"),
    ("stack", "Component"),
    ("file", "Artifact"),
    ("folder", "Component"),
    ("frame", "Component"),
    ("agent", "Component"),
    ("boundary", "Class"),
    ("control", "Class"),
    ("actor", "Actor"),
    ("usecase", "UseCase"),
];

/// A declaration: its kind, stereotypes, key, display name, whether it opens a body, and `extends` targets.
struct Decl {
    kind: &'static str,
    keyword: &'static str,
    key: String,
    name: String,
    stereotypes: Vec<String>,
    body: bool,
    extends: Vec<String>,
    implements: Vec<String>,
}

fn declaration(text: &str) -> Option<Decl> {
    let low = text.to_ascii_lowercase();
    let &(keyword, kind) = DECLS.iter().find(|(k, _)| {
        low.starts_with(k) && low[k.len()..].starts_with(|c: char| c.is_whitespace() || c == '"')
    })?;
    let rest = &text[keyword.len()..];
    let body = rest.trim_end().ends_with('{');
    let rest = rest
        .trim_end()
        .trim_end_matches('{')
        .trim_end_matches("{}")
        .trim();
    let (stereos, rest) = stereotypes(rest);
    let rest = strip_style(&rest).to_string();
    let (name, form, after) = take_name(&rest)?;
    let mut name = name;
    let mut after = after.trim().to_string();
    // Generic parameters: `class Box<T>`.
    if after.starts_with('<') {
        if let Some(end) = after.find('>') {
            name = format!("{name}{}", &after[..=end]);
            after = after[end + 1..].trim().to_string();
        }
    }
    let mut key = match form {
        Form::Bracket | Form::Paren | Form::Colon => format!("{form:?}:{name}"),
        _ => name.clone(),
    };
    if let Some(text) = after
        .strip_prefix("as ")
        .or_else(|| after.strip_prefix("as\t"))
    {
        let (alias, alias_form, more) = take_name(text)?;
        (key, name) = aliased(name, alias, alias_form);
        after = more.trim().to_string();
    }
    let mut extends = Vec::new();
    let mut implements = Vec::new();
    let mut list = None;
    for word in after
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
    {
        match word {
            "extends" => list = Some(0),
            "implements" => list = Some(1),
            _ => match list {
                Some(0) => extends.push(word.to_string()),
                Some(1) => implements.push(word.to_string()),
                _ => {}
            },
        }
    }
    let mut stereotypes = stereos;
    if matches!(
        keyword,
        "entity"
            | "annotation"
            | "struct"
            | "exception"
            | "record"
            | "boundary"
            | "control"
            | "database"
            | "queue"
    ) && kind != "Actor"
    {
        stereotypes.insert(0, keyword.to_string());
    }
    Some(Decl {
        kind,
        keyword,
        key,
        name,
        stereotypes,
        body,
        extends,
        implements,
    })
}

/// An attribute or operation line of a class body.
fn member(line: &str) -> Option<(bool, Feature)> {
    let mut text = line.trim().trim_end_matches(';').trim().to_string();
    if text.is_empty() || text.chars().all(|c| matches!(c, '-' | '.' | '=' | '_')) {
        return None;
    }
    // Separators with a title: `-- private --`.
    if (text.starts_with("--")
        || text.starts_with("..")
        || text.starts_with("==")
        || text.starts_with("__"))
        && text.len() > 2
    {
        return None;
    }
    let mut feature = Feature::default();
    for (tag, set) in [
        ("{static}", 0),
        ("{classifier}", 0),
        ("{abstract}", 1),
        ("{field}", 2),
        ("{method}", 3),
    ] {
        if text.contains(tag) {
            text = text.replace(tag, "").trim().to_string();
            match set {
                0 => feature.is_static = true,
                1 => feature.is_abstract = true,
                _ => {}
            }
        }
    }
    if let Some(first) = text.chars().next() {
        if let Some(visibility) = crate::build::visibility_name(&text[..first.len_utf8()]) {
            feature.visibility = visibility.into();
            text = text[1..].trim().to_string();
        }
    }
    if let (Some(open), Some(close)) = (text.find('('), text.rfind(')')) {
        if open < close {
            feature.name = text[..open].trim().to_string();
            for param in text[open + 1..close]
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
            {
                let (name, ty) = match param.split_once(':') {
                    Some((name, ty)) => (name.trim().to_string(), ty.trim().to_string()),
                    None => (param.to_string(), String::new()),
                };
                feature.params.push(Param {
                    direction: "in".into(),
                    name,
                    type_name: ty,
                    ..Param::default()
                });
            }
            let ret = text[close + 1..].trim().trim_start_matches(':').trim();
            if !ret.is_empty() {
                feature.params.push(Param {
                    direction: "return".into(),
                    type_name: ret.to_string(),
                    ..Param::default()
                });
            }
            return Some((true, feature));
        }
    }
    match text.split_once(':') {
        Some((name, type_text)) => {
            feature.name = name.trim().to_string();
            let value = type_text.trim();
            match value.split_once('=') {
                Some((type_name, default)) => {
                    feature.type_name = type_name.trim().to_string();
                    feature.default = default.trim().to_string();
                }
                None => feature.type_name = value.to_string(),
            }
        }
        None => feature.name = text,
    }
    Some((false, feature))
}

fn structure(lines: &[String], kind: Kind) -> Model {
    let mut builder = Builder::default();
    let use_case = kind == Kind::UseCase;
    // Implicit elements: what a name written this way is when nothing declared it.
    let implicit = |form: Option<Form>| -> &'static str {
        match form {
            Some(Form::Paren) => "UseCase",
            Some(Form::Colon) => "Actor",
            Some(Form::Bracket) => "Component",
            Some(Form::Lollipop) => "Interface",
            _ if use_case => "Actor",
            _ => "Class",
        }
    };
    let key_of = |name: &str, form: Option<Form>| -> String {
        match form {
            Some(bracketed @ (Form::Paren | Form::Colon | Form::Bracket)) => {
                format!("{bracketed:?}:{name}")
            }
            _ => name.to_string(),
        }
    };
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        i += 1;
        if line == "}" || line.ends_with('{') && !line.contains(' ') {
            continue;
        }
        if let Some(decl) = declaration(line) {
            let is_abstract = decl.keyword.starts_with("abstract");
            let id = if let Some(id) = builder.find(&decl.key) {
                id
            } else {
                builder.node(&decl.key, decl.kind, &decl.name)
            };
            // A short alias declared after the long name: `actor "Long name" as L` is found as `L` too.
            builder.keys.entry(decl.name.clone()).or_insert(id.clone());
            {
                let element = builder.el(&id);
                element.kind = decl.kind.into();
                element.name = decl.name.replace("\\n", "\n");
                element.is_abstract |= is_abstract;
                element.stereotypes.extend(decl.stereotypes);
            }
            for (list, rel) in [
                (&decl.extends, "Generalization"),
                (&decl.implements, "InterfaceRealization"),
            ] {
                for name in list {
                    let target = builder.node(
                        name,
                        if rel == "Generalization" {
                            decl.kind
                        } else {
                            "Interface"
                        },
                        name,
                    );
                    builder.add(El {
                        kind: rel.into(),
                        source: Some(id.clone()),
                        target: Some(target),
                        ..El::default()
                    });
                }
            }
            if decl.body {
                let mut depth = 1;
                while i < lines.len() {
                    let body_line = &lines[i];
                    i += 1;
                    if body_line.starts_with('}') {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                        continue;
                    }
                    if body_line.ends_with('{') {
                        depth += 1;
                    }
                    match decl.kind {
                        "Enumeration" => {
                            let lit = body_line.trim_end_matches([',', ';']).trim();
                            if !lit.is_empty() && !lit.starts_with("--") {
                                builder.el(&id).literals.push(lit.to_string());
                            }
                        }
                        "InstanceSpecification" => {
                            let slot = body_line.replace("=>", "=");
                            builder.el(&id).slots.push(slot.trim().to_string());
                        }
                        _ => {
                            if let Some((op, feature)) = member(body_line) {
                                let element = builder.el(&id);
                                if op {
                                    element.operations.push(feature);
                                } else {
                                    element.attributes.push(feature);
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }
        if let Some(rel) = relation(line) {
            let (lh, rh, dashed) = heads(&rel.arrow);
            let left = builder.node(
                &key_of(&rel.left, rel.left_form),
                implicit(rel.left_form),
                &rel.left,
            );
            let text = builder.node(
                &key_of(&rel.right, rel.right_form),
                implicit(rel.right_form),
                &rel.right,
            );
            let label = rel.label.clone().unwrap_or_default();
            let (st, label_rest) = stereotypes(&label);
            let tri_l = lh.contains('|') || lh.contains('^');
            let tri_r = rh.contains('|') || rh.contains('^');
            let include = st.iter().any(|s| s.eq_ignore_ascii_case("include"));
            let extend = st
                .iter()
                .any(|s| s.eq_ignore_ascii_case("extend") || s.eq_ignore_ascii_case("extends"));
            if tri_l || tri_r {
                let (child, parent) = if tri_l { (text, left) } else { (left, text) };
                builder.add(El {
                    kind: if dashed {
                        "InterfaceRealization"
                    } else {
                        "Generalization"
                    }
                    .into(),
                    source: Some(child),
                    target: Some(parent),
                    name: label_rest,
                    ..El::default()
                });
                continue;
            }
            let (src, dst) = if lh.contains('<') && !rh.contains('>') {
                (text.clone(), left.clone())
            } else {
                (left.clone(), text.clone())
            };
            if include || extend {
                builder.add(El {
                    kind: if include { "Include" } else { "Extend" }.into(),
                    source: Some(src),
                    target: Some(dst),
                    ..El::default()
                });
                continue;
            }
            if dashed {
                builder.add(El {
                    kind: "Dependency".into(),
                    source: Some(src),
                    target: Some(dst),
                    name: label_rest,
                    stereotypes: st,
                    ..El::default()
                });
                continue;
            }
            let end = |head: &str, participant: String, mult: &str| End {
                participant: Some(participant),
                multiplicity: mult.to_string(),
                aggregation: if head.contains('*') {
                    "composite"
                } else if head.contains('o') {
                    "shared"
                } else {
                    "none"
                }
                .into(),
                navigable: Some(head.contains('<') || head.contains('>')),
                ..End::default()
            };
            // The diamond sits at the whole, which is the end the other one belongs to.
            let ends = vec![
                end(lh, left, &rel.left_mult),
                end(rh, text, &rel.right_mult),
            ];
            builder.add(El {
                kind: "Association".into(),
                ends,
                name: label_rest
                    .trim_start_matches(['<', '>'])
                    .trim_end_matches(['<', '>'])
                    .trim()
                    .to_string(),
                stereotypes: st,
                ..El::default()
            });
            continue;
        }
        // `Class : member`
        if let Some((name, form, rest)) = take_name(line) {
            if let Some(text) = rest.trim().strip_prefix(':') {
                let id = builder.node(&key_of(&name, Some(form)), implicit(Some(form)), &name);
                if let Some((op, feature)) = member(text) {
                    let el = builder.el(&id);
                    if op {
                        el.operations.push(feature);
                    } else {
                        el.attributes.push(feature);
                    }
                }
                continue;
            }
            // A lone name declares an element: `(Login)`, `[Server]`, `:User:`, `(Long name) as (L)`.
            if form != Form::Bare {
                let rest = strip_style(rest);
                match rest.strip_prefix("as ").and_then(take_name) {
                    Some((alias, af, _)) => {
                        let id =
                            builder.node(&key_of(&alias, Some(af)), implicit(Some(form)), &name);
                        builder.keys.entry(key_of(&name, Some(form))).or_insert(id);
                    }
                    None if rest.is_empty() || rest.starts_with("<<") => {
                        builder.node(&key_of(&name, Some(form)), implicit(Some(form)), &name);
                    }
                    None => {}
                }
            }
        }
    }
    builder.model
}

// ---------------------------------------------------------------------------------------------------------
// Sequence diagrams.

fn sequence(lines: &[String], name: &str) -> Model {
    let mut builder = Builder::default();
    let inter = builder.add(El {
        kind: "Interaction".into(),
        name: if name.is_empty() {
            "Sequence".into()
        } else {
            name.to_string()
        },
        ..El::default()
    });
    let lifeline = |builder: &mut Builder, key: &str, name: &str| -> String {
        let id = builder.node(key, "Lifeline", name);
        builder.el(&id).owner = Some(inter.clone());
        id
    };
    let mut calls: Vec<(String, String)> = Vec::new();
    for line in lines {
        let fw = first_word(line);
        if matches!(
            fw,
            "participant"
                | "actor"
                | "boundary"
                | "control"
                | "entity"
                | "database"
                | "collections"
                | "queue"
        ) {
            let rest = strip_style(&line[fw.len()..]).to_string();
            let (st, rest) = stereotypes(&rest);
            let Some((participant, _, after)) = take_name(&rest) else {
                continue;
            };
            let mut key = participant.clone();
            let mut name = participant;
            let after = after.trim();
            if let Some(alias_text) = after.strip_prefix("as ") {
                if let Some((alias, af, _)) = take_name(alias_text) {
                    (key, name) = aliased(name, alias, af);
                }
            }
            let id = lifeline(&mut builder, &key, &name);
            let el = builder.el(&id);
            el.name = name.replace("\\n", "\n");
            el.stereotypes = st;
            if fw != "participant" {
                el.stereotypes.insert(0, fw.to_string());
            }
            continue;
        }
        if fw == "return" {
            if let Some((from, to)) = calls.pop() {
                builder.add(El {
                    kind: "Message".into(),
                    sort: "reply".into(),
                    source: Some(to),
                    target: Some(from),
                    name: line[6..].trim().to_string(),
                    owner: Some(inter.clone()),
                    ..El::default()
                });
            }
            continue;
        }
        let Some(rel) = relation(line) else { continue };
        if !rel.arrow.contains('>')
            && !rel.arrow.contains('<')
            && !rel.arrow.contains('\\')
            && !rel.arrow.contains('/')
        {
            continue;
        }
        let left = lifeline(&mut builder, &rel.left, &rel.left);
        let text = lifeline(&mut builder, &rel.right, &rel.right);
        let reversed = rel.arrow.starts_with('<') && !rel.arrow.ends_with('>');
        let (from, to) = if reversed { (text, left) } else { (left, text) };
        let sort = if rel.arrow.contains("--") {
            "reply"
        } else if rel.arrow.contains(">>")
            || rel.arrow.contains("<<")
            || rel.arrow.contains('\\')
            || rel.arrow.contains('/')
        {
            "asynchCall"
        } else {
            "synchCall"
        };
        if sort == "synchCall" {
            calls.push((from.clone(), to.clone()));
        } else if sort == "reply" {
            calls.pop();
        }
        builder.add(El {
            kind: "Message".into(),
            sort: sort.into(),
            source: Some(from),
            target: Some(to),
            name: rel.label.unwrap_or_default(),
            owner: Some(inter.clone()),
            ..El::default()
        });
    }
    builder.model
}

// ---------------------------------------------------------------------------------------------------------
// State diagrams.

fn state(lines: &[String]) -> Model {
    let mut builder = Builder::default();
    let sm = builder.add(El {
        kind: "StateMachine".into(),
        name: "State machine".into(),
        ..El::default()
    });
    let mut scopes = vec![sm.clone()];
    let make = |builder: &mut Builder, key: &str, scopes: &[String], initial: bool| -> String {
        let owner = scopes.last().cloned();
        if key == "[*]" {
            let scope = owner.clone().unwrap_or_default();
            let pseudo_key = format!("[*]{}@{scope}", if initial { "i" } else { "f" });
            let id = builder.node(
                &pseudo_key,
                if initial { "Pseudostate" } else { "FinalState" },
                "",
            );
            if initial {
                builder.el(&id).sort = "initial".into();
            }
            builder.el(&id).owner = owner;
            return id;
        }
        if key == "[H]" || key == "[H*]" {
            let id = builder.node(key, "Pseudostate", "H");
            builder.el(&id).sort = if key == "[H]" {
                "shallowHistory"
            } else {
                "deepHistory"
            }
            .into();
            builder.el(&id).owner = owner;
            return id;
        }
        let fresh = builder.find(key).is_none();
        let id = builder.node(key, "State", key);
        if fresh {
            builder.el(&id).owner = owner;
        }
        id
    };
    for line in lines {
        if line.starts_with('}') {
            if scopes.len() > 1 {
                scopes.pop();
            }
            continue;
        }
        if line == "--" || line == "||" {
            continue;
        }
        if let Some(rest) = line.strip_prefix("state ") {
            let open = rest.trim_end().ends_with('{');
            let rest = rest.trim_end().trim_end_matches('{').trim();
            let (st, rest) = stereotypes(rest);
            let rest = strip_style(&rest).to_string();
            let Some((name, _, after)) = take_name(&rest) else {
                continue;
            };
            let (mut key, mut name) = (name.clone(), name);
            let after = after.trim();
            let mut desc = String::new();
            if let Some(alias_text) = after.strip_prefix("as ") {
                if let Some((alias, af, more)) = take_name(alias_text) {
                    (key, name) = aliased(name, alias, af);
                    desc = more.trim().trim_start_matches(':').trim().to_string();
                }
            } else if let Some(text) = after.strip_prefix(':') {
                desc = text.trim().to_string();
            }
            let id = make(&mut builder, &key, &scopes, true);
            let element = builder.el(&id);
            element.name = name.replace("\\n", "\n");
            if !desc.is_empty() {
                element.doc = desc;
            }
            for stereotype in st {
                match stereotype.as_str() {
                    "choice" | "fork" | "join" | "junction" => {
                        element.kind = "Pseudostate".into();
                        element.sort = stereotype;
                    }
                    "end" => element.kind = "FinalState".into(),
                    "start" => {
                        element.kind = "Pseudostate".into();
                        element.sort = "initial".into();
                    }
                    _ => element.stereotypes.push(stereotype),
                }
            }
            if open {
                scopes.push(id);
            }
            continue;
        }
        if let Some(rel) = relation(line) {
            let rev = rel.arrow.starts_with('<') && !rel.arrow.ends_with('>');
            let (lk, rk) = if rev {
                (&rel.right, &rel.left)
            } else {
                (&rel.left, &rel.right)
            };
            let lk = if rel.left_form == Some(Form::Bracket) && !rev
                || rel.right_form == Some(Form::Bracket) && rev
            {
                format!("[{lk}]")
            } else {
                lk.clone()
            };
            let rk = if rel.right_form == Some(Form::Bracket) && !rev
                || rel.left_form == Some(Form::Bracket) && rev
            {
                format!("[{rk}]")
            } else {
                rk.clone()
            };
            let source = make(&mut builder, &lk, &scopes, true);
            let text = make(&mut builder, &rk, &scopes, false);
            let label = rel.label.unwrap_or_default();
            builder.add(El {
                kind: "Transition".into(),
                source: Some(source),
                target: Some(text),
                trigger: label,
                owner: Some(sm.clone()),
                ..El::default()
            });
            continue;
        }
        // `State : description`
        if let Some((name, _, rest)) = take_name(line) {
            if let Some(text) = rest.trim().strip_prefix(':') {
                let id = make(&mut builder, &name, &scopes, true);
                let el = builder.el(&id);
                if !el.doc.is_empty() {
                    el.doc.push('\n');
                }
                el.doc += text.trim();
            }
        }
    }
    builder.model
}

// ---------------------------------------------------------------------------------------------------------
// Activity diagrams.

struct Flow {
    builder: Builder,
    act: String,
    /// The nodes the next one continues from, with the guard of that flow.
    tails: Vec<(String, String)>,
}

impl Flow {
    fn node(&mut self, kind: &str, name: &str) -> String {
        let id = self.builder.add(El {
            kind: kind.into(),
            name: name.replace("\\n", "\n"),
            owner: Some(self.act.clone()),
            ..El::default()
        });
        for (text, guard) in std::mem::take(&mut self.tails) {
            self.flow(&text, &id, &guard);
        }
        self.tails = vec![(id.clone(), String::new())];
        id
    }

    fn flow(&mut self, from: &str, to: &str, guard: &str) {
        self.builder.add(El {
            kind: "ControlFlow".into(),
            source: Some(from.to_string()),
            target: Some(to.to_string()),
            guard: guard.to_string(),
            owner: Some(self.act.clone()),
            ..El::default()
        });
    }

    /// A decision whose condition `cond` is written on the flows into it, since the diamond holds no text.
    fn decision(&mut self, cond: &str) -> String {
        let before = self.builder.model.order.len();
        let id = self.node("DecisionNode", cond);
        let new: Vec<String> = self.builder.model.order[before..].to_vec();
        for added in new {
            let el = self.builder.el(&added);
            if el.kind == "ControlFlow" && el.guard.is_empty() && el.name.is_empty() {
                el.name = cond.to_string();
            }
        }
        id
    }
}

/// `(text)` at the start of `input`, and what follows.
fn paren(input: &str) -> (String, &str) {
    let text = input.trim();
    if let Some(inner) = text.strip_prefix('(') {
        let mut depth = 1;
        for (i, character) in inner.char_indices() {
            match character {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return (inner[..i].trim().to_string(), &inner[i + 1..]);
                    }
                }
                _ => {}
            }
        }
    }
    (String::new(), text)
}

enum Open {
    If {
        dec: String,
        ends: Vec<(String, String)>,
        has_else: bool,
    },
    While {
        dec: String,
    },
    Repeat {
        start: String,
    },
    Fork {
        ends: Vec<(String, String)>,
    },
}

fn activity(lines: &[String]) -> Model {
    let mut flow = Flow {
        builder: Builder::default(),
        act: String::new(),
        tails: Vec::new(),
    };
    flow.act = flow.builder.add(El {
        kind: "Activity".into(),
        name: "Activity".into(),
        ..El::default()
    });
    let mut stack: Vec<Open> = Vec::new();
    let mut pending: Option<String> = None;
    for line in lines {
        // Multi-line actions run until the line that ends them.
        if let Some(pending_text) = pending.as_mut() {
            pending_text.push('\n');
            pending_text.push_str(line);
            if line.ends_with([';', '|', '<', '>', '/', ']', '}']) {
                let text = pending_text
                    .trim_end_matches([';', '|', '<', '>', '/', ']', '}'])
                    .to_string();
                pending = None;
                flow.node("OpaqueAction", &text);
            }
            continue;
        }
        let line = line.as_str();
        let low = line.to_ascii_lowercase();
        // `#color:action;` and `-> label;` arrows.
        let action = line.strip_prefix(':').or_else(|| {
            line.starts_with('#')
                .then(|| line.find(':').map(|i| &line[i + 1..]))
                .flatten()
        });
        if let Some(action) = action {
            if action.ends_with([';', '|', '<', '>', '/', ']', '}']) {
                let text = action.trim_end_matches([';', '|', '<', '>', '/', ']', '}']);
                flow.node("OpaqueAction", text);
            } else {
                pending = Some(action.to_string());
            }
            continue;
        }
        if let Some(label) = line.strip_prefix("->").or_else(|| line.strip_prefix("-[")) {
            let label = label
                .rsplit(']')
                .next()
                .unwrap_or(label)
                .trim_start_matches("->");
            let label = label.trim().trim_end_matches(';').trim();
            for tail in flow.tails.iter_mut() {
                tail.1 = label.to_string();
            }
            continue;
        }
        match low.as_str() {
            "start" => {
                flow.node("InitialNode", "");
                continue;
            }
            "stop" | "end" => {
                flow.node("ActivityFinalNode", "");
                flow.tails.clear();
                continue;
            }
            "kill" | "detach" => {
                flow.tails.clear();
                continue;
            }
            "fork" | "split" => {
                let id = flow.node("ForkNode", "");
                flow.tails = vec![(id, String::new())];
                stack.push(Open::Fork { ends: Vec::new() });
                continue;
            }
            "fork again" | "split again" => {
                if let Some(Open::Fork { ends }) = stack.last_mut() {
                    ends.extend(std::mem::take(&mut flow.tails));
                }
                // The next branch starts at the fork again.
                let fork = flow
                    .builder
                    .model
                    .order
                    .iter()
                    .rev()
                    .find(|id| {
                        flow.builder
                            .model
                            .get(id)
                            .is_some_and(|e| e.kind == "ForkNode")
                    })
                    .cloned();
                flow.tails = fork.map(|id| vec![(id, String::new())]).unwrap_or_default();
                continue;
            }
            _ => {}
        }
        if low.starts_with("end fork")
            || low.starts_with("end merge")
            || low.starts_with("end split")
        {
            if let Some(Open::Fork { mut ends }) = stack.pop() {
                ends.extend(std::mem::take(&mut flow.tails));
                flow.tails = ends;
                let kind = if low.starts_with("end fork") {
                    "JoinNode"
                } else {
                    "MergeNode"
                };
                flow.node(kind, "");
            }
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("if ")
            .or_else(|| line.strip_prefix("if("))
        {
            let rest = if line.starts_with("if(") {
                &line[2..]
            } else {
                rest
            };
            let (cond, rest) = paren(rest);
            let dec = flow.decision(&cond);
            let label = rest
                .trim()
                .strip_prefix("then")
                .map(|r| paren(r).0)
                .unwrap_or_default();
            flow.tails = vec![(dec.clone(), label)];
            stack.push(Open::If {
                dec,
                ends: Vec::new(),
                has_else: false,
            });
            continue;
        }
        if let Some(rest) = low.strip_prefix("elseif").map(|_| &line[6..]) {
            if let Some(Open::If { dec, ends, .. }) = stack.last_mut() {
                ends.extend(std::mem::take(&mut flow.tails));
                let (cond, rest) = paren(rest);
                let label = rest
                    .trim()
                    .strip_prefix("then")
                    .map(|r| paren(r).0)
                    .unwrap_or_default();
                let text = if label.is_empty() {
                    cond
                } else {
                    format!("{cond}: {label}")
                };
                flow.tails = vec![(dec.clone(), text)];
            }
            continue;
        }
        if low.starts_with("else") {
            if let Some(Open::If {
                dec,
                ends,
                has_else,
            }) = stack.last_mut()
            {
                ends.extend(std::mem::take(&mut flow.tails));
                *has_else = true;
                flow.tails = vec![(dec.clone(), paren(&line[4..]).0)];
            }
            continue;
        }
        if low.starts_with("endif") || low.starts_with("end if") {
            if let Some(Open::If {
                dec,
                mut ends,
                has_else,
            }) = stack.pop()
            {
                ends.extend(std::mem::take(&mut flow.tails));
                if !has_else {
                    ends.push((dec, String::new()));
                }
                flow.tails = ends;
            }
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("while ")
            .or_else(|| line.strip_prefix("while("))
        {
            let rest = if line.starts_with("while(") {
                &line[5..]
            } else {
                rest
            };
            let (cond, rest) = paren(rest);
            let dec = flow.decision(&cond);
            let label = rest
                .trim()
                .strip_prefix("is")
                .map(|r| paren(r).0)
                .unwrap_or_default();
            flow.tails = vec![(dec.clone(), label)];
            stack.push(Open::While { dec });
            continue;
        }
        if low.starts_with("endwhile") || low.starts_with("end while") {
            if let Some(Open::While { dec }) = stack.pop() {
                for (tail, guard) in std::mem::take(&mut flow.tails) {
                    flow.flow(&tail, &dec, &guard);
                }
                let label =
                    paren(line.trim_start_matches(|c: char| c.is_alphabetic() || c == ' ')).0;
                flow.tails = vec![(dec, label)];
            }
            continue;
        }
        if low == "repeat" || low.starts_with("repeat :") || low.starts_with("repeat:") {
            let start = flow.node("MergeNode", "");
            stack.push(Open::Repeat { start });
            if let Some(i) = line.find(':') {
                flow.node("OpaqueAction", line[i + 1..].trim_end_matches(';'));
            }
            continue;
        }
        if let Some(rest) = low.strip_prefix("repeat while").map(|_| &line[12..]) {
            if let Some(Open::Repeat { start }) = stack.pop() {
                let (cond, rest) = paren(rest);
                let dec = flow.decision(&cond);
                let rest = rest.trim();
                let yes = rest
                    .strip_prefix("is")
                    .map(|r| paren(r).0)
                    .unwrap_or_default();
                flow.flow(&dec, &start, &yes);
                let no = rest
                    .find("not")
                    .map(|i| paren(&rest[i + 3..]).0)
                    .unwrap_or_default();
                flow.tails = vec![(dec, no)];
            }
        }
    }
    flow.builder.model
}

/// The legacy activity syntax: `(*) --> "Action"`, `"A" --> [guard] "B"`, `--> (*)`.
fn old_activity(lines: &[String]) -> Model {
    let mut builder = Builder::default();
    let act = builder.add(El {
        kind: "Activity".into(),
        name: "Activity".into(),
        ..El::default()
    });
    let mut last: Option<String> = None;
    let node = |builder: &mut Builder, name: &str, left: bool| -> String {
        let (key, kind) = match name {
            "*" if left => ("(*)start".to_string(), "InitialNode"),
            "*" => ("(*)end".to_string(), "ActivityFinalNode"),
            other => (other.to_string(), "OpaqueAction"),
        };
        let id = builder.node(&key, kind, if name == "*" { "" } else { name });
        builder.el(&id).owner = Some(act.clone());
        id
    };
    for raw in lines {
        // A line may leave out its source: `--> "Next"` continues from the last node.
        let line = if raw.starts_with('-') {
            match &last {
                Some(_) => format!("\"\u{1}\" {raw}"),
                None => continue,
            }
        } else {
            raw.clone()
        };
        let mut guard = String::new();
        let line = match (line.find("-> ["), line.find("->[")) {
            (Some(i), _) | (None, Some(i)) => {
                let tail = &line[i..];
                let open = tail.find('[').unwrap_or(0);
                let close = tail.find(']').unwrap_or(open);
                guard = tail[open + 1..close].to_string();
                format!("{}->{}", &line[..i], &tail[close + 1..])
            }
            _ => line,
        };
        let Some(rel) = relation(&line) else { continue };
        let source = if rel.left == "\u{1}" {
            last.clone().unwrap_or_default()
        } else {
            node(&mut builder, &rel.left, true)
        };
        let text = node(&mut builder, &rel.right, false);
        builder.add(El {
            kind: "ControlFlow".into(),
            source: Some(source),
            target: Some(text.clone()),
            guard: std::mem::take(&mut guard),
            owner: Some(act.clone()),
            ..El::default()
        });
        last = Some(text);
    }
    builder.model
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::ElementKind;

    fn pages(src: &str) -> Vec<crate::Page> {
        read(src.as_bytes()).expect("reads").pages
    }

    fn texts(page: &crate::Page) -> Vec<String> {
        page.diagram
            .elements
            .iter()
            .map(|e| e.text.clone())
            .collect()
    }

    fn lines(page: &crate::Page) -> usize {
        page.diagram
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Line(_)))
            .count()
    }

    #[test]
    fn recognizes_plantuml() {
        assert!(looks_like(b"' c\n@startuml\nA -> B\n@enduml"));
        assert!(!looks_like(b"<xml/>"));
    }

    #[test]
    fn class_diagrams() {
        let pages = pages(
            "@startuml\ntitle Shop\nabstract class Animal <<Entity>> {\n  - name : String\n  + {abstract} speak() : void\n}\n\
             class Dog extends Animal\ninterface Pet\nDog ..|> Pet\nenum Color {\n RED\n GREEN\n}\n\
             Owner \"1\" *-- \"0..*\" Dog : owns >\nDog ..> Color\n@enduml",
        );
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].name, "Shop");
        let texts = texts(&pages[0]);
        assert!(texts.iter().any(|t| t.contains("Animal")
            && t.contains("name: String")
            && t.contains("speak(): void")));
        assert!(texts.iter().any(|t| t.contains("RED")));
        assert_eq!(lines(&pages[0]), 4);
    }

    #[test]
    fn sequence_diagrams() {
        let pages = pages(
            "@startuml\nactor User\nparticipant \"Web Server\" as W\nUser -> W : login\nactivate W\nW --> User : ok\n\
             alt failure\nW ->> User : retry\nend\n@enduml",
        );
        let diagram = &pages[0].diagram;
        assert_eq!(diagram.kind, cardinal_core::DiagramKind::Sequence);
        assert!(texts(&pages[0]).iter().any(|t| t == "Web Server"));
        assert_eq!(lines(&pages[0]), 3);
    }

    #[test]
    fn use_case_diagrams() {
        let pages = pages(
            "@startuml\nleft to right direction\nactor Customer as C\nrectangle Shop {\n  usecase (Checkout) as UC1\n  (Pay)\n}\n\
             C --> UC1\nUC1 .> (Pay) : <<include>>\n@enduml",
        );
        assert_eq!(pages[0].diagram.kind, cardinal_core::DiagramKind::UseCase);
        assert!(texts(&pages[0]).iter().any(|t| t.contains("Checkout")));
        assert_eq!(lines(&pages[0]), 2);
    }

    #[test]
    fn state_diagrams() {
        let pages = pages(
            "@startuml\n[*] --> Idle\nIdle --> Running : start\nstate Running {\n  [*] --> Fast\n}\nRunning --> [*]\n@enduml",
        );
        assert_eq!(pages[0].diagram.kind, cardinal_core::DiagramKind::State);
        assert!(texts(&pages[0]).iter().any(|t| t == "start"));
        assert_eq!(lines(&pages[0]), 4);
    }

    #[test]
    fn activity_diagrams() {
        let pages = pages(
            "@startuml\nstart\n:Read input;\nif (valid?) then (yes)\n  :Save;\nelse (no)\n  :Show\n  error;\nendif\n\
             while (more?)\n  :Next;\nendwhile\nstop\n@enduml",
        );
        assert_eq!(pages[0].diagram.kind, cardinal_core::DiagramKind::Activity);
        let texts = texts(&pages[0]);
        assert!(texts.iter().any(|t| t == "Show\nerror"));
        assert!(texts.iter().any(|t| t == "[yes]"));
    }

    #[test]
    fn several_blocks_and_old_activity() {
        let pages = pages(
            "@startuml\nA -> B : hi\n@enduml\n\n@startuml\n(*) --> \"First\"\n--> [ok] \"Second\"\n\"Second\" --> (*)\n@enduml",
        );
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[1].diagram.kind, cardinal_core::DiagramKind::Activity);
        assert_eq!(lines(&pages[1]), 3);
    }
}
