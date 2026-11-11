//! The `.cardinal` file format.
//!
//! A file is a pretty-printed JSON envelope `{ format, version, app, project }`.
//! [`write`] and [`read`] convert between it and [`Project`]. Positions are kept out of
//! the elements and stored in a per-diagram `layout` map keyed by element id (`bounds`
//! and `points` only), so moving things around yields small, separate diffs in version
//! control. Version 1 files hold a single `diagram` and read as a one-model project;
//! versions above [`SCHEMA_VERSION`] are refused with [`FormatError::TooNew`]. The marker
//! `"brmodelo"` is still accepted on read because files written before the rename use it.

use cardinal_i18n::tr;
use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value};
use thiserror::Error;

use crate::model::Diagram;
use crate::project::{Model, Project};

/// File extension written by the app, without the dot.
pub const EXTENSION: &str = "cardinal";
/// Extension of files written before the rename; still opened.
pub const PREVIOUS_EXTENSION: &str = "brm4";
/// Value of the envelope's `format` field.
pub const FORMAT_MARKER: &str = "cardinal";
const LEGACY_FORMAT_MARKER: &str = "brmodelo";
/// Envelope version this build writes and the newest it reads.
pub const SCHEMA_VERSION: u32 = 2;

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

#[derive(Deserialize)]
struct EnvelopeV1 {
    diagram: Diagram,
}

const LAYOUT_KEYS: [&str; 2] = ["bounds", "points"];

/// Serializes a project to the file text, ending with a newline.
pub fn write(p: &Project) -> Result<String, FormatError> {
    let mut project = serde_json::to_value(p)?;
    if let Some(models) = project.get_mut("models").and_then(Value::as_array_mut) {
        for m in models {
            if let Some(d) = m.get_mut("diagram") {
                split_layout(d);
            }
        }
    }
    for key in ["links", "snapshots"] {
        if let Some(items) = project.get_mut(key).and_then(Value::as_array_mut) {
            for it in items {
                for field in ["baseline", "diagram"] {
                    if let Some(d) = it.get_mut(field).filter(|d| d.is_object()) {
                        split_layout(d);
                    }
                }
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
    env.insert("project".into(), project);
    let mut s = serde_json::to_string_pretty(&Value::Object(env))?;
    s.push('\n');
    Ok(s)
}

/// Parses file text of any supported version into a project.
pub fn read(s: &str) -> Result<Project, FormatError> {
    let h: Header = serde_json::from_str(s)?;
    let known = matches!(
        h.format.as_deref(),
        Some(FORMAT_MARKER | LEGACY_FORMAT_MARKER)
    );
    if !known {
        return Err(FormatError::NotDiagram);
    }
    match h.version.unwrap_or(1) {
        0 | 1 => {
            let env: EnvelopeV1 = serde_json::from_str(s)?;
            Ok(Project::single(env.diagram))
        }
        2 => {
            let mut v: Value = serde_json::from_str(s)?;
            let mut project = v
                .get_mut("project")
                .map(Value::take)
                .ok_or_else(|| FormatError::Corrupt(tr!("core.format.missing_project").into()))?;
            if let Some(models) = project.get_mut("models").and_then(Value::as_array_mut) {
                for m in models {
                    if let Some(d) = m.get_mut("diagram") {
                        join_layout(d)?;
                    }
                }
            }
            for key in ["links", "snapshots"] {
                if let Some(items) = project.get_mut(key).and_then(Value::as_array_mut) {
                    for it in items {
                        for field in ["baseline", "diagram"] {
                            if let Some(d) = it.get_mut(field).filter(|d| d.is_object()) {
                                join_layout(d)?;
                            }
                        }
                    }
                }
            }
            Ok(serde_json::from_value(project)?)
        }
        v => Err(FormatError::TooNew(v)),
    }
}

/// Serializes one diagram as a single-model project.
pub fn to_string(diagram: &Diagram) -> Result<String, FormatError> {
    write(&Project::single(diagram.clone()))
}

/// Reads a file and returns its first model, failing with [`FormatError::Corrupt`] when there is none.
pub fn from_str(s: &str) -> Result<Diagram, FormatError> {
    let p = read(s)?;
    p.models
        .into_iter()
        .next()
        .map(|m: Model| m.diagram)
        .ok_or_else(|| FormatError::Corrupt(tr!("core.format.no_models").into()))
}

fn split_layout(d: &mut Value) {
    let Some(elems) = d.get_mut("elements").and_then(Value::as_array_mut) else {
        return;
    };
    let mut layout = Map::new();
    for e in elems.iter_mut() {
        let Some(obj) = e.as_object_mut() else {
            continue;
        };
        let Some(id) = obj.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let mut place = Map::new();
        for k in LAYOUT_KEYS {
            if let Some(v) = obj.remove(k) {
                place.insert(k.into(), v);
            }
        }
        if !place.is_empty() {
            layout.insert(id.to_string(), Value::Object(place));
        }
    }
    if let Some(obj) = d.as_object_mut() {
        obj.insert("layout".into(), Value::Object(layout));
    }
}

fn join_layout(d: &mut Value) -> Result<(), FormatError> {
    let layout = match d.as_object_mut().and_then(|o| o.remove("layout")) {
        Some(Value::Object(m)) => m,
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
        if let Value::Object(m) = v {
            by_id.insert(id, m);
        }
    }
    if let Some(elems) = d.get_mut("elements").and_then(Value::as_array_mut) {
        for e in elems.iter_mut() {
            let Some(obj) = e.as_object_mut() else {
                continue;
            };
            let Some(id) = obj.get("id").and_then(Value::as_u64) else {
                continue;
            };
            if let Some(place) = by_id.remove(&id) {
                for (k, v) in place {
                    obj.insert(k, v);
                }
            }
        }
    }
    Ok(())
}

/// Cheap sniff of the first 256 bytes: whether they start a JSON object that carries one of the format markers. Used to tell native files from legacy ones without parsing.
pub fn looks_native(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(256)];
    const MARKERS: [&[u8]; 2] = [b"\"cardinal\"", b"\"brmodelo\""];
    head.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')
        && MARKERS
            .iter()
            .any(|m| head.windows(m.len()).any(|w| w == *m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DiagramKind, ElementKind, Line, LineEnd};
    use crate::project::{Comment, ModelLink};
    use crate::{Point, Rect};

    fn sample() -> Diagram {
        let mut d = Diagram::new(DiagramKind::Conceptual, "School");
        let a = d.add(
            ElementKind::Entity,
            Rect::new(10.0, 20.0, 120.0, 56.0),
            "Student",
        );
        let b = d.add(
            ElementKind::Relationship,
            Rect::new(200.0, 20.0, 110.0, 56.0),
            "Enrolls",
        );
        d.add(
            ElementKind::Line(Line {
                a: LineEnd {
                    element: Some(a),
                    arrow: false,
                    ..Default::default()
                },
                b: LineEnd {
                    element: Some(b),
                    arrow: false,
                    ..Default::default()
                },
                points: vec![Point::new(130.0, 48.0), Point::new(200.0, 48.0)],
                ..Line::default()
            }),
            Rect::default(),
            "",
        );
        d
    }

    #[test]
    fn v2_round_trip_and_layout_is_separate() {
        let mut p = Project::single(sample());
        let logical = Diagram::new(DiagramKind::Logical, "School (logical)");
        let lid = p.add_model(logical.clone());
        p.links.push(ModelLink {
            from: p.models[0].id.clone(),
            to: lid.clone(),
            choices: vec![],
            trace: Default::default(),
            baseline: Some(logical),
            baseline_trace: Default::default(),
        });
        p.comments.push(Comment {
            id: 1,
            model: lid,
            element: None,
            author: "prof".into(),
            text: "ok".into(),
            created: String::new(),
            resolved: false,
            reply_to: None,
            at: None,
        });
        let s = write(&p).unwrap();
        let v: Value = serde_json::from_str(&s).unwrap();
        let first = &v["project"]["models"][0]["diagram"];
        assert!(
            first["elements"][0].get("bounds").is_none(),
            "positions must not live in elements"
        );
        assert_eq!(first["layout"]["1"]["bounds"]["x"], 10.0);
        assert!(first["layout"]["3"].get("points").is_some());
        assert_eq!(read(&s).unwrap(), p);
    }

    #[test]
    fn writes_the_cardinal_marker_and_still_reads_the_old_one() {
        let s = to_string(&sample()).unwrap();
        assert!(s.contains("\"format\": \"cardinal\""));
        assert!(looks_native(s.as_bytes()));
        let old = s.replace("\"cardinal\"", "\"brmodelo\"");
        assert!(looks_native(old.as_bytes()));
        assert_eq!(from_str(&old).unwrap(), sample());
    }

    #[test]
    fn reads_v1() {
        let d = sample();
        let v1 =
            serde_json::json!({ "format": "brmodelo", "version": 1, "app": "x", "diagram": d });
        let p = read(&v1.to_string()).unwrap();
        assert_eq!(p.models.len(), 1);
        assert_eq!(p.models[0].diagram, d);
    }

    #[test]
    fn rejects_newer_and_foreign() {
        assert!(matches!(
            read(r#"{"format":"brmodelo","version":99}"#),
            Err(FormatError::TooNew(99))
        ));
        assert!(matches!(
            read(r#"{"format":"x"}"#),
            Err(FormatError::NotDiagram)
        ));
    }
}
