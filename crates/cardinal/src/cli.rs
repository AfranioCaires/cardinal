//! The command line: headless commands that run before the window opens.
//!
//! [`run`] parses the arguments and runs the command it finds, or returns `None` so the GUI starts. Every command
//! writes its result to stdout (as JSON with `--json`) and its human message to stderr. Exit codes: 0 ok, 1 input,
//! I/O or parse error, 2 incorrect usage, 3 file format newer than supported.

mod args;
mod convert;
mod describe;
mod load;
mod output;

use std::path::Path;

use cardinal_core::Diagram;
use serde_json::json;

use crate::{io, render};
use args::{Command, ExportFormat, Parsed};
use output::{ErrorCode, Failure, Output};

/// Version of the bridge between Cardinal and the programs that drive it.
const PROTOCOL: u32 = 1;

/// Handles a headless command line.
///
/// Returns `Some(exit_code)` after running a command, or `None` when `args` is not a command and the GUI should
/// start.
pub fn run(args: &[String]) -> Option<i32> {
    cardinal_i18n::set_language(cardinal_i18n::system_language());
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
        } => convert::run(&input, from.as_deref(), &output, arrange, json),
        Command::Export {
            format,
            input,
            output,
            arrange,
        } => export(format, &input, &output, arrange)
            .map(|()| Output {
                text: String::new(),
                json: json!({ "output": output }),
            })
            .map_err(|error| Failure::new(ErrorCode::Io, format!("{error:#}"), json)),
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

fn first_diagram(path: &str) -> anyhow::Result<Diagram> {
    if path.ends_with(".mmd") {
        let text = std::fs::read_to_string(path)?;
        return cardinal_interop::parse_mermaid(&text).map_err(|errs| {
            let all: Vec<String> = errs.iter().map(ToString::to_string).collect();
            anyhow::anyhow!("{path}: {}", all.join("; "))
        });
    }
    if path.ends_with(".json") {
        let text = std::fs::read_to_string(path)?;
        let stem = Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut diagram = cardinal_interop::nosql::diagram_from_json(&text, &stem)
            .map_err(|e| anyhow::anyhow!("{path}: {e}"))?;
        cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
        return Ok(diagram);
    }
    let mut next = 0;
    let docs = io::open(Path::new(path), &mut next)?;
    let doc = docs
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("{}", cardinal_i18n::tr!("files.empty", path = path)))?;
    Ok(doc.diagram)
}

fn export(format: ExportFormat, input: &str, output: &str, arrange: bool) -> anyhow::Result<()> {
    let mut diagram = first_diagram(input)?;
    if arrange {
        cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
    }
    match format {
        ExportFormat::Png => std::fs::write(
            output,
            render::export::png_with(&diagram, &Default::default(), 2.0)?,
        )?,
        ExportFormat::Pdf => std::fs::write(output, render::pdf::pdf(&diagram))?,
        ExportFormat::Svg => std::fs::write(
            output,
            render::export::svg_with(&diagram, &Default::default()),
        )?,
    }
    Ok(())
}
