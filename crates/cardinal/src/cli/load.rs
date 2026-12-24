//! Reads the input of a command: a file on disk or standard input.

use std::io::Read;
use std::path::Path;

use cardinal_core::project::ModelId;
use cardinal_core::{format, Diagram};
use cardinal_i18n::tr;
use serde::Deserialize;

use super::output::{ErrorCode, Failure};
use crate::io;

/// The largest input a command reads, from a file or from standard input.
pub const MAX_INPUT_BYTES: u64 = 256 * 1024 * 1024;

/// One diagram of the input with the model it came from, numbered across every document in the file.
pub struct Entry {
    pub index: usize,
    pub model: ModelId,
    pub diagram: Diagram,
    /// The own icons of the project the diagram belongs to, which its `custom/<name>` icons are drawn from.
    pub icons: Vec<cardinal_core::project::CustomIcon>,
}

/// Opens `input` (`-` is standard input, which needs `from` to say what it holds) and lists its diagrams.
pub fn diagrams(input: &str, from: Option<&str>, json: bool) -> Result<Vec<Entry>, Failure> {
    let documents = documents(input, from, json)?;
    let models = documents.iter().flat_map(|document| {
        let project = document.project();
        let icons = project.icons;
        project
            .models
            .into_iter()
            .map(move |model| (model, icons.clone()))
    });
    Ok(models
        .enumerate()
        .map(|(index, (model, icons))| Entry {
            index,
            model: model.id,
            diagram: model.diagram,
            icons,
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
    let mut next_id = 0;
    if input != "-" && Path::new(input).is_dir() {
        return io::open(Path::new(input), &mut next_id)
            .map_err(|e| fail(ErrorCode::Io, format!("{e:#}")));
    }
    let from = from.filter(|from| *from != "auto");
    let (bytes, name, path) = if input == "-" {
        let Some(from) = from else {
            return Err(fail(
                ErrorCode::Usage,
                tr!("cli.usage.stdin_needs_from").to_string(),
            ));
        };
        let bytes = read_input(input)
            .map_err(|e| fail(ErrorCode::Io, tr!("cli.error.stdin", error = e)))?;
        (bytes, format!("stdin.{}", extension_of(from)), None)
    } else {
        let path = Path::new(input);
        let bytes = read_input(input).map_err(|e| {
            fail(
                ErrorCode::Io,
                tr!("files.read_failed", path = path.display(), error = e),
            )
        })?;
        let name = match from {
            Some(from) => {
                let stem = path
                    .file_stem()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!("{stem}.{}", extension_of(from))
            }
            None => path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        (bytes, name, Some(path))
    };
    if let Some(version) = newer_than_supported(&bytes) {
        return Err(fail(
            ErrorCode::Format,
            tr!("core.format.too_new", version = version),
        ));
    }
    io::open_bytes(bytes, &name, path, &mut next_id)
        .map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))
}

/// Reads the whole of `input` (`-` is standard input), refusing more than [`MAX_INPUT_BYTES`] so a file that never
/// ends, such as `/dev/zero`, cannot exhaust memory.
pub fn read_input(input: &str) -> std::io::Result<Vec<u8>> {
    if input == "-" {
        read_capped(std::io::stdin().lock(), MAX_INPUT_BYTES)
    } else {
        read_capped(std::fs::File::open(input)?, MAX_INPUT_BYTES)
    }
}

fn read_capped(reader: impl Read, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            tr!("cli.error.too_large", mib = limit / (1024 * 1024)),
        ));
    }
    Ok(bytes)
}

/// `from`, or `cardinal` when the input is standard input: the commands that edit or draw a native file read that by
/// default.
pub fn native_stdin<'a>(input: &str, from: Option<&'a str>) -> Option<&'a str> {
    from.or((input == "-").then_some("cardinal"))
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
    use cardinal_core::project::Project;
    use cardinal_core::DiagramKind;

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
    fn an_input_over_the_limit_is_refused_instead_of_read() {
        let endless = std::io::repeat(0);
        assert!(read_capped(endless, 1024).is_err());
        assert_eq!(
            read_capped(&[1u8; 1024][..], 1024).expect("fits").len(),
            1024
        );
    }

    #[test]
    fn a_folder_goes_to_the_folder_reader_instead_of_failing_as_a_file() {
        let dir = std::env::temp_dir().join("cardinal-load-folder-test");
        std::fs::create_dir_all(&dir).expect("create");
        std::fs::write(dir.join("EntityStore"), b"not an astah store").expect("write");
        let failure = documents(&dir.to_string_lossy(), None, false).err();
        std::fs::remove_dir_all(&dir).ok();
        let message = failure.map(|f| f.message).unwrap_or_default();
        assert!(!message.contains("Is a directory"), "{message}");
    }

    #[test]
    fn from_names_the_format_of_a_file_whatever_its_extension() {
        let path = std::env::temp_dir().join("cardinal-load-from-test.dat");
        let project = Project::single(Diagram::new(DiagramKind::Conceptual, "d"));
        std::fs::write(&path, format::write(&project).expect("writes")).expect("write");
        let opened = documents(&path.to_string_lossy(), Some("cardinal"), false);
        std::fs::remove_file(&path).ok();
        let documents = opened.expect("opens as a native file");
        assert_eq!(documents[0].project().models.len(), 1);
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
