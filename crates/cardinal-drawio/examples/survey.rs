use std::path::PathBuf;
use std::process::ExitCode;

use cardinal_core::ElementKind;

/// Reads every `.drawio` file in a folder, round-trips it through the writer and prints
/// per-file counts. The folder comes from the first argument or `DRAWIO_SAMPLES`.
fn main() -> ExitCode {
    let Some(dir) = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("DRAWIO_SAMPLES").ok())
        .map(PathBuf::from)
    else {
        eprintln!("usage: survey <folder> (or set DRAWIO_SAMPLES)");
        return ExitCode::FAILURE;
    };
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "drawio" || x == "xml"))
            .collect(),
        Err(error) => {
            eprintln!("{}: {error}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    files.sort();
    let mut failures = 0;
    println!(
        "{:<70} {:>5} {:>7} {:>6} {:>5} round-trip",
        "file", "pages", "shapes", "lines", "warn"
    );
    for path in &files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                println!("{name:<70} read error: {error}");
                failures += 1;
                continue;
            }
        };
        let pages = match cardinal_drawio::read(&text) {
            Ok(pages) => pages,
            Err(error) => {
                println!("{name:<70} ERROR: {error}");
                failures += 1;
                continue;
            }
        };
        let count = |pages: &[cardinal_drawio::Page], line: bool| -> usize {
            pages
                .iter()
                .flat_map(|p| &p.diagram.elements)
                .filter(|e| matches!(e.kind, ElementKind::Line(_)) == line)
                .count()
        };
        let warnings: usize = pages.iter().map(|p| p.warnings.len()).sum();
        let refs: Vec<(&str, &cardinal_core::Diagram)> = pages
            .iter()
            .map(|p| (p.name.as_str(), &p.diagram))
            .collect();
        let written = cardinal_drawio::write(&refs);
        if let Ok(out) = std::env::var("SURVEY_OUT") {
            let target = PathBuf::from(out).join(path.file_name().unwrap_or_default());
            if let Err(error) = std::fs::write(&target, &written) {
                eprintln!("{}: {error}", target.display());
            }
        }
        let again = cardinal_drawio::read(&written);
        let trip = match &again {
            Ok(back) if *back == pages => "identical".to_string(),
            Ok(back)
                if count(back, false) == count(&pages, false)
                    && count(back, true) == count(&pages, true) =>
            {
                format!(
                    "counts ok, {} page(s) differ",
                    back.iter().zip(&pages).filter(|(x, y)| x != y).count()
                )
            }
            Ok(back) => format!("MISMATCH {}/{}", count(back, false), count(back, true)),
            Err(error) => format!("ERROR {error}"),
        };
        if !trip.starts_with("identical") && !trip.starts_with("counts ok") {
            failures += 1;
        }
        println!(
            "{name:<70} {:>5} {:>7} {:>6} {:>5} {trip}",
            pages.len(),
            count(&pages, false),
            count(&pages, true),
            warnings
        );
        if std::env::var("SURVEY_VERBOSE").is_ok() {
            for page in &pages {
                for warning in &page.warnings {
                    println!("    [{}] {warning}", page.name);
                }
            }
        }
    }
    println!("{} files, {failures} failures", files.len());
    if failures > 0 {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
