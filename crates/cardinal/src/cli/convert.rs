//! `cardinal convert`: turns text, Mermaid, Prisma, DBML, SQL, JSON samples or another tool's file into a `.cardinal`.

use std::io::Write;
use std::path::Path;

use cardinal_core::project::Project;
use cardinal_core::{format, Diagram};
use cardinal_i18n::tr;
use cardinal_interop::dsl::ParseError;
use cardinal_reverse::{Imported, ReverseError};
use cardinal_sql::{CodeOptions, CodeTarget};
use serde_json::json;

use super::load;
use super::output::{write_line, ErrorCode, Failure, Located, Output};
use crate::workspace::imports::sniff_dialect;

/// The input languages `--from` names, besides `auto`.
const SOURCES: [&str; 7] = [
    "text", "mermaid", "prisma", "prisma8", "dbml", "sql", "nosql",
];

/// `--to`: write code from a data model instead of a `.cardinal` file.
pub struct Code {
    pub to: String,
    /// Sample rows per table.
    pub rows: Option<usize>,
    /// Which diagram of the input; the first data model when absent.
    pub diagram: Option<usize>,
}

struct Converted {
    project: Project,
    warnings: Vec<String>,
}

pub fn run(
    input: &str,
    from: Option<&str>,
    output: &str,
    arrange: bool,
    code: Option<Code>,
    json: bool,
) -> Result<Output, Failure> {
    let to_stdout = output == "-";
    let fail = |code, message: String| Failure::new(code, message, json);
    if to_stdout && json {
        return Err(fail(
            ErrorCode::Usage,
            tr!("cli.usage.convert_json_stdout").to_string(),
        ));
    }
    let target = match &code {
        Some(code) => Some(CodeTarget::from_name(&code.to).ok_or_else(|| {
            let names: Vec<&str> = CodeTarget::ALL.iter().map(|t| t.name()).collect();
            fail(
                ErrorCode::Usage,
                tr!(
                    "cli.usage.unknown_to",
                    value = code.to,
                    names = names.join(", ")
                ),
            )
        })?),
        None => None,
    };
    let source = match from.unwrap_or("auto") {
        "auto" => detect(input),
        named if SOURCES.contains(&named) => Some(named),
        other => {
            return Err(fail(
                ErrorCode::Usage,
                tr!("cli.usage.unknown_from", value = other),
            ))
        }
    };
    let converted = match source {
        Some(source) => convert(source, input, arrange, json)?,
        None => foreign(input, from, json)?,
    };
    if !json {
        let mut stderr = std::io::stderr().lock();
        for warning in &converted.warnings {
            write_line(&mut stderr, warning);
        }
    }
    let diagrams = converted.project.models.len();
    let text = match (target, &code) {
        (Some(target), Some(code)) => generated(&converted.project, target, code, json)?,
        _ => {
            format::write(&converted.project).map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))?
        }
    };
    if to_stdout {
        std::io::stdout()
            .write_all(text.as_bytes())
            .map_err(|e| fail(ErrorCode::Io, e.to_string()))?;
    } else {
        crate::io::write_file(Path::new(output), text.as_bytes())
            .map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))?;
    }
    Ok(Output {
        text: String::new(),
        json: json!({ "output": output, "diagrams": diagrams, "warnings": converted.warnings }),
    })
}

/// `cardinal import-repo`: every data model found under `folder`, as one project.
pub fn import_repo(folder: &str, output: &str, json: bool) -> Result<Output, Failure> {
    let fail = |code, message: String| Failure::new(code, message, json);
    if output == "-" && json {
        return Err(fail(
            ErrorCode::Usage,
            tr!("cli.usage.convert_json_stdout").to_string(),
        ));
    }
    let import = crate::workspace::imports::read_repository(Path::new(folder))
        .map_err(|e| reverse_failure(&e, json))?;
    if !json {
        let mut stderr = std::io::stderr().lock();
        for warning in &import.warnings {
            write_line(&mut stderr, warning);
        }
    }
    let text = format::write(&import.project).map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))?;
    if output == "-" {
        std::io::stdout()
            .write_all(text.as_bytes())
            .map_err(|e| fail(ErrorCode::Io, e.to_string()))?;
    } else {
        crate::io::write_file(Path::new(output), text.as_bytes())
            .map_err(|e| fail(ErrorCode::Io, format!("{e:#}")))?;
    }
    Ok(Output {
        text: String::new(),
        json: json!({
            "output": output,
            "diagrams": import.project.models.len(),
            "warnings": import.warnings,
        }),
    })
}

/// The code `--to` asks for, from one data model of `project` and in the project's SQL dialect.
fn generated(
    project: &Project,
    target: CodeTarget,
    code: &Code,
    json: bool,
) -> Result<String, Failure> {
    let relational = |diagram: &&Diagram| diagram.kind.is_relational();
    let mut diagrams = project.models.iter().map(|m| &m.diagram);
    let diagram = match code.diagram {
        Some(index) => diagrams.nth(index).filter(relational),
        None => diagrams.find(relational),
    }
    .ok_or_else(|| {
        Failure::new(
            ErrorCode::Io,
            tr!("cli.error.no_data_model").to_string(),
            json,
        )
    })?;
    let defaults = CodeOptions::default();
    let options = CodeOptions {
        dialect: crate::panels::sql::code_dialect(&project.settings),
        rows: code.rows.unwrap_or(defaults.rows),
        ..defaults
    };
    let logical = crate::panels::sql::as_logical(diagram);
    Ok(cardinal_sql::generate_code(&logical, target, &options))
}

/// The language the input's extension stands for; `None` leaves it to the readers of [`crate::io`].
fn detect(input: &str) -> Option<&'static str> {
    let path = Path::new(input);
    if path.is_dir() {
        return Some("prisma");
    }
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "mmd" | "mermaid" => Some("mermaid"),
        "prisma" => Some("prisma"),
        "dbml" => Some("dbml"),
        "sql" | "ddl" => Some("sql"),
        "json" => Some("nosql"),
        "txt" => Some("text"),
        _ => None,
    }
}

/// Anything `io::open` reads (draw.io, Excalidraw, Astah, brModelo, a `.cardinal`): every diagram it holds. A file
/// that opens as one document keeps its project whole, with its links, comments, snapshots and model ids.
fn foreign(input: &str, from: Option<&str>, json: bool) -> Result<Converted, Failure> {
    let mut documents = load::documents(input, from, json)?;
    let project = if documents.len() == 1 {
        documents.remove(0).project()
    } else {
        let mut project = Project::new(stem(input));
        for document in documents {
            for model in document.project().models {
                project.add_model(model.diagram);
            }
        }
        project
    };
    Ok(Converted {
        project,
        warnings: Vec::new(),
    })
}

fn convert(source: &str, input: &str, arrange: bool, json: bool) -> Result<Converted, Failure> {
    let fail = |code, message: String| Failure::new(code, message, json);
    let path = Path::new(input);
    let name = if input == "-" {
        String::new()
    } else {
        stem(input)
    };
    if matches!(source, "prisma" | "prisma8") && path.is_dir() {
        let imported =
            cardinal_reverse::import_prisma_dir(path).map_err(|e| reverse_failure(&e, json))?;
        return Ok(finish(imported.diagram, imported.warnings, &name, true));
    }
    let text = read_text(input, json)?;
    let (diagram, warnings, laid_out) = match source {
        "text" => {
            let parsed =
                cardinal_interop::dsl::parse(&text).map_err(|e| parse_failure(&e, json))?;
            (parsed.diagram, Vec::new(), false)
        }
        "mermaid" => mermaid(&text, json)?,
        "prisma" => imported(cardinal_reverse::import_prisma(&text), json)?,
        "prisma8" => imported(cardinal_reverse::import_prisma8(&text), json)?,
        "dbml" => imported(cardinal_reverse::import_dbml(&text), json)?,
        "sql" => imported(
            cardinal_reverse::import_sql(&text, sniff_dialect(&text)),
            json,
        )?,
        _ => {
            let diagram = cardinal_interop::nosql::diagram_from_json(&text, &name)
                .map_err(|e| fail(ErrorCode::Parse, e))?;
            (diagram, Vec::new(), false)
        }
    };
    let must_arrange = arrange || (source != "text" && !laid_out);
    Ok(finish(diagram, warnings, &name, must_arrange))
}

fn mermaid(text: &str, json: bool) -> Result<(Diagram, Vec<String>, bool), Failure> {
    if cardinal_uml::mermaid::kind(text).is_some() {
        let import = cardinal_uml::mermaid::read(text)
            .map_err(|e| Failure::new(ErrorCode::Parse, e.to_string(), json))?;
        let warnings = import.warnings;
        let page = import.pages.into_iter().next().ok_or_else(|| {
            Failure::new(ErrorCode::Parse, tr!("files.nothing_recoverable"), json)
        })?;
        return Ok((page.diagram, warnings, false));
    }
    let diagram = cardinal_interop::parse_mermaid(text).map_err(|e| parse_failure(&e, json))?;
    Ok((diagram, Vec::new(), false))
}

fn imported(
    result: Result<Imported, ReverseError>,
    json: bool,
) -> Result<(Diagram, Vec<String>, bool), Failure> {
    let imported = result.map_err(|e| reverse_failure(&e, json))?;
    Ok((imported.diagram, imported.warnings, false))
}

fn finish(mut diagram: Diagram, warnings: Vec<String>, name: &str, arrange: bool) -> Converted {
    if arrange {
        cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
        diagram.refit_groups();
    }
    if diagram.name.trim().is_empty() {
        diagram.name = name.to_owned();
    }
    Converted {
        project: Project::single(diagram),
        warnings,
    }
}

fn read_text(input: &str, json: bool) -> Result<String, Failure> {
    let fail = |message: String| Failure::new(ErrorCode::Io, message, json);
    let bytes = load::read_input(input).map_err(|e| {
        fail(if input == "-" {
            tr!("cli.error.stdin", error = e)
        } else {
            tr!("files.read_failed", path = input, error = e)
        })
    })?;
    String::from_utf8(bytes)
        .map_err(|e| fail(tr!("workspace.read_failed", name = input, error = e)))
}

fn stem(input: &str) -> String {
    Path::new(input)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(super) fn parse_failure(errors: &[ParseError], json: bool) -> Failure {
    let mut failure = Failure::new(
        ErrorCode::Parse,
        tr!("cli.error.parse", count = errors.len()),
        json,
    );
    failure.errors = errors
        .iter()
        .map(|e| Located {
            line: e.line,
            col: e.col,
            message: e.message.clone(),
        })
        .collect();
    failure
}

/// A reader that only knows the line gets column 1.
fn reverse_failure(error: &ReverseError, json: bool) -> Failure {
    let located = match error {
        ReverseError::Syntax { line, message } => Some((*line, message.clone())),
        ReverseError::SyntaxIn {
            file,
            line,
            message,
        } => Some((*line, format!("{file}: {message}"))),
        _ => None,
    };
    let code = if located.is_some() || matches!(error, ReverseError::NoTables) {
        ErrorCode::Parse
    } else {
        ErrorCode::Io
    };
    let mut failure = Failure::new(code, error.to_string(), json);
    if let Some((line, message)) = located {
        failure.errors.push(Located {
            line,
            col: 1,
            message,
        });
    }
    failure
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_writes_code_from_the_input_model_instead_of_a_project() {
        let input = sample(
            "code.dbml",
            "Table item {\n  id int [pk]\n  name varchar(20)\n}\n",
        );
        let output = sample("code.out", "");
        let code = Code {
            to: "sample-data".into(),
            rows: Some(3),
            diagram: None,
        };
        run(&input, None, &output, false, Some(code), false).expect("converts");
        let text = std::fs::read_to_string(&output).expect("output");
        assert_eq!(text.matches("INSERT INTO item ").count(), 3);
    }

    fn sample(name: &str, text: &str) -> String {
        let dir = std::env::temp_dir().join(format!("cardinal-convert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join(name);
        std::fs::write(&path, text).expect("sample");
        path.to_string_lossy().into_owned()
    }

    fn converted(name: &str, text: &str) -> Result<Converted, Failure> {
        let input = sample(name, text);
        let source = detect(&input).expect("known extension");
        convert(source, &input, false, true)
    }

    fn elements(converted: &Converted) -> usize {
        converted
            .project
            .models
            .iter()
            .map(|m| m.diagram.elements.len())
            .sum()
    }

    #[test]
    fn text_becomes_a_diagram() {
        let converted = converted(
            "a.txt",
            "model conceptual \"S\"\nentity Customer {\n  *Id: INT;\n}\n",
        )
        .expect("converts");
        assert!(elements(&converted) >= 2);
    }

    #[test]
    fn invalid_text_reports_line_and_column() {
        let failure = converted("b.txt", "model conceptual \"S\"\nentity {\n")
            .err()
            .expect("fails");
        assert_eq!(failure.code, ErrorCode::Parse);
        assert!(failure.errors.iter().all(|e| e.line >= 1 && e.col >= 1));
        assert!(!failure.errors.is_empty());
    }

    #[test]
    fn mermaid_er_becomes_a_diagram() {
        let converted = converted(
            "c.mmd",
            "erDiagram\n  CUSTOMER {\n    int id PK\n  }\n  ORDER {\n    int id PK\n  }\n  CUSTOMER ||--o{ ORDER : places\n",
        )
        .expect("converts");
        assert!(elements(&converted) >= 2);
    }

    #[test]
    fn invalid_mermaid_fails_as_a_parse_error() {
        let failure = converted("d.mmd", "erDiagram\n  CUSTOMER {{{\n")
            .err()
            .expect("fails");
        assert_eq!(failure.code, ErrorCode::Parse);
    }

    #[test]
    fn prisma_becomes_tables() {
        let converted = converted("e.prisma", "model User {\n  id Int @id\n  name String\n}\n")
            .expect("converts");
        assert!(elements(&converted) >= 1);
    }

    #[test]
    fn prisma_without_models_fails() {
        let failure = converted("f.prisma", "generator client {\n}\n")
            .err()
            .expect("fails");
        assert_eq!(failure.code, ErrorCode::Parse);
    }

    #[test]
    fn prisma8_is_read_with_or_without_its_first_line() {
        let input = sample("contract.prisma", "model User {\n  id Uuid @id\n}\n");
        let converted = convert("prisma8", &input, false, true).expect("converts");
        assert!(elements(&converted) >= 1);
    }

    #[test]
    fn a_prisma_folder_is_read_whole() {
        let dir = std::env::temp_dir().join(format!("cardinal-prisma-dir-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("a.prisma"), "model A {\n  id Int @id\n}\n").expect("a");
        std::fs::write(dir.join("b.prisma"), "model B {\n  id Int @id\n}\n").expect("b");
        let input = dir.to_string_lossy().into_owned();
        assert_eq!(detect(&input), Some("prisma"));
        let converted = convert("prisma", &input, false, true).expect("converts");
        assert!(elements(&converted) >= 2);
    }

    #[test]
    fn sql_becomes_tables() {
        let converted =
            converted("g.sql", "CREATE TABLE t (id INT PRIMARY KEY);\n").expect("converts");
        assert!(elements(&converted) >= 1);
    }

    #[test]
    fn sql_without_tables_fails() {
        let failure = converted("h.sql", "SELECT 1;\n").err().expect("fails");
        assert_eq!(failure.code, ErrorCode::Parse);
    }

    #[test]
    fn json_samples_become_collections() {
        let converted = converted("i.json", "[{\"name\":\"a\",\"age\":1}]").expect("converts");
        assert!(elements(&converted) >= 1);
    }

    #[test]
    fn invalid_json_fails_as_a_parse_error() {
        let failure = converted("j.json", "{not json").err().expect("fails");
        assert_eq!(failure.code, ErrorCode::Parse);
    }

    #[test]
    fn the_converted_file_reopens_with_the_same_elements() {
        let converted = converted(
            "k.txt",
            "model conceptual \"S\"\nentity Customer {\n  *Id: INT;\n}\n",
        )
        .expect("converts");
        let text = format::write(&converted.project).expect("writes");
        let reopened = format::read(&text).expect("reads");
        assert_eq!(
            elements(&Converted {
                project: reopened,
                warnings: Vec::new()
            }),
            elements(&converted)
        );
    }
}
