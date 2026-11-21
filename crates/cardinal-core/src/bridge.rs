//! The `postMessage` protocol between a host page (the Hades panel) and the embedded web editor.
//!
//! Every message is a JSON object `{ "cardinal": 1, "type": …, … }`. Bytes (the file, an exported image) never go
//! through this module: they travel next to the JSON as a transferable `ArrayBuffer` in the `bytes` field, and the
//! browser glue reads them separately. This module only decodes what the host sends ([`parse`]) and encodes what the
//! editor answers ([`FromEditor::encode`]), so the protocol is testable without a browser.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::merge::{Conflict, ConflictKind, Place};

/// Version of the message protocol, sent in every envelope and in `ready`.
pub const PROTOCOL: u32 = 1;

/// Image formats the host can ask the editor to render.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Svg,
    Png,
}

/// A message from the host to the editor. `bytes` of `load` and `external-change` are not part of the JSON.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ToEditor {
    /// Opens the file in `bytes`; `rev` identifies that content and becomes the merge base. It replaces the open
    /// document: edits not yet saved are lost, and the editor answers with an `edits-discarded` error when there were
    /// any. Send it only when the editor is clean (after `saved`), or wait for the save first.
    Load {
        rev: String,
        #[serde(default, rename = "readOnly")]
        read_only: bool,
        /// The stored preferences, adopted like [`ToEditor::Settings`] before the file opens; absent when the host
        /// sends them separately or has none to say anything about.
        #[serde(default)]
        settings: Option<String>,
    },
    /// The preferences the host stored, as the JSON text the editor last sent in `settings-changed`; empty when the
    /// host has none yet. Only the first one of a session is adopted.
    Settings {
        settings: String,
    },
    /// Another writer changed the file: `bytes` is its current content at `rev`. A `rev` the editor is already based
    /// on (the echo of its own `save`, or a repeat) is ignored, so the host may send it without checking.
    ExternalChange {
        rev: String,
    },
    SetReadonly {
        value: bool,
    },
    /// Renders model `diagram` (the active one when absent) at `scale` (1 when absent).
    RequestExport {
        id: String,
        format: ExportFormat,
        #[serde(default)]
        diagram: Option<String>,
        #[serde(default)]
        scale: Option<f32>,
    },
    /// The last `save` was written; the file is now at `rev`.
    Saved {
        rev: String,
    },
    /// The last `save` was refused because the file is no longer at its `baseRev`. The editor holds further saves
    /// until the `external-change` for `currentRev` arrives, unless it is already based on `currentRev`, in which
    /// case it sends the save again.
    SaveRejected {
        #[serde(rename = "currentRev")]
        current_rev: String,
    },
}

/// Why a message from the host was not understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Not JSON, not an object, or a known `type` with missing or mistyped fields.
    Malformed(String),
    /// The envelope does not carry `"cardinal": 1`: not for this editor, or a protocol this build does not speak.
    Protocol,
    /// A `type` this build does not know.
    UnknownType(String),
}

/// Decodes a message of the host. The `bytes` field, when present, is ignored here.
pub fn parse(json: &str) -> Result<ToEditor, ParseError> {
    let value: Value =
        serde_json::from_str(json).map_err(|error| ParseError::Malformed(error.to_string()))?;
    let Some(object) = value.as_object() else {
        return Err(ParseError::Malformed("not an object".into()));
    };
    if object.get("cardinal").and_then(Value::as_u64) != Some(u64::from(PROTOCOL)) {
        return Err(ParseError::Protocol);
    }
    let kind = object.get("type").and_then(Value::as_str).unwrap_or("");
    serde_json::from_value(value.clone()).map_err(|error| {
        let known = [
            "load",
            "settings",
            "external-change",
            "set-readonly",
            "request-export",
            "saved",
            "save-rejected",
        ];
        if known.contains(&kind) {
            ParseError::Malformed(error.to_string())
        } else {
            ParseError::UnknownType(kind.to_string())
        }
    })
}

/// One conflict the editor settled in favor of the user, as the host shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConflictNotice {
    /// `both-changed`, `deleted-vs-changed` or `dangling-reference`.
    pub kind: &'static str,
    /// The element in conflict; absent for conflicts on the project, a model or a list item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
}

/// Lists `conflicts` the way `merge-notice` reports them.
pub fn conflict_notices(conflicts: &[Conflict]) -> Vec<ConflictNotice> {
    conflicts
        .iter()
        .map(|conflict| ConflictNotice {
            kind: match conflict.kind {
                ConflictKind::BothChanged => "both-changed",
                ConflictKind::DeletedVsChanged => "deleted-vs-changed",
                ConflictKind::DanglingReference => "dangling-reference",
            },
            id: match conflict.place {
                Place::Element(id) => Some(id.0),
                _ => None,
            },
        })
        .collect()
}

/// A message from the editor to the host. `bytes` of `save` and `export-result` are not part of the JSON.
#[derive(Clone, Debug, PartialEq)]
pub enum FromEditor {
    /// The editor started; `format` is the highest file format version it reads.
    Ready {
        app: String,
        format: u32,
    },
    /// There is an edit that was not saved.
    Dirty,
    /// Asks the host to write the file whose `bytes` come with it; `base_rev` is the revision the editor knows.
    Save {
        base_rev: String,
    },
    /// Answer to `request-export`: the image in `bytes`, or `error`.
    ExportResult {
        id: String,
        format: ExportFormat,
        error: Option<String>,
    },
    /// Conflicts of a merge that were decided in favor of the user.
    MergeNotice {
        conflicts: Vec<ConflictNotice>,
    },
    /// A preference changed: `settings` is the complete JSON text, for the host to keep as is.
    SettingsChanged {
        settings: String,
    },
    Error {
        code: String,
        message: String,
    },
}

impl FromEditor {
    /// The JSON envelope of the message, without its bytes.
    pub fn encode(&self) -> String {
        let mut value = match self {
            Self::Ready { app, format } => {
                json!({ "type": "ready", "protocol": PROTOCOL, "app": app, "format": format })
            }
            Self::Dirty => json!({ "type": "dirty" }),
            Self::Save { base_rev } => json!({ "type": "save", "baseRev": base_rev }),
            Self::ExportResult { id, format, error } => {
                let mut value = json!({ "type": "export-result", "id": id, "format": format });
                if let (Some(error), Some(object)) = (error, value.as_object_mut()) {
                    object.insert("error".into(), error.clone().into());
                }
                value
            }
            Self::MergeNotice { conflicts } => {
                json!({ "type": "merge-notice", "conflicts": conflicts })
            }
            Self::SettingsChanged { settings } => {
                json!({ "type": "settings-changed", "settings": settings })
            }
            Self::Error { code, message } => {
                json!({ "type": "error", "code": code, "message": message })
            }
        };
        if let Some(object) = value.as_object_mut() {
            object.insert("cardinal".into(), PROTOCOL.into());
        }
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ElementId;

    fn encoded(message: &FromEditor) -> Value {
        serde_json::from_str(&message.encode()).unwrap()
    }

    #[test]
    fn load_reads_rev_and_read_only() {
        let message =
            parse(r#"{"cardinal":1,"type":"load","rev":"a1","readOnly":true,"bytes":{}}"#);
        assert_eq!(
            message,
            Ok(ToEditor::Load {
                rev: "a1".into(),
                read_only: true,
                settings: None
            })
        );
    }

    #[test]
    fn load_is_editable_unless_told_otherwise() {
        let message = parse(r#"{"cardinal":1,"type":"load","rev":"a1"}"#);
        assert_eq!(
            message,
            Ok(ToEditor::Load {
                rev: "a1".into(),
                read_only: false,
                settings: None
            })
        );
    }

    #[test]
    fn load_can_carry_the_stored_settings() {
        let message =
            parse(r#"{"cardinal":1,"type":"load","rev":"a1","settings":"{\"onboarded\":true}"}"#);
        assert_eq!(
            message,
            Ok(ToEditor::Load {
                rev: "a1".into(),
                read_only: false,
                settings: Some(r#"{"onboarded":true}"#.into())
            })
        );
    }

    #[test]
    fn settings_message_may_be_empty() {
        assert_eq!(
            parse(r#"{"cardinal":1,"type":"settings","settings":""}"#),
            Ok(ToEditor::Settings {
                settings: String::new()
            })
        );
        assert!(matches!(
            parse(r#"{"cardinal":1,"type":"settings"}"#),
            Err(ParseError::Malformed(_))
        ));
    }

    #[test]
    fn settings_changed_carries_the_json_text_whole() {
        assert_eq!(
            encoded(&FromEditor::SettingsChanged {
                settings: r#"{"dark":true}"#.into()
            }),
            json!({ "cardinal": 1, "type": "settings-changed", "settings": r#"{"dark":true}"# })
        );
    }

    #[test]
    fn every_host_message_parses() {
        let cases = [
            (
                r#"{"cardinal":1,"type":"external-change","rev":"b2"}"#,
                ToEditor::ExternalChange { rev: "b2".into() },
            ),
            (
                r#"{"cardinal":1,"type":"set-readonly","value":true}"#,
                ToEditor::SetReadonly { value: true },
            ),
            (
                r#"{"cardinal":1,"type":"request-export","id":"x","format":"png","diagram":"m1","scale":2}"#,
                ToEditor::RequestExport {
                    id: "x".into(),
                    format: ExportFormat::Png,
                    diagram: Some("m1".into()),
                    scale: Some(2.0),
                },
            ),
            (
                r#"{"cardinal":1,"type":"request-export","id":"y","format":"svg"}"#,
                ToEditor::RequestExport {
                    id: "y".into(),
                    format: ExportFormat::Svg,
                    diagram: None,
                    scale: None,
                },
            ),
            (
                r#"{"cardinal":1,"type":"saved","rev":"c3"}"#,
                ToEditor::Saved { rev: "c3".into() },
            ),
            (
                r#"{"cardinal":1,"type":"save-rejected","currentRev":"d4"}"#,
                ToEditor::SaveRejected {
                    current_rev: "d4".into(),
                },
            ),
        ];
        for (json, expected) in cases {
            assert_eq!(parse(json), Ok(expected), "{json}");
        }
    }

    #[test]
    fn a_message_without_the_envelope_is_refused() {
        assert_eq!(
            parse(r#"{"type":"saved","rev":"c3"}"#),
            Err(ParseError::Protocol)
        );
        assert_eq!(
            parse(r#"{"cardinal":2,"type":"saved","rev":"c3"}"#),
            Err(ParseError::Protocol)
        );
    }

    #[test]
    fn unknown_types_and_broken_fields_are_told_apart() {
        assert_eq!(
            parse(r#"{"cardinal":1,"type":"explode"}"#),
            Err(ParseError::UnknownType("explode".into()))
        );
        assert!(matches!(
            parse(r#"{"cardinal":1,"type":"saved"}"#),
            Err(ParseError::Malformed(_))
        ));
        assert!(matches!(parse("[]"), Err(ParseError::Malformed(_))));
        assert!(matches!(parse("not json"), Err(ParseError::Malformed(_))));
    }

    #[test]
    fn ready_announces_protocol_app_and_format() {
        let value = encoded(&FromEditor::Ready {
            app: "cardinal 0.1".into(),
            format: 2,
        });
        assert_eq!(
            value,
            json!({ "cardinal": 1, "type": "ready", "protocol": 1, "app": "cardinal 0.1", "format": 2 })
        );
    }

    #[test]
    fn save_and_dirty_carry_the_envelope() {
        assert_eq!(
            encoded(&FromEditor::Dirty),
            json!({ "cardinal": 1, "type": "dirty" })
        );
        assert_eq!(
            encoded(&FromEditor::Save {
                base_rev: "a1".into()
            }),
            json!({ "cardinal": 1, "type": "save", "baseRev": "a1" })
        );
    }

    #[test]
    fn export_result_carries_the_error_only_when_there_is_one() {
        let ok = encoded(&FromEditor::ExportResult {
            id: "x".into(),
            format: ExportFormat::Svg,
            error: None,
        });
        assert_eq!(
            ok,
            json!({ "cardinal": 1, "type": "export-result", "id": "x", "format": "svg" })
        );
        let failed = encoded(&FromEditor::ExportResult {
            id: "x".into(),
            format: ExportFormat::Png,
            error: Some("too large".into()),
        });
        assert_eq!(failed["error"], "too large");
    }

    #[test]
    fn conflicts_become_notices_with_the_element_id() {
        let conflicts = [
            Conflict {
                model: None,
                place: Place::Element(ElementId(7)),
                kind: ConflictKind::DeletedVsChanged,
                fields: vec!["*".into()],
            },
            Conflict {
                model: None,
                place: Place::Project,
                kind: ConflictKind::BothChanged,
                fields: vec!["name".into()],
            },
        ];
        let notices = conflict_notices(&conflicts);
        assert_eq!(
            encoded(&FromEditor::MergeNotice { conflicts: notices }),
            json!({
                "cardinal": 1,
                "type": "merge-notice",
                "conflicts": [{ "kind": "deleted-vs-changed", "id": 7 }, { "kind": "both-changed" }]
            })
        );
    }
}
