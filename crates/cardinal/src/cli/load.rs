//! Reads the input of a command: a file on disk or standard input.

use std::io::Read;
use std::path::Path;

use cardinal_core::project::ModelId;
use cardinal_core::{format, Diagram};
use cardinal_i18n::tr;
use serde::Deserialize;

use super::output::{ErrorCode, Failure};
use crate::io;

/// One diagram of the input with the model it came from, numbered across every document in the file.
pub struct Entry {
    pub index: usize,
    pub model: ModelId,
    pub diagram: Diagram,
}

/// Opens `input` (`-` is standard input, which needs `from` to say what it holds) and lists its diagrams.
pub fn diagrams(input: &str, from: Option<&str>, json: bool) -> Result<Vec<Entry>, Failure> {
    let documents = documents(input, from, json)?;
    let models = documents
        .iter()
        .flat_map(|document| document.project().models);
    Ok(models
        .enumerate()
        .map(|(index, model)| Entry {
            index,
            model: model.id,
            diagram: model.diagram,
        })
        .collect())
}

/// Where diagram `index`, numbered across every document like [`diagrams`] does, lives: the document and its position
/// among that document's models. `counts` is the number of models of each document, in order.
pub fn locate(counts: &[usize], index: usize) -> Option<(usize, usize)> {
    let mut before = 0;
    for (document, count) in counts.iter().enumerate() {
        if index < before + count {
            return Some((document, index - before));
        }
        before += count;
    }
    None
}

/// Opens `input` like [`diagrams`] but keeps each file's project whole.
pub fn documents(
    input: &str,
    from: Option<&str>,
    json: bool,
) -> Result<Vec<crate::doc::Document>, Failure> {
    let fail = |code, message: String| Failure::new(code, message, json);
    let (bytes, name, path) = if input == "-" {
        let Some(from) = from else {
            return Err(fail(
                ErrorCode::Usage,
                tr!("cli.usage.stdin_needs_from").to_string(),
            ));
        };
        let mut bytes = Vec::new();
        std::io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|e| fail(ErrorCode::Io, tr!("cli.error.stdin", error = e)))?;
        (bytes, format!("stdin.{}", extension_of(from)), None)
    } else {
        let path = Path::new(input);
        let bytes = std::fs::read(path).map_err(|e| {
            fail(
                ErrorCode::Io,
                tr!("files.read_failed", path = path.display(), error = e),
            )
        })?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        (bytes, name, Some(path))
    };
    if let Some(version) = newer_than_supported(&bytes) {
        return Err(fail(
            ErrorCode::Format,
            tr!("core.format.too_new", version = version),
        ));
    }
    let mut next_id = 0;
    match path {
        Some(path) if path.is_dir() => io::open(path, &mut next_id),
        _ => io::open_bytes(bytes, &name, path, &mut next_id),
    }
    .map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))
}

/// The file extension a `--from` value stands for: `text` is the `.txt` format, the rest name themselves.
fn extension_of(from: &str) -> &str {
    match from {
        "text" => "txt",
        "nosql" => "json",
        "mermaid" => "mmd",
        other => other,
    }
}

/// The version of a native file when it is newer than this build reads.
fn newer_than_supported(bytes: &[u8]) -> Option<u32> {
    #[derive(Deserialize)]
    struct Header {
        version: Option<u32>,
    }
    if !format::looks_native(bytes) {
        return None;
    }
    serde_json::from_slice::<Header>(bytes)
        .ok()?
        .version
        .filter(|version| *version > format::SCHEMA_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_native_file_from_the_future_is_too_new() {
        let text = br#"{"format":"cardinal","version":99,"project":{}}"#;
        assert_eq!(newer_than_supported(text), Some(99));
    }

    #[test]
    fn a_native_file_of_the_current_version_is_not_too_new() {
        let text = format!(
            r#"{{"format":"cardinal","version":{},"project":{{}}}}"#,
            format::SCHEMA_VERSION
        );
        assert_eq!(newer_than_supported(text.as_bytes()), None);
    }

    #[test]
    fn a_file_of_another_tool_is_never_too_new() {
        assert_eq!(newer_than_supported(br#"{"version":99}"#), None);
    }

    #[test]
    fn a_diagram_number_runs_across_the_documents() {
        let counts = [2, 1, 3];
        assert_eq!(locate(&counts, 0), Some((0, 0)));
        assert_eq!(locate(&counts, 1), Some((0, 1)));
        assert_eq!(locate(&counts, 2), Some((1, 0)));
        assert_eq!(locate(&counts, 5), Some((2, 2)));
        assert_eq!(locate(&counts, 6), None);
    }

    #[test]
    fn a_document_without_models_does_not_shift_the_numbers() {
        assert_eq!(locate(&[0, 2], 0), Some((1, 0)));
        assert_eq!(locate(&[], 0), None);
    }

    #[test]
    fn stdin_without_a_source_format_is_a_usage_error() {
        let failure = diagrams("-", None, false).err().expect("usage error");
        assert_eq!(failure.code, ErrorCode::Usage);
    }
}
