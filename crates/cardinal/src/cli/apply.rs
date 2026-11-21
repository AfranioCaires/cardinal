//! `cardinal apply`: applies edited text to an existing diagram and writes the whole project back.

use std::io::{Read, Write};
use std::path::Path;

use cardinal_core::{format, DiagramKind};
use cardinal_i18n::tr;
use serde_json::json;

use super::convert::parse_failure;
use super::load;
use super::output::{ErrorCode, Failure, Output};

pub fn run(
    input: &str,
    from: Option<&str>,
    text: &str,
    output: &str,
    diagram: Option<usize>,
    json: bool,
) -> Result<Output, Failure> {
    let fail = |code, message: String| Failure::new(code, message, json);
    if input == "-" && text == "-" {
        return Err(fail(
            ErrorCode::Usage,
            tr!("cli.usage.apply_one_stdin").to_string(),
        ));
    }
    if output == "-" && json {
        return Err(fail(
            ErrorCode::Usage,
            tr!("cli.usage.convert_json_stdout").to_string(),
        ));
    }
    let source = read_text(text, json)?;
    let documents = load::documents(input, Some(from.unwrap_or("cardinal")), json)?;
    if documents.is_empty() {
        return Err(fail(ErrorCode::Io, tr!("files.empty", path = input)));
    }
    let projects: Vec<_> = documents
        .iter()
        .map(|document| document.project())
        .collect();
    let counts: Vec<usize> = projects
        .iter()
        .map(|project| project.models.len())
        .collect();
    let index = diagram.unwrap_or(0);
    let no_diagram = || {
        fail(
            ErrorCode::Io,
            tr!(
                "cli.error.no_diagram",
                index = index,
                count = counts.iter().sum::<usize>()
            ),
        )
    };
    let (position, local) = load::locate(&counts, index).ok_or_else(no_diagram)?;
    let Some(mut project) = projects.into_iter().nth(position) else {
        return Err(no_diagram());
    };
    let Some(model) = project.models.get_mut(local) else {
        return Err(no_diagram());
    };
    if !matches!(
        model.diagram.kind,
        DiagramKind::Conceptual | DiagramKind::Logical
    ) {
        return Err(fail(
            ErrorCode::Io,
            tr!("cli.error.not_editable", index = index),
        ));
    }
    model.diagram = cardinal_interop::dsl::apply(&source, &model.diagram)
        .map_err(|errors| parse_failure(&errors, json))?;
    let written = format::write(&project).map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))?;
    if output == "-" {
        std::io::stdout()
            .write_all(written.as_bytes())
            .map_err(|e| fail(ErrorCode::Io, e.to_string()))?;
    } else {
        crate::io::write_file(Path::new(output), written.as_bytes())
            .map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))?;
    }
    Ok(Output {
        text: String::new(),
        json: json!({ "output": output, "diagram": index }),
    })
}

fn read_text(path: &str, json: bool) -> Result<String, Failure> {
    let fail = |message: String| Failure::new(ErrorCode::Io, message, json);
    let mut bytes = Vec::new();
    if path == "-" {
        std::io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|e| fail(tr!("cli.error.stdin", error = e)))?;
    } else {
        bytes = std::fs::read(path)
            .map_err(|e| fail(tr!("files.read_failed", path = path, error = e)))?;
    }
    String::from_utf8(bytes).map_err(|e| fail(tr!("workspace.read_failed", name = path, error = e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "model conceptual \"S\"\nentity Customer {\n  *Id: INT;\n}\n";
    const EDITED: &str = "model conceptual \"S\"\nentity Customer {\n  *Id: INT;\n  Name: VARCHAR(80);\n}\nentity Order {\n  *Number: INT;\n}\n";

    fn temp(name: &str, content: &str) -> String {
        let dir = std::env::temp_dir().join(format!("cardinal-apply-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join(name);
        std::fs::write(&path, content).expect("write");
        path.to_string_lossy().into_owned()
    }

    fn native(name: &str) -> String {
        let diagram = cardinal_interop::dsl::parse(BASE).expect("parses").diagram;
        let text =
            format::write(&cardinal_core::project::Project::single(diagram)).expect("writes");
        temp(name, &text)
    }

    fn bounds_of(project: &cardinal_core::project::Project, name: &str) -> cardinal_core::Rect {
        project.models[0]
            .diagram
            .elements
            .iter()
            .find(|e| e.text == name)
            .expect("element")
            .bounds
    }

    #[test]
    fn existing_elements_keep_their_place_and_new_ones_appear() {
        let input = native("a.cardinal");
        let before = format::read(&std::fs::read_to_string(&input).expect("read")).expect("reads");
        let edited = temp("a.txt", EDITED);
        let output = temp("a-out.cardinal", "");
        run(&input, None, &edited, &output, None, true).expect("applies");
        let after = format::read(&std::fs::read_to_string(&output).expect("read")).expect("reads");
        assert_eq!(
            bounds_of(&before, "Customer"),
            bounds_of(&after, "Customer")
        );
        assert!(after.models[0]
            .diagram
            .elements
            .iter()
            .any(|e| e.text == "Order"));
    }

    #[test]
    fn the_input_file_is_not_changed() {
        let input = native("b.cardinal");
        let original = std::fs::read_to_string(&input).expect("read");
        let edited = temp("b.txt", EDITED);
        let output = temp("b-out.cardinal", "");
        run(&input, None, &edited, &output, None, true).expect("applies");
        assert_eq!(std::fs::read_to_string(&input).expect("read"), original);
    }

    #[test]
    fn a_syntax_error_reports_line_and_column() {
        let input = native("c.cardinal");
        let edited = temp("c.txt", "model conceptual \"S\"\nentity {\n");
        let output = temp("c-out.cardinal", "");
        let failure = run(&input, None, &edited, &output, None, true)
            .err()
            .expect("fails");
        assert_eq!(failure.code, ErrorCode::Parse);
        assert!(failure.errors.iter().all(|e| e.line >= 1 && e.col >= 1));
        assert!(!failure.errors.is_empty());
    }

    #[test]
    fn a_missing_diagram_is_an_error() {
        let input = native("d.cardinal");
        let edited = temp("d.txt", EDITED);
        let output = temp("d-out.cardinal", "");
        let failure = run(&input, None, &edited, &output, Some(5), true)
            .err()
            .expect("fails");
        assert_eq!(failure.code, ErrorCode::Io);
    }

    #[test]
    fn both_inputs_cannot_come_from_standard_input() {
        let failure = run("-", None, "-", "out", None, false)
            .err()
            .expect("fails");
        assert_eq!(failure.code, ErrorCode::Usage);
    }
}
