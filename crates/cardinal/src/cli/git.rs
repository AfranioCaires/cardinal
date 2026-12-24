//! `cardinal diff`, `cardinal merge-driver` and `cardinal git-setup`: what lets git diff and merge `.cardinal` files.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process;

use cardinal_core::diff::{diff_projects, field_changes, Aspect, Change, ModelDiff, Status};
use cardinal_core::merge::merge3;
use cardinal_core::model::ElementKind;
use cardinal_core::palette::{status, ColorVision};
use cardinal_core::project::{Model, Project};
use cardinal_core::{format, layout, Color, Diagram, Element, ElementId};
use cardinal_i18n::{tr, tr_n};
use serde::Serialize;
use serde_json::{json, Map, Value};

use super::args::DiffFormat;
use super::load;
use super::output::{ErrorCode, Failure, Output};
use crate::render;

/// Name the driver has in the git configuration and in `.gitattributes`.
const ATTRIBUTES_LINE: &str = "*.cardinal merge=cardinal diff=cardinal";

const CONFIG: [(&str, &str); 3] = [
    ("merge.cardinal.name", "Cardinal diagram merge"),
    ("merge.cardinal.driver", "cardinal merge-driver %O %A %B"),
    ("diff.cardinal.textconv", "cardinal diff --textconv"),
];

/// The project in `path`. Git hands drivers temporary files without an extension, so a native file is told by its
/// content, and an empty file, the base when both sides added the file, is an empty project.
fn read_project(path: &str, json: bool) -> Result<Project, Failure> {
    let bytes = load::read_input(path).map_err(|e| {
        Failure::new(
            ErrorCode::Io,
            tr!("files.read_failed", path = path, error = e),
            json,
        )
    })?;
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(Project::new(""));
    }
    if format::looks_native(&bytes) {
        let text = std::str::from_utf8(&bytes)
            .map_err(|e| Failure::new(ErrorCode::Parse, format!("{path}: {e}"), json))?;
        return format::read(text).map_err(|error| {
            let code = match error {
                format::FormatError::TooNew(_) => ErrorCode::Format,
                _ => ErrorCode::Parse,
            };
            Failure::new(code, format!("{path}: {error}"), json)
        });
    }
    let documents = load::documents(path, None, json)?;
    documents
        .first()
        .map(crate::doc::Document::project)
        .ok_or_else(|| Failure::new(ErrorCode::Io, tr!("files.nothing_recoverable"), json))
}

fn write_output(path: &str, bytes: &[u8], json: bool) -> Result<(), Failure> {
    cardinal_core::atomic::write_atomic(Path::new(path), bytes).map_err(|e| {
        Failure::new(
            ErrorCode::Io,
            tr!("files.write_failed", path = path, error = e),
            json,
        )
    })
}

/// Merges `ours` and `theirs` over `base` and writes the result to `output`, or over `ours` as git expects. With
/// conflicts the result is still a whole project that records them as comments, and the command fails.
pub fn merge_driver(
    base: &str,
    ours: &str,
    theirs: &str,
    output: Option<&str>,
    json: bool,
) -> Result<Output, Failure> {
    let fail = |message: String| Failure::new(ErrorCode::Parse, message, json);
    let base = read_project(base, json)?;
    let mine = read_project(ours, json)?;
    let theirs = read_project(theirs, json)?;
    let mut outcome = merge3(&base, &mine, &theirs).map_err(|e| fail(e.to_string()))?;
    outcome.record_conflicts(&theirs, "git");
    let target = output.unwrap_or(ours);
    let text = format::write(&outcome.merged).map_err(|e| fail(e.to_string()))?;
    write_output(target, text.as_bytes(), json)?;
    let count = outcome.conflicts.len();
    if count > 0 {
        return Err(Failure::new(
            ErrorCode::Conflict,
            tr_n!("cli.merge.conflicts", count),
            json,
        ));
    }
    Ok(Output {
        text: String::new(),
        json: json!({ "output": target, "conflicts": 0 }),
    })
}

pub fn diff(
    old: &str,
    new: &str,
    format: DiffFormat,
    output: Option<&str>,
    diagram: Option<usize>,
    json: bool,
) -> Result<Output, Failure> {
    let before = read_project(old, json)?;
    let after = read_project(new, json)?;
    let found = diff_projects(&before, &after);
    let value = report_json(&before, &after, &found.models, &found.sections);
    let text = match format {
        DiffFormat::Text => report_text(&before, &after, &found.models, &found.sections),
        DiffFormat::Json => value.to_string(),
        DiffFormat::Svg => {
            if json && output.is_none() {
                return Err(Failure::new(
                    ErrorCode::Usage,
                    tr!("cli.usage.convert_json_stdout"),
                    json,
                ));
            }
            picture(&before, &after, &found.models, diagram, json)?
        }
    };
    let Some(path) = output.filter(|path| *path != "-") else {
        return Ok(Output {
            text: text.trim_end().to_string(),
            json: value,
        });
    };
    write_output(path, text.as_bytes(), json)?;
    Ok(Output {
        text: String::new(),
        json: json!({ "output": path }),
    })
}

/// The stable tag a serialized enum or tagged value is written with.
fn tag(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        Ok(Value::Object(map)) => map
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

/// What a person calls `element`: the first line of its text, or for a line the elements it joins.
fn label(element: &Element) -> String {
    if let ElementKind::Line(line) = &element.kind {
        let end = |id: Option<ElementId>| id.map_or_else(|| "?".into(), |id| format!("#{}", id.0));
        return format!("{} -> {}", end(line.a.element), end(line.line_end.element));
    }
    format!("\"{}\"", element.text.lines().next().unwrap_or_default())
}

/// The version of `change`'s element that shows what it is: the new one, or the old one of a removed element.
fn elements<'a>(
    before: Option<&'a Model>,
    after: Option<&'a Model>,
    change: &Change,
) -> (Option<&'a Element>, Option<&'a Element>) {
    let find = |model: Option<&'a Model>| model.and_then(|m| m.diagram.get(change.id()));
    (find(before), find(after))
}

fn aspect_name(aspect: Aspect) -> &'static str {
    match aspect {
        Aspect::Text => "text",
        Aspect::Moved => "moved",
        Aspect::Resized => "resized",
        Aspect::Style => "style",
        Aspect::Content => "content",
        Aspect::Details => "details",
    }
}

fn aspect_label(aspect: Aspect) -> String {
    match aspect {
        Aspect::Text => tr!("cli.diff.text"),
        Aspect::Moved => tr!("cli.diff.moved"),
        Aspect::Resized => tr!("cli.diff.resized"),
        Aspect::Style => tr!("cli.diff.style"),
        Aspect::Content => tr!("cli.diff.content"),
        Aspect::Details => tr!("cli.diff.details"),
    }
    .to_string()
}

fn section_label(section: &str) -> String {
    match section {
        "project" => tr!("cli.diff.project"),
        "papers" => tr!("cli.diff.papers"),
        "presentations" => tr!("cli.diff.presentations"),
        "links" => tr!("cli.diff.links"),
        "comments" => tr!("cli.diff.comments"),
        "snapshots" => tr!("cli.diff.snapshots"),
        _ => tr!("cli.diff.icons"),
    }
    .to_string()
}

fn report_text(
    before: &Project,
    after: &Project,
    models: &[ModelDiff],
    sections: &[&str],
) -> String {
    if models.is_empty() && sections.is_empty() {
        return tr!("cli.diff.none").to_string();
    }
    let mark = |status| match status {
        Status::Added => '+',
        Status::Removed => '-',
        Status::Changed => '~',
    };
    let mut out = String::new();
    // Writing to a String cannot fail.
    for model in models {
        writeln!(
            out,
            "{} {}",
            mark(model.status),
            tr!("cli.diff.model", id = model.id, name = model.name)
        )
        .ok();
        if model.properties {
            writeln!(out, "  ~ {}", tr!("cli.diff.properties")).ok();
        }
        let (old, new) = (before.model(&model.id), after.model(&model.id));
        for change in &model.changes {
            let (was, is) = elements(old, new, change);
            let Some(shown) = is.or(was) else {
                continue;
            };
            let sign = match change {
                Change::Added(_) => '+',
                Change::Removed(_) => '-',
                Change::Changed(..) => '~',
            };
            write!(
                out,
                "  {sign} {} {} (#{})",
                tag(&shown.kind),
                label(shown),
                shown.id.0
            )
            .ok();
            let Change::Changed(_, aspects) = change else {
                out.push('\n');
                continue;
            };
            let names: Vec<String> = aspects.iter().copied().map(aspect_label).collect();
            writeln!(out, ": {}", names.join(", ")).ok();
            let (Some(was), Some(is)) = (was, is) else {
                continue;
            };
            let fields = field_changes(was, is);
            for (sign, names) in [
                ('+', &fields.added),
                ('-', &fields.removed),
                ('~', &fields.changed),
            ] {
                for name in names {
                    writeln!(out, "      {sign} {}", tr!("cli.diff.field", name = name)).ok();
                }
            }
        }
    }
    for section in sections {
        writeln!(out, "~ {}", section_label(section)).ok();
    }
    out
}

fn report_json(
    before: &Project,
    after: &Project,
    models: &[ModelDiff],
    sections: &[&str],
) -> Value {
    let status_name = |status| match status {
        Status::Added => "added",
        Status::Removed => "removed",
        Status::Changed => "changed",
    };
    let models: Vec<Value> = models
        .iter()
        .map(|model| {
            let (old, new) = (before.model(&model.id), after.model(&model.id));
            let elements: Vec<Value> = model
                .changes
                .iter()
                .filter_map(|change| {
                    let (was, is) = elements(old, new, change);
                    let shown = is.or(was)?;
                    let mut out = json!({
                        "id": shown.id.0,
                        "kind": tag(&shown.kind),
                        "name": shown.text,
                        "change": match change {
                            Change::Added(_) => "added",
                            Change::Removed(_) => "removed",
                            Change::Changed(..) => "changed",
                        },
                    });
                    if let Change::Changed(_, aspects) = change {
                        let names: Vec<&str> = aspects.iter().copied().map(aspect_name).collect();
                        out["aspects"] = names.into();
                        let fields = field_changes(was?, is?);
                        out["fields"] = json!({
                            "added": fields.added,
                            "removed": fields.removed,
                            "changed": fields.changed,
                        });
                    }
                    Some(out)
                })
                .collect();
            json!({
                "id": model.id.0,
                "name": model.name,
                "status": status_name(model.status),
                "properties": model.properties,
                "elements": elements,
            })
        })
        .collect();
    json!({ "schema": 1, "models": models, "sections": sections })
}

/// The new version of one diagram as SVG, with what was added outlined in green, what changed in amber, and what
/// was removed drawn faded under a red outline.
fn picture(
    before: &Project,
    after: &Project,
    models: &[ModelDiff],
    wanted: Option<usize>,
    json: bool,
) -> Result<String, Failure> {
    let model = match wanted {
        Some(index) => after.models.get(index),
        None => models
            .iter()
            .find_map(|found| after.model(&found.id))
            .or_else(|| after.models.first()),
    }
    .ok_or_else(|| {
        Failure::new(
            ErrorCode::Io,
            tr!(
                "cli.error.no_diagram",
                index = wanted.unwrap_or(0),
                count = after.models.len()
            ),
            json,
        )
    })?;
    let changes = models
        .iter()
        .find(|found| found.id == model.id)
        .map_or(&[][..], |found| &found.changes);
    let old = before.model(&model.id);
    let mut diagram = model.diagram.clone();
    for change in changes {
        if let (Change::Removed(id), Some(old)) = (change, old) {
            diagram.elements.extend(old.diagram.get(*id).cloned());
        }
    }
    render::services::use_project_icons(0, 0, &after.icons);
    let mut svg = render::export::svg_with(&diagram, &Default::default());
    let end = svg.rfind("</svg>").unwrap_or(svg.len());
    svg.insert_str(end, &highlights(&diagram, changes));
    Ok(svg)
}

fn highlights(diagram: &Diagram, changes: &[Change]) -> String {
    let colors = status(ColorVision::Standard, false);
    let hex = |Color(red, green, blue, _): Color| format!("#{red:02x}{green:02x}{blue:02x}");
    // The light status colors of the design system have no green when success is drawn as text.
    let green = colors.success.map_or_else(|| "#1f7a3d".into(), hex);
    let mut out = String::new();
    for change in changes {
        let Some(element) = diagram.get(change.id()) else {
            continue;
        };
        let (name, color) = match change {
            Change::Added(_) => ("added", green.clone()),
            Change::Removed(_) => ("removed", hex(colors.error)),
            Change::Changed(..) => ("changed", hex(colors.warning)),
        };
        let ghost = matches!(change, Change::Removed(_));
        let dash = if ghost {
            " stroke-dasharray=\"6 4\""
        } else {
            ""
        };
        // Writing to a String cannot fail.
        if element.kind.is_line() {
            let points: Vec<String> = layout::drawn_route(diagram, element)
                .iter()
                .map(|p| format!("{},{}", p.x, p.y))
                .collect();
            let points = points.join(" ");
            if ghost {
                writeln!(
                    out,
                    "<polyline points=\"{points}\" fill=\"none\" stroke=\"#ffffff\" stroke-opacity=\"0.65\" stroke-width=\"5\"/>"
                )
                .ok();
            }
            writeln!(
                out,
                "<polyline class=\"{name}\" points=\"{points}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"3\" stroke-opacity=\"0.8\"{dash}/>"
            )
            .ok();
            continue;
        }
        let r = layout::element_rect(diagram, element).inflate(4.0);
        let (fill, opacity) = if ghost {
            ("#ffffff", 0.65)
        } else {
            (color.as_str(), 0.12)
        };
        writeln!(
            out,
            "<rect class=\"{name}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{fill}\" fill-opacity=\"{opacity}\" stroke=\"{color}\" stroke-width=\"2\"{dash}/>",
            r.x, r.y, r.w, r.h
        )
        .ok();
    }
    out
}

/// A summary of one file for `git diff`: one line for each thing, so that a line diff of two summaries reads as
/// what changed. Its words are not translated, or the same commit would read differently on another machine.
pub fn textconv(input: &str, json: bool) -> Result<Output, Failure> {
    let project = read_project(input, json)?;
    let text = summary(&project);
    Ok(Output {
        json: json!({ "summary": text }),
        text: text.trim_end().to_string(),
    })
}

/// `value` without the entries that only say "nothing": `false`, `null` and empty text, lists and maps.
fn set_entries(value: Value) -> Map<String, Value> {
    let Value::Object(map) = value else {
        return Map::new();
    };
    map.into_iter()
        .filter(|(_, value)| match value {
            Value::Null | Value::Bool(false) => false,
            Value::String(text) => !text.is_empty(),
            Value::Array(items) => !items.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
            _ => true,
        })
        .collect()
}

fn line_of(value: &impl Serialize) -> String {
    // What does not serialize is left out of a summary meant for reading.
    let map = set_entries(serde_json::to_value(value).unwrap_or_default());
    if map.is_empty() {
        return String::new();
    }
    format!(" {}", Value::Object(map))
}

fn summary(project: &Project) -> String {
    // Writing to a String cannot fail.
    let mut out = String::new();
    writeln!(out, "project {:?}", project.name).ok();
    if !project.author.is_empty() {
        writeln!(out, "author {:?}", project.author).ok();
    }
    if !project.notes.is_empty() {
        writeln!(out, "notes {:?}", project.notes).ok();
    }
    for (key, value) in &project.settings {
        writeln!(out, "setting {key} = {value}").ok();
    }
    for model in &project.models {
        let diagram = &model.diagram;
        writeln!(
            out,
            "model {} {:?} ({})",
            model.id,
            diagram.name,
            tag(&diagram.kind)
        )
        .ok();
        for layer in &diagram.layers {
            writeln!(out, "  layer{}", line_of(layer)).ok();
        }
        for (key, value) in &diagram.extra {
            writeln!(out, "  setting {key} = {value:?}").ok();
        }
        for element in &diagram.elements {
            summarize_element(&mut out, element);
        }
        for view in &model.views {
            writeln!(out, "  view{}", line_of(view)).ok();
        }
    }
    for paper in &project.papers {
        writeln!(
            out,
            "paper {} {:?}{}",
            paper.id,
            paper.name,
            line_of(&paper.props)
        )
        .ok();
        for block in &paper.blocks {
            writeln!(out, "  block{}", line_of(block)).ok();
        }
    }
    for presentation in &project.presentations {
        writeln!(
            out,
            "presentation {} {:?}{}",
            presentation.id,
            presentation.name,
            line_of(&presentation.props)
        )
        .ok();
        for slide in &presentation.slides {
            writeln!(out, "  slide{}", line_of(slide)).ok();
        }
    }
    for link in &project.links {
        writeln!(out, "link {} -> {}", link.from, link.to).ok();
    }
    for comment in &project.comments {
        writeln!(out, "comment{}", line_of(comment)).ok();
    }
    for snapshot in &project.snapshots {
        writeln!(
            out,
            "snapshot {} {} {:?}",
            snapshot.id, snapshot.model, snapshot.label
        )
        .ok();
    }
    for icon in &project.icons {
        writeln!(out, "icon {:?} ({} bytes)", icon.name, icon.svg.len()).ok();
    }
    out
}

fn summarize_element(out: &mut String, element: &Element) {
    let b = element.bounds;
    // Writing to a String cannot fail.
    write!(
        out,
        "  #{} {} {}",
        element.id.0,
        tag(&element.kind),
        label(element)
    )
    .ok();
    if element.kind.is_line() {
        out.push('\n');
    } else {
        writeln!(out, " at {},{} size {}x{}", b.x, b.y, b.w, b.h).ok();
    }
    let mut rest = set_entries(serde_json::to_value(element).unwrap_or_default());
    for key in ["id", "type", "bounds", "text"] {
        rest.shift_remove(key);
    }
    if let ElementKind::Table(table) = &element.kind {
        rest.shift_remove("fields");
        rest.shift_remove("constraints");
        for field in &table.fields {
            let mut flags = set_entries(serde_json::to_value(field).unwrap_or_default());
            flags.shift_remove("name");
            flags.shift_remove("data_type");
            writeln!(
                out,
                "    field {} {}{}",
                field.name,
                field.data_type,
                line_of(&flags)
            )
            .ok();
        }
        for constraint in &table.constraints {
            writeln!(out, "    constraint{}", line_of(constraint)).ok();
        }
    }
    // A routed line's points follow the shapes it joins and would repeat every move.
    if matches!(&element.kind, ElementKind::Line(line) if line.smart) {
        rest.shift_remove("points");
    }
    for (key, value) in rest {
        writeln!(out, "    {key} = {value}").ok();
    }
}

/// Says what git needs to use the driver and the summary, or with `write` sets it up in the repository here.
pub fn git_setup(write: bool, json: bool) -> Result<Output, Failure> {
    let commands: Vec<String> = CONFIG
        .iter()
        .map(|(key, value)| format!("git config {key} \"{value}\""))
        .collect();
    let text = if write {
        let attributes = configure(Path::new("."), json)?;
        tr!("cli.git.written", path = attributes.display())
    } else {
        format!(
            "# {}\n{ATTRIBUTES_LINE}\n\n# {}\n{}",
            tr!("cli.git.attributes"),
            tr!("cli.git.commands"),
            commands.join("\n")
        )
    };
    Ok(Output {
        text,
        json: json!({ "attributes": ATTRIBUTES_LINE, "commands": commands, "written": write }),
    })
}

/// Runs git in `folder` and returns what it printed.
fn git(folder: &Path, args: &[&str], json: bool) -> Result<String, Failure> {
    let fail =
        |error: String| Failure::new(ErrorCode::Io, tr!("cli.git.failed", error = error), json);
    let output = process::Command::new("git")
        .args(args)
        .current_dir(folder)
        .output()
        .map_err(|e| fail(e.to_string()))?;
    if !output.status.success() {
        return Err(fail(String::from_utf8_lossy(&output.stderr).trim().into()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().into())
}

/// Adds the attributes line to the repository that holds `folder`, once, sets its configuration and returns the
/// attributes file.
fn configure(folder: &Path, json: bool) -> Result<PathBuf, Failure> {
    let root = git(folder, &["rev-parse", "--show-toplevel"], json)?;
    let path = Path::new(&root).join(".gitattributes");
    let failed = |e: std::io::Error| {
        Failure::new(
            ErrorCode::Io,
            tr!("files.write_failed", path = path.display(), error = e),
            json,
        )
    };
    let mut text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(failed(error)),
    };
    if !text.lines().any(|line| line.trim() == ATTRIBUTES_LINE) {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(ATTRIBUTES_LINE);
        text.push('\n');
        cardinal_core::atomic::write_atomic(&path, text.as_bytes()).map_err(failed)?;
    }
    for (key, value) in CONFIG {
        git(folder, &["config", key, value], json)?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests;
