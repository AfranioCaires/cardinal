//! The command line: headless commands that run before the window opens.
//!
//! [`run`] parses the arguments and runs the command it finds, or returns `None` so the GUI starts. Every command
//! writes its result to stdout (as JSON with `--json`) and its human message to stderr. Exit codes: 0 ok, 1 input,
//! I/O or parse error or merge conflicts, 2 incorrect usage, 3 file format newer than supported.

mod apply;
mod args;
mod convert;
mod describe;
mod git;
mod load;
mod output;

use std::io::Write;
use std::path::Path;

use cardinal_core::Diagram;
use serde_json::json;

use crate::render;
use args::{Command, ExportFormat, Parsed};
use output::{ErrorCode, Failure, Output};

/// Version of the bridge between Cardinal and the programs that drive it.
const PROTOCOL: u32 = 1;

/// Handles a headless command line.
///
/// Returns `Some(exit_code)` after running a command, or `None` when `args` is not a command and the GUI should
/// start.
pub fn run(args: &[String]) -> Option<i32> {
    crate::ui::set_language(cardinal_i18n::system_language());
    let (command, json) = match args::parse(args.get(1..).unwrap_or_default()) {
        Ok(Parsed::Gui) => return None,
        Ok(Parsed::Run { command, json }) => (command, json),
        Err(error) => {
            return Some(Failure::new(ErrorCode::Usage, error.message, error.json).report())
        }
    };
    Some(output::finish(execute(command, json), json))
}

fn execute(command: Command, json: bool) -> Result<Output, Failure> {
    match command {
        Command::Version => Ok(version()),
        Command::Check => Ok(Output {
            text: "ok".into(),
            json: json!({ "ok": true }),
        }),
        Command::ImportRepo { folder, output } => convert::import_repo(&folder, &output, json),
        Command::Describe {
            input,
            from,
            diagram,
        } => describe::run(&input, from.as_deref(), diagram, json),
        Command::Convert {
            input,
            from,
            output,
            arrange,
            to,
            rows,
            diagram,
        } => {
            let code = to.map(|to| convert::Code { to, rows, diagram });
            convert::run(&input, from.as_deref(), &output, arrange, code, json)
        }
        Command::Apply {
            input,
            from,
            text,
            output,
            diagram,
        } => apply::run(&input, from.as_deref(), &text, &output, diagram, json),
        Command::Export {
            format,
            input,
            from,
            output,
            diagram,
            arrange,
        } => export(
            format,
            &input,
            from.as_deref(),
            &output,
            diagram,
            arrange,
            json,
        ),
        Command::MergeDriver {
            base,
            ours,
            theirs,
            output,
        } => git::merge_driver(&base, &ours, &theirs, output.as_deref(), json),
        Command::Diff {
            old,
            new,
            format,
            output,
            diagram,
        } => git::diff(&old, &new, format, output.as_deref(), diagram, json),
        Command::Textconv { input } => git::textconv(&input, json),
        Command::GitSetup { write } => git::git_setup(write, json),
    }
}

fn version() -> Output {
    let version = env!("CARGO_PKG_VERSION");
    let format = cardinal_core::format::SCHEMA_VERSION;
    Output {
        text: format!("cardinal {version} (format {format})"),
        json: json!({ "name": "cardinal", "version": version, "format": format, "protocol": PROTOCOL }),
    }
}

/// The diagram `export` draws, `diagram` of the input or the first one, and the own icons of its project.
///
/// A Mermaid or JSON-sample file read by its extension (in any case) still goes through its importer, and holds one
/// diagram.
fn exported_diagram(
    input: &str,
    from: Option<&str>,
    diagram: Option<usize>,
    json: bool,
) -> Result<(Diagram, Vec<cardinal_core::project::CustomIcon>), Failure> {
    let no_diagram = |index, count| {
        Failure::new(
            ErrorCode::Io,
            cardinal_i18n::tr!("cli.error.no_diagram", index = index, count = count),
            json,
        )
    };
    let sample = from.is_none().then(|| sample_extension(input)).flatten();
    if let Some(extension) = sample {
        let index = diagram.unwrap_or(0);
        if index != 0 {
            return Err(no_diagram(index, 1));
        }
        return sample_diagram(input, extension)
            .map(|diagram| (diagram, Vec::new()))
            .map_err(|error| Failure::new(ErrorCode::Io, format!("{error:#}"), json));
    }
    let entries = load::diagrams(input, load::native_stdin(input, from), json)?;
    let index = diagram.unwrap_or(0);
    let count = entries.len();
    entries
        .into_iter()
        .find(|entry| entry.index == index)
        .map(|entry| (entry.diagram, entry.icons))
        .ok_or_else(|| no_diagram(index, count))
}

/// `mmd` or `json` when the input's extension, in any case, says it is a Mermaid or a JSON-sample file.
fn sample_extension(input: &str) -> Option<&'static str> {
    let extension = Path::new(input).extension()?.to_str()?;
    if extension.eq_ignore_ascii_case("mmd") {
        Some("mmd")
    } else if extension.eq_ignore_ascii_case("json") {
        Some("json")
    } else {
        None
    }
}

fn sample_diagram(path: &str, extension: &str) -> anyhow::Result<Diagram> {
    let bytes = load::read_input(path)?;
    let text = String::from_utf8(bytes)?;
    if extension == "mmd" {
        return cardinal_interop::parse_mermaid(&text).map_err(|errs| {
            let all: Vec<String> = errs.iter().map(ToString::to_string).collect();
            anyhow::anyhow!("{path}: {}", all.join("; "))
        });
    }
    let stem = Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut diagram = cardinal_interop::nosql::diagram_from_json(&text, &stem)
        .map_err(|e| anyhow::anyhow!("{path}: {e}"))?;
    cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
    Ok(diagram)
}

fn export(
    format: ExportFormat,
    input: &str,
    from: Option<&str>,
    output: &str,
    diagram: Option<usize>,
    arrange: bool,
    json: bool,
) -> Result<Output, Failure> {
    let fail = |message: String| Failure::new(ErrorCode::Io, message, json);
    if output == "-" && json {
        return Err(Failure::new(
            ErrorCode::Usage,
            cardinal_i18n::tr!("cli.usage.convert_json_stdout"),
            json,
        ));
    }
    let (mut diagram, icons) = exported_diagram(input, from, diagram, json)?;
    render::services::use_project_icons(0, 0, &icons);
    if arrange {
        cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
    }
    let bytes = match format {
        ExportFormat::Png => render::export::png_with(&diagram, &Default::default(), 2.0)
            .map_err(|e| fail(format!("{e:#}")))?,
        ExportFormat::Pdf => render::pdf::pdf(&diagram),
        ExportFormat::Svg => render::export::svg_with(&diagram, &Default::default()).into_bytes(),
    };
    if output == "-" {
        std::io::stdout()
            .write_all(&bytes)
            .map_err(|e| fail(e.to_string()))?;
    } else {
        cardinal_core::atomic::write_atomic(std::path::Path::new(output), &bytes).map_err(|e| {
            fail(cardinal_i18n::tr!(
                "files.write_failed",
                path = output,
                error = e
            ))
        })?;
    }
    Ok(Output {
        text: String::new(),
        json: json!({ "output": output }),
    })
}
