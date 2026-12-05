use super::{set_sketch_level, sketch_level, Extra};

/// Element extra: the element's id in the text, when it differs from its label or cannot be made from it.
pub const ID: &str = "mermaid.id";
/// Lifeline extra: `actor` for a participant declared with that keyword.
pub const PARTICIPANT: &str = "mermaid.participant";
/// Element extra: the `@{ ... }` properties of a participant, actor or use case, as written.
pub const TYPE: &str = "mermaid.type";
/// Lifeline extra: the text after `box` of the box holding the participant.
pub const BOX: &str = "mermaid.box";
/// Message or use case line extra: the arrow as written (`-x`, `--)`, `<--`, `--->`...), when the relation cannot
/// tell it.
pub const ARROW: &str = "mermaid.arrow";
/// Note extra: where the note sits, as written after `Note` (`right of A`, `over A,B`).
pub const NOTE: &str = "mermaid.note";
/// Fragment extra: the heights of its `else`, `and` or `option` dividers below its top, comma separated.
pub const SECTIONS: &str = "mermaid.sections";
/// Fragment extra: the color of a `rect` block, as written.
pub const COLOR: &str = "mermaid.color";
/// Diagram extra: the `autonumber` statement, as written.
pub const AUTONUMBER: &str = "mermaid.autonumber";

/// Mind map topic or use case extra: the brackets around its text (`[]`, `()`, `(())`, `))((`, `)(`, `{{}}`), when
/// they draw a shape the model does not have.
pub const SHAPE: &str = "mermaid.shape";
/// Element extra: `true` when its text was written as a Markdown string (`"`...`"`).
pub const MARKDOWN: &str = "mermaid.markdown";
/// Element extra: its icon as written: the classes inside a mind map's `::icon(...)`, the name inside an
/// architecture service's or group's `(...)`, or inside a tree view node's `icon(...)`.
pub const ICON: &str = "mermaid.icon";
/// Architecture edge extra: the sides its two ends leave their services from, as written (`L R`, `B T`).
pub const SIDES: &str = "mermaid.sides";
/// Architecture edge extra: the ends written with `{group}`, leaving their service's group: `from`, `to` or
/// `from to`.
pub const GROUP_ENDS: &str = "mermaid.group_ends";
/// Block diagram extra, on the diagram or a composite block: its `columns` statement's value.
pub const COLUMNS: &str = "mermaid.columns";
/// Block extra: how many columns it spans, when more than one.
pub const SPAN: &str = "mermaid.span";
/// Block extra: how many empty columns (`space`) come before it.
pub const SPACE: &str = "mermaid.space";
/// Block diagram extra, on the diagram or a composite block: how many empty columns come after its last block.
pub const SPACE_AFTER: &str = "mermaid.space_after";
/// User journey task extra: its score, as written.
pub const SCORE: &str = "mermaid.score";
/// User journey task extra: the actors taking part, as written after the score.
pub const ACTORS: &str = "mermaid.actors";
/// Tree view node extra: the description written after `##`.
pub const DESCRIPTION: &str = "mermaid.description";
/// Element extra: the classes given by `:::`, separated by spaces.
pub const CLASS: &str = "mermaid.class";
/// Actor or use case extra: the text inside its `<<...>>` stereotype.
pub const STEREOTYPE: &str = "mermaid.stereotype";
/// C4 element or relation extra: the macro as written (`SystemQueue_Ext`, `Deployment_Node`, `Rel_U`...), when the
/// element kind alone would write another one.
pub const MACRO: &str = "mermaid.macro";
/// C4 element or relation extra: the arguments after those the model holds (sprite, tags, `$link=...`), as written.
pub const ARGS: &str = "mermaid.args";
/// C4 element or relation extra: the arguments of its `UpdateElementStyle` or `UpdateRelStyle`, after the names.
pub const UPDATE: &str = "mermaid.update";
/// C4 relation extra: the index of a `RelIndex`.
pub const INDEX: &str = "mermaid.index";
/// Use case line extra: the id written before its operator, as in `opens@-->`.
pub const EDGE: &str = "mermaid.edge";
/// Diagram extra: the diagram keyword (`C4Dynamic`, `C4Deployment`...), when the elements do not tell it.
pub const HEADER: &str = "mermaid.header";
/// Diagram extra: the `direction` of a use case diagram, as written.
pub const DIRECTION: &str = "mermaid.direction";
/// Diagram extra: the arguments of a C4 `UpdateLayoutConfig`.
pub const LAYOUT_CONFIG: &str = "mermaid.layout_config";
/// Diagram extra: statements kept as written because the model has nothing to hold them, one per line.
pub const STATEMENTS: &str = "mermaid.statements";

/// Diagram extra: the front matter entries other than `title` and `config`, as written.
pub const FRONT: &str = "mermaid.front";
/// Diagram extra: the entries under `config:` in the front matter, unindented, except a `look: handDrawn`, which is
/// the diagram's sketch mode.
pub const CONFIG: &str = "mermaid.config";
/// Diagram extra: the `%%{init: ...}%%` directives, as written.
pub const INIT: &str = "mermaid.init";

/// The value Mermaid's `look` takes for hand-drawn diagrams.
const HAND_DRAWN: &str = "handDrawn";

/// How far the lines of `block` are indented at least, blank lines aside.
fn indent_of(block: &[&str]) -> usize {
    block
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0)
}

/// A YAML scalar without its quotes.
fn unquote(value: &str) -> &str {
    let value = value.trim();
    ['"', '\'']
        .iter()
        .find_map(|q| value.strip_prefix(*q).and_then(|v| v.strip_suffix(*q)))
        .unwrap_or(value)
}

/// The numbers of the lines of `text` that belong to a `%%{ ... }%%` directive, which may span several lines.
fn directive_lines(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut open = false;
    for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        if !open && !line.trim_start().starts_with("%%{") {
            continue;
        }
        out.push(i);
        open = !line.trim_end().ends_with("}%%");
    }
    out
}

/// `text` with the lines of its `%%{ ... }%%` directives left blank, so readers that skip `%%` comments line by line
/// do not stumble on a directive written over several lines. Line numbers stay the same.
pub fn without_directives(text: &str) -> String {
    let skip = directive_lines(text);
    let mut out: String = text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .map(|(i, line)| if skip.contains(&i) { "" } else { line })
        .collect::<Vec<_>>()
        .join("\n");
    out.push('\n');
    out
}

/// Reads the front matter and the `%%{init: ...}%%` directives of Mermaid `text` into diagram extra `extra`:
/// `look: handDrawn` turns the sketch mode on (any other look turns it off), the rest of the configuration
/// (`theme`, `themeVariables`, `layout`...) is kept as written. Returns the front matter `title`, if any.
pub fn read_preamble(text: &str, extra: &mut Extra) -> Option<String> {
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let start = lines.iter().position(|l| !l.trim().is_empty());
    let front = start
        .filter(|&s| lines.get(s).is_some_and(|l| l.trim() == "---"))
        .and_then(|s| {
            let rest = lines.get(s + 1..)?;
            let close = rest.iter().position(|l| l.trim() == "---")?;
            rest.get(..close)
        })
        .unwrap_or(&[]);
    let mut title = None;
    let mut config: Vec<&str> = Vec::new();
    let mut others: Vec<&str> = Vec::new();
    let mut in_config = false;
    for line in front {
        let top = !line.starts_with([' ', '\t']) && !line.trim().is_empty();
        if top {
            in_config = line.trim_end() == "config:";
            if in_config {
                continue;
            }
            if let Some(value) = line.strip_prefix("title:") {
                title = Some(unquote(value).to_string());
                continue;
            }
        }
        let bucket = if in_config { &mut config } else { &mut others };
        bucket.push(line);
    }
    let base = indent_of(&config);
    let mut hand_drawn = false;
    let config: Vec<&str> = config
        .into_iter()
        .map(|l| l.get(base..).unwrap_or(l.trim_start()))
        .filter(|l| match l.strip_prefix("look:") {
            Some(value) => {
                hand_drawn = unquote(value) == HAND_DRAWN;
                !hand_drawn
            }
            None => true,
        })
        .collect();
    let init = directive_lines(text)
        .into_iter()
        .filter_map(|i| lines.get(i).map(|l| l.trim_end()))
        .collect::<Vec<_>>()
        .join("\n");
    if init.contains("look") && init.contains(HAND_DRAWN) {
        hand_drawn = true;
    }
    super::set_or_remove(extra, CONFIG, config.join("\n").trim_end().to_string());
    super::set_or_remove(extra, FRONT, others.join("\n").trim_end().to_string());
    super::set_or_remove(extra, INIT, init);
    match hand_drawn {
        true if sketch_level(extra).is_none() => set_sketch_level(extra, Some(1)),
        true => {}
        false => set_sketch_level(extra, None),
    }
    title
}

/// The front matter and directives that open the Mermaid text of a diagram named `title` with diagram extra
/// `extra`; empty when there is nothing to say. The sketch mode is written as `look: handDrawn`.
pub fn write_preamble(title: &str, extra: &Extra) -> String {
    let sketched = sketch_level(extra).is_some();
    let init = extra.get(INIT).map_or("", |s| s.as_str());
    let init_draws = init.contains("look") && init.contains(HAND_DRAWN);
    let mut config: Vec<String> = Vec::new();
    if sketched && !init_draws {
        config.push(format!("look: {HAND_DRAWN}"));
    }
    config.extend(
        extra
            .get(CONFIG)
            .into_iter()
            .flat_map(|c| c.lines())
            .map(str::to_string),
    );
    let mut out = String::new();
    let front = extra.get(FRONT).map_or("", |s| s.as_str());
    let titled = !title.trim().is_empty();
    if titled || !front.is_empty() || !config.is_empty() {
        out.push_str("---\n");
        if titled {
            let plain = title.replace('"', "'").replace(['\n', '\r'], " ");
            out.push_str(&format!("title: \"{plain}\"\n"));
        }
        for line in front.lines() {
            out.push_str(line);
            out.push('\n');
        }
        if !config.is_empty() {
            out.push_str("config:\n");
            for line in &config {
                out.push_str(&format!("  {line}\n"));
            }
        }
        out.push_str("---\n");
    }
    if !init.is_empty() {
        let init = if sketched {
            init.to_string()
        } else {
            init.replace(HAND_DRAWN, "classic")
        };
        out.push_str(&init);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_drawn_look_becomes_the_sketch_mode_and_the_rest_is_kept() {
        let text = "---\ntitle: Hello Title\nconfig:\n  look: handDrawn\n  theme: base\n  themeVariables:\n    primaryColor: \"#00ff00\"\n---\nflowchart\n  Hello --> World\n";
        let mut extra = Extra::new();
        let title = read_preamble(text, &mut extra);
        assert_eq!(title.as_deref(), Some("Hello Title"));
        assert_eq!(sketch_level(&extra), Some(1));
        assert_eq!(
            extra.get(CONFIG).map(String::as_str),
            Some("theme: base\nthemeVariables:\n  primaryColor: \"#00ff00\"")
        );
        let written = write_preamble("Hello Title", &extra);
        assert_eq!(
            written,
            "---\ntitle: \"Hello Title\"\nconfig:\n  look: handDrawn\n  theme: base\n  themeVariables:\n    primaryColor: \"#00ff00\"\n---\n"
        );
    }

    #[test]
    fn a_directive_is_kept_and_its_hand_drawn_look_follows_the_sketch_mode() {
        let text = "%%{init: { 'look': 'handDrawn', 'theme': 'dark' } }%%\nflowchart LR\n";
        let mut extra = Extra::new();
        assert_eq!(read_preamble(text, &mut extra), None);
        assert_eq!(sketch_level(&extra), Some(1));
        assert_eq!(
            write_preamble("", &extra),
            "%%{init: { 'look': 'handDrawn', 'theme': 'dark' } }%%\n"
        );
        set_sketch_level(&mut extra, None);
        assert_eq!(
            write_preamble("", &extra),
            "%%{init: { 'look': 'classic', 'theme': 'dark' } }%%\n"
        );
    }

    #[test]
    fn text_without_a_look_turns_the_sketch_mode_off() {
        let mut extra = Extra::new();
        set_sketch_level(&mut extra, Some(2));
        read_preamble("flowchart LR\n", &mut extra);
        assert_eq!(sketch_level(&extra), None);
        assert_eq!(write_preamble("", &extra), "");
    }
}
