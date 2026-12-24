//! The `.cardinal` file format.
//!
//! A file is a pretty-printed JSON envelope `{ format, version, app, project }`.
//! [`write`] and [`read`] convert between it and [`Project`]. Positions are kept out of
//! the elements and stored in a per-diagram `layout` map keyed by element id (`bounds`
//! and `points` only), so moving things around yields small, separate diffs in version
//! control. Versions above [`SCHEMA_VERSION`] are refused with [`FormatError::TooNew`].

use cardinal_i18n::tr;
use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value};
use thiserror::Error;

use crate::model::Diagram;
use crate::project::{Model, Project};

/// File extension written by the app, without the dot.
pub const EXTENSION: &str = "cardinal";
/// Value of the envelope's `format` field.
pub const FORMAT_MARKER: &str = "cardinal";
/// Envelope version this build writes and the newest it reads.
pub const SCHEMA_VERSION: u32 = 3;

/// Why a file could not be read or written. Messages are localized.
#[derive(Debug, Error)]
pub enum FormatError {
    #[error("{}", tr!("core.format.invalid", detail = .0))]
    Json(#[from] serde_json::Error),
    /// The JSON has no known `format` marker.
    #[error("{}", tr!("core.format.not_diagram"))]
    NotDiagram,
    /// The file's version is newer than [`SCHEMA_VERSION`].
    #[error("{}", tr!("core.format.too_new", version = .0))]
    TooNew(u32),
    #[error("{}", tr!("core.format.corrupt", detail = .0))]
    Corrupt(String),
}

#[derive(Deserialize)]
struct Header {
    format: Option<String>,
    version: Option<u32>,
}

const LAYOUT_KEYS: [&str; 2] = ["bounds", "points"];

/// Serializes a project to the file text, ending with a newline.
pub fn write(project: &Project) -> Result<String, FormatError> {
    let mut tree = serde_json::to_value(project)?;
    if let Some(models) = tree.get_mut("models").and_then(Value::as_array_mut) {
        for model in models {
            if let Some(diagram) = model.get_mut("diagram") {
                split_layout(diagram);
            }
        }
    }
    for key in ["links", "snapshots"] {
        if let Some(items) = tree.get_mut(key).and_then(Value::as_array_mut) {
            for it in items {
                for field in ["baseline", "diagram"] {
                    if let Some(value) = it.get_mut(field).filter(|d| d.is_object()) {
                        split_layout(value);
                    }
                }
            }
        }
    }
    if let Some(fields) = tree.as_object_mut() {
        for (key, value) in fields.iter_mut() {
            // Settings are arbitrary JSON, whose numbers are not known to come from an `f32`.
            if key != "settings" {
                shorten_floats(value);
            }
        }
    }
    let mut env = Map::new();
    env.insert("format".into(), FORMAT_MARKER.into());
    env.insert("version".into(), SCHEMA_VERSION.into());
    env.insert(
        "app".into(),
        concat!("Cardinal ", env!("CARGO_PKG_VERSION")).into(),
    );
    env.insert("project".into(), tree);
    let mut text = serde_json::to_string_pretty(&Value::Object(env))?;
    text.push('\n');
    Ok(text)
}

/// Parses file text of any supported version into a project.
pub fn read(text: &str) -> Result<Project, FormatError> {
    let header: Header = serde_json::from_str(text)?;
    if header.format.as_deref() != Some(FORMAT_MARKER) {
        return Err(FormatError::NotDiagram);
    }
    match header.version.unwrap_or(0) {
        2 | 3 => {
            let mut value: Value = serde_json::from_str(text)?;
            let mut project = value
                .get_mut("project")
                .map(Value::take)
                .ok_or_else(|| FormatError::Corrupt(tr!("core.format.missing_project").into()))?;
            let models = project.get_mut("models").and_then(Value::as_array_mut);
            for diagram in models
                .into_iter()
                .flatten()
                .filter_map(|m| m.get_mut("diagram"))
            {
                join_layout(diagram)?;
            }
            for key in ["links", "snapshots"] {
                let Some(items) = project.get_mut(key).and_then(Value::as_array_mut) else {
                    continue;
                };
                for item in items {
                    for field in ["baseline", "diagram"] {
                        if let Some(value) = item.get_mut(field).filter(|d| d.is_object()) {
                            join_layout(value)?;
                        }
                    }
                }
            }
            Ok(serde_json::from_value(project)?)
        }
        v if v > SCHEMA_VERSION => Err(FormatError::TooNew(v)),
        _ => Err(FormatError::NotDiagram),
    }
}

/// Serializes one diagram as a single-model project.
pub fn to_string(diagram: &Diagram) -> Result<String, FormatError> {
    write(&Project::single(diagram.clone()))
}

/// Reads a file and returns its first model, failing with [`FormatError::Corrupt`] when there is none.
pub fn from_str(text: &str) -> Result<Diagram, FormatError> {
    let project = read(text)?;
    project
        .models
        .into_iter()
        .next()
        .map(|m: Model| m.diagram)
        .ok_or_else(|| FormatError::Corrupt(tr!("core.format.no_models").into()))
}

/// Writes an `f32` as its shortest decimal (`100.3`) instead of the digits of its `f64` widening
/// (`100.30000305175781`); reading it back gives the same `f32`.
fn shorten_floats(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(shorten_floats),
        Value::Object(fields) => fields.values_mut().for_each(shorten_floats),
        Value::Number(number) if number.is_f64() => {
            let Some(wide) = number.as_f64() else {
                return;
            };
            let narrow = wide as f32;
            if f64::from(narrow) != wide {
                return;
            }
            let short = narrow.to_string().parse().ok();
            if let Some(short) = short.and_then(serde_json::Number::from_f64) {
                *number = short;
            }
        }
        _ => {}
    }
}

fn split_layout(value: &mut Value) {
    let Some(elems) = value.get_mut("elements").and_then(Value::as_array_mut) else {
        return;
    };
    let mut layout = Map::new();
    for element in elems.iter_mut() {
        let Some(obj) = element.as_object_mut() else {
            continue;
        };
        let Some(id) = obj.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let mut place = Map::new();
        for k in LAYOUT_KEYS {
            if let Some(v) = obj.shift_remove(k) {
                place.insert(k.into(), v);
            }
        }
        if !place.is_empty() {
            layout.insert(id.to_string(), Value::Object(place));
        }
    }
    if let Some(obj) = value.as_object_mut() {
        obj.insert("layout".into(), Value::Object(layout));
    }
}

fn join_layout(value: &mut Value) -> Result<(), FormatError> {
    let layout = match value.as_object_mut().and_then(|o| o.remove("layout")) {
        Some(Value::Object(layout)) => layout,
        Some(_) => {
            return Err(FormatError::Corrupt(
                tr!("core.format.layout_not_object").into(),
            ))
        }
        None => return Ok(()),
    };
    let mut by_id: BTreeMap<u64, Map<String, Value>> = BTreeMap::new();
    for (k, v) in layout {
        let id = k
            .parse::<u64>()
            .map_err(|_| FormatError::Corrupt(tr!("core.format.bad_layout_id", id = k)))?;
        if let Value::Object(map) = v {
            by_id.insert(id, map);
        }
    }
    if let Some(elems) = value.get_mut("elements").and_then(Value::as_array_mut) {
        for element in elems.iter_mut() {
            let Some(obj) = element.as_object_mut() else {
                continue;
            };
            let Some(id) = obj.get("id").and_then(Value::as_u64) else {
                continue;
            };
            if let Some(place) = by_id.remove(&id) {
                for (text, value) in place {
                    obj.insert(text, value);
                }
            }
        }
    }
    Ok(())
}

/// Cheap sniff of the first 256 bytes: whether they start a JSON object that carries the format marker. Used to tell native files from imports without parsing.
pub fn looks_native(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(256)];
    let marker = b"\"cardinal\"";
    head.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')
        && head.windows(marker.len()).any(|w| w == marker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DiagramKind, ElementKind, Line, LineEnd};
    use crate::project::{Comment, ModelLink};
    use crate::{Point, Rect};

    fn sample() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "School");
        let student = diagram.add(
            ElementKind::Entity,
            Rect::new(10.0, 20.0, 120.0, 56.0),
            "Student",
        );
        let enrolls = diagram.add(
            ElementKind::Relationship,
            Rect::new(200.0, 20.0, 110.0, 56.0),
            "Enrolls",
        );
        diagram.add(
            ElementKind::Line(Line {
                a: LineEnd {
                    element: Some(student),
                    arrow: false,
                    ..Default::default()
                },
                line_end: LineEnd {
                    element: Some(enrolls),
                    arrow: false,
                    ..Default::default()
                },
                points: vec![Point::new(130.0, 48.0), Point::new(200.0, 48.0)],
                ..Line::default()
            }),
            Rect::default(),
            "",
        );
        diagram
    }

    #[test]
    fn v2_round_trip_and_layout_is_separate() {
        let mut project = Project::single(sample());
        let logical = Diagram::new(DiagramKind::Logical, "School (logical)");
        let lid = project.add_model(logical.clone());
        project.links.push(ModelLink {
            from: project.models[0].id.clone(),
            to: lid.clone(),
            choices: vec![],
            trace: Default::default(),
            baseline: Some(logical),
            baseline_trace: Default::default(),
        });
        project.comments.push(Comment {
            id: 1,
            model: lid,
            element: None,
            block: None,
            author: "prof".into(),
            text: "ok".into(),
            created: String::new(),
            resolved: false,
            reply_to: None,
            at: None,
        });
        let text = write(&project).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        let first = &value["project"]["models"][0]["diagram"];
        assert!(
            first["elements"][0].get("bounds").is_none(),
            "positions must not live in elements"
        );
        assert_eq!(first["layout"]["1"]["bounds"]["x"], 10.0);
        assert!(first["layout"]["3"].get("points").is_some());
        assert_eq!(read(&text).unwrap(), project);
    }

    /// The file text without the line that names the version of the app, and with the line ends of this checkout
    /// undone.
    fn comparable(text: &str) -> String {
        text.replace('\r', "")
            .lines()
            .filter(|line| !line.trim_start().starts_with("\"app\""))
            .collect::<Vec<_>>()
            .join("\n")
    }

    const FIXTURE: &str = include_str!("../tests/fixtures/stable.cardinal");

    #[test]
    fn writing_twice_gives_the_same_bytes() {
        let project = read(FIXTURE).unwrap();
        let first = write(&project).unwrap();
        assert_eq!(first, write(&project).unwrap());
        assert_eq!(first, write(&read(&first).unwrap()).unwrap());
    }

    #[test]
    fn loading_and_saving_a_file_leaves_it_as_it_was() {
        let text = write(&read(FIXTURE).unwrap()).unwrap();
        assert_eq!(comparable(&text), comparable(FIXTURE));
    }

    #[test]
    fn numbers_and_keys_are_written_the_way_they_read() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "d");
        diagram.add(
            ElementKind::Entity,
            Rect::new(100.3, -0.1, 120.0, 56.7),
            "Student",
        );
        let text = to_string(&diagram).unwrap();
        assert!(text.contains("\"x\": 100.3,"), "{text}");
        assert!(text.contains("\"y\": -0.1,"), "{text}");
        assert!(text.contains("\"h\": 56.7\n"), "{text}");
        assert_eq!(from_str(&text).unwrap(), diagram);
        let id = text.find("\"id\": 1").unwrap();
        assert!(id < text.find("\"text\": \"Student\"").unwrap(), "{text}");
    }

    #[test]
    fn writes_the_cardinal_marker() {
        let text = to_string(&sample()).unwrap();
        assert!(text.contains("\"format\": \"cardinal\""));
        assert!(looks_native(text.as_bytes()));
        assert_eq!(from_str(&text).unwrap(), sample());
    }

    #[test]
    fn papers_round_trip_with_their_blocks_and_comments() {
        use crate::model::{Flag, Mark, Picture};
        use crate::paper::{edit, BlockKind, Cover};
        let mut project = Project::single(sample());
        let model = project.models[0].id.clone();
        let paper_id = project.add_paper("Arquitetura");
        let paper = project.paper_mut(&paper_id).unwrap();
        paper.props.aesthetic = "especime".into();
        paper.props.cover = Cover::Dark;
        let heading = paper.push(BlockKind::heading(1, "Visão geral"));
        edit::mark(paper, heading, 0..5, Mark::Set(Flag::Bold, true));
        paper.push(BlockKind::Diagram {
            model,
            width: 0.8,
            crop: Default::default(),
        });
        paper.push(BlockKind::Image {
            picture: Picture::from_bytes("image/png", b"\x89PNG\r\n\x1a\n"),
            caption: "Logo".into(),
        });
        paper.push(BlockKind::Toc);
        project.comments.push(Comment {
            id: 1,
            model: paper_id,
            element: None,
            block: Some(heading),
            author: String::new(),
            text: "revisar".into(),
            created: String::new(),
            resolved: false,
            reply_to: None,
            at: None,
        });
        let text = write(&project).unwrap();
        assert!(text.contains("\"version\": 3"));
        assert!(text.contains("\"type\": \"diagram\""));
        assert_eq!(read(&text).unwrap(), project);
    }

    #[test]
    fn round_trip_through_the_cardinal_format_keeps_a_presentation() {
        use crate::geom::Rect;
        use crate::model::{ElementId, LayerId, RichText};
        use crate::paper::BlockKind;
        use crate::presentation::{
            edit, Aspect, DiagramCrop, RevealStep, SlideDiagram, SlideLayout, Transition,
        };
        let mut project = Project::single(sample());
        let model = project.models[0].id.clone();
        let id = project.add_presentation("Emitir NF-e");
        let presentation = project.presentation_mut(&id).unwrap();
        presentation.props.aspect = Aspect::Standard;
        presentation.props.aesthetic = "especime".into();
        let slide = edit::add_slide(presentation, 0, SlideLayout::TwoColumns);
        let slide = presentation.slide_mut(slide).unwrap();
        slide.title = RichText::new("Containers");
        slide.push(BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: RichText::new("Núcleo"),
        });
        slide.diagram = Some(SlideDiagram {
            model,
            crop: DiagramCrop::Area(Rect::new(10.0, 20.0, 300.0, 200.0)),
        });
        slide.steps.push(RevealStep {
            name: "Núcleo".into(),
            layers: vec![LayerId(1)],
            elements: vec![ElementId(2)],
        });
        slide.notes = "Começar pelo núcleo.".into();
        slide.duration = 90;
        slide.transition = Some(Transition::Cut);
        edit::add_slide(presentation, 1, SlideLayout::Blank);

        let text = write(&project).unwrap();
        assert!(text.contains("\"presentations\""));
        assert_eq!(read(&text).unwrap(), project);
    }

    #[test]
    fn a_slide_written_with_only_its_id_reads_with_defaults() {
        let mut project = Project::single(sample());
        let id = project.add_presentation("Slides");
        let text = write(&project)
            .unwrap()
            .replace("\"slides\": []", "\"slides\": [ { \"id\": 1 } ]");
        let read_back = read(&text).unwrap();
        let slide = &read_back.presentation(&id).unwrap().slides[0];
        assert_eq!(
            slide,
            &crate::presentation::Slide::new(
                crate::presentation::SlideId(1),
                crate::presentation::SlideLayout::TitleText
            )
        );
    }

    #[test]
    fn version_2_files_still_open() {
        let text = write(&Project::single(sample()))
            .unwrap()
            .replace("\"version\": 3", "\"version\": 2");
        let project = read(&text).unwrap();
        assert!(project.papers.is_empty());
        assert_eq!(project.models[0].diagram, sample());
    }

    #[test]
    fn rejects_newer_and_foreign() {
        assert!(matches!(
            read(r#"{"format":"cardinal","version":99}"#),
            Err(FormatError::TooNew(99))
        ));
        assert!(matches!(
            read(r#"{"format":"x"}"#),
            Err(FormatError::NotDiagram)
        ));
    }
}
