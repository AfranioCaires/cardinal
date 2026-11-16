//! Headless export from the command line.
//!
//! `cardinal --png|--svg|--pdf <input> <output> [--arrange]` renders the first
//! diagram of a file without opening a window. The input is any file [`io::open`]
//! reads or a Mermaid `.mmd` file. `--arrange` (also spelled
//! `--organizar`) runs the automatic layout first.

use std::path::Path;

use cardinal_core::Diagram;

use crate::{io, render};

/// Handles a headless command line.
///
/// Returns `Some(exit_code)` after performing an export (0 on success, 1 on
/// failure, with the error printed to stderr), or `None` when `args` is not an
/// export request and the GUI should start.
pub fn run(args: &[String]) -> Option<i32> {
    cardinal_i18n::set_language(cardinal_i18n::system_language());
    let is_flag = |a: &String| a == "--arrange" || a == "--organizar";
    let arrange = args.iter().any(is_flag);
    let args: Vec<String> = args.iter().filter(|a| !is_flag(a)).cloned().collect();
    let code = match args.get(1).map(String::as_str)? {
        "--png" | "--svg" | "--pdf" if args.len() == 4 => {
            report(export(&args[1], &args[2], &args[3], arrange))
        }
        _ => return None,
    };
    Some(code)
}

fn report(res: anyhow::Result<()>) -> i32 {
    match res {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error:#}");
            1
        }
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

fn export(kind: &str, input: &str, output: &str, arrange: bool) -> anyhow::Result<()> {
    let mut diagram = first_diagram(input)?;
    if arrange {
        cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
    }
    match kind {
        "--png" => std::fs::write(
            output,
            render::export::png_with(&diagram, &Default::default(), 2.0)?,
        )?,
        "--pdf" => std::fs::write(output, render::pdf::pdf(&diagram))?,
        _ => std::fs::write(
            output,
            render::export::svg_with(&diagram, &Default::default()),
        )?,
    }
    Ok(())
}
