//! Importing schemas and diagram-as-code into diagrams: SQL DDL, DBML, Prisma, Mermaid, JSON samples, Markdown
//! outlines, BPMN XML and Eraser.
//!
//! [`sniff_schema`] recognizes pasted text so pasting on any screen can import it.
use cardinal_i18n::tr;
pub use cardinal_reverse::sniff_dialect;
use cardinal_reverse::Imported;

#[derive(Clone, Copy, Debug, PartialEq)]
/// Schema languages that can be imported.
pub enum ImportKind {
    Sql,
    Dbml,
    Prisma,
    Mermaid,
    /// Sample documents of a document database, read into collections.
    Json,
    /// A Markdown outline, read into a mind map.
    Outline,
    /// A BPMN 2.0 XML process, read into a BPMN diagram.
    Bpmn,
    /// Eraser diagram-as-code, read into the kind its statements describe.
    Eraser,
}

/// How one [`ImportKind`] is offered and recognized.
pub struct ImportSpec {
    /// The command's name in menus and the palette.
    pub label: fn() -> &'static str,
    pub title: fn() -> &'static str,
    pub filter: fn() -> &'static str,
    /// The extensions the file dialog shows.
    pub dialog: &'static [&'static str],
    /// The extensions that say a file holds this kind, so opening it imports it.
    pub files: &'static [&'static str],
}

impl ImportKind {
    pub const ALL: [ImportKind; 8] = [
        ImportKind::Sql,
        ImportKind::Dbml,
        ImportKind::Prisma,
        ImportKind::Mermaid,
        ImportKind::Json,
        ImportKind::Outline,
        ImportKind::Bpmn,
        ImportKind::Eraser,
    ];

    pub fn spec(self) -> ImportSpec {
        match self {
            ImportKind::Sql => ImportSpec {
                label: || tr!("palette.import_sql"),
                title: || tr!("workspace.import_sql_title"),
                filter: || tr!("workspace.filter_sql"),
                dialog: &["sql", "ddl", "txt"],
                files: &["sql", "ddl"],
            },
            ImportKind::Dbml => ImportSpec {
                label: || tr!("palette.import_dbml"),
                title: || tr!("workspace.import_dbml_title"),
                filter: || "DBML",
                dialog: &["dbml", "txt"],
                files: &["dbml"],
            },
            ImportKind::Prisma => ImportSpec {
                label: || tr!("palette.import_prisma"),
                title: || tr!("workspace.import_prisma_title"),
                filter: || "Prisma",
                dialog: &["prisma"],
                files: &["prisma"],
            },
            ImportKind::Mermaid => ImportSpec {
                label: || tr!("palette.import_mermaid"),
                title: || tr!("workspace.import_mermaid_title"),
                filter: || "Mermaid",
                dialog: &["mmd", "mermaid", "md", "txt"],
                files: &["mmd", "mermaid"],
            },
            ImportKind::Json => ImportSpec {
                label: || tr!("palette.import_json"),
                title: || tr!("workspace.import_json_title"),
                filter: || "JSON",
                dialog: &["json", "ndjson", "jsonl", "txt"],
                files: &[],
            },
            ImportKind::Outline => ImportSpec {
                label: || tr!("palette.import_outline"),
                title: || tr!("workspace.import_outline_title"),
                filter: || "Markdown",
                dialog: &["md", "markdown", "txt"],
                files: &["md", "markdown"],
            },
            ImportKind::Bpmn => ImportSpec {
                label: || tr!("palette.import_bpmn"),
                title: || tr!("workspace.import_bpmn_title"),
                filter: || "BPMN",
                dialog: &["bpmn", "xml"],
                files: &["bpmn"],
            },
            ImportKind::Eraser => ImportSpec {
                label: || tr!("palette.import_eraser"),
                title: || tr!("workspace.import_eraser_title"),
                filter: || "Eraser",
                dialog: &["eraser", "txt"],
                files: &["eraser"],
            },
        }
    }
}

/// Guesses the schema language of pasted text: Mermaid by any Mermaid diagram header or a ```` ```mermaid ```` block, SQL by `CREATE TABLE`, DBML by a `Table ... {` line, Prisma by its `// use prisma-8` line or `model` with `@id`, Eraser by its properties and statements; `None` for anything else.
pub fn sniff_schema(text: &str) -> Option<ImportKind> {
    if cardinal_reverse::is_prisma8(text) {
        return Some(ImportKind::Prisma);
    }
    let up = text.to_uppercase();
    if cardinal_interop::mermaid_header(text).is_some()
        || !cardinal_interop::mermaid_blocks(text).is_empty()
    {
        return Some(ImportKind::Mermaid);
    }
    if up.contains("CREATE TABLE") {
        return Some(ImportKind::Sql);
    }
    if text.lines().any(is_dbml_table) {
        return Some(ImportKind::Dbml);
    }
    if text.contains("model ") && text.contains("@id") {
        return Some(ImportKind::Prisma);
    }
    cardinal_interop::looks_like_eraser(text).then_some(ImportKind::Eraser)
}

/// Whether `line` opens a DBML table, such as `Table users as U [headercolor: #fff] {`.
fn is_dbml_table(line: &str) -> bool {
    let line = line.trim();
    line.strip_prefix("Table ")
        .is_some_and(|rest| !rest.trim_start().starts_with('{') && rest.ends_with('{'))
}

/// The schema language a file holds, judged by its extension; `None` for diagram files, which open instead.
pub fn kind_of(file: &str) -> Option<ImportKind> {
    let ext = std::path::Path::new(file)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())?;
    ImportKind::ALL
        .into_iter()
        .find(|k| k.spec().files.contains(&ext.as_str()))
}

/// The keyword of Mermaid `text` when it is a diagram Cardinal does not read, such as `gantt`.
pub fn unsupported_mermaid(text: &str) -> Option<&'static str> {
    let header = cardinal_interop::mermaid_header(text)?;
    let read =
        cardinal_interop::mermaid_reads(header) || cardinal_uml::mermaid::kind(text).is_some();
    (!read).then_some(header)
}

/// Whether `bytes` is Mermaid text, for files whose extension does not say so (`.uml` is shared with XMI and
/// Visual Studio models).
#[cfg(not(target_family = "wasm"))]
pub fn is_mermaid(bytes: &[u8]) -> bool {
    cardinal_interop::mermaid_header(&String::from_utf8_lossy(bytes)).is_some()
}

/// Reads one Mermaid diagram: class, sequence and state diagrams through the UML reader, ER and flowcharts here.
pub fn mermaid_import(text: &str) -> Result<Imported, cardinal_reverse::ReverseError> {
    if cardinal_uml::mermaid::kind(text).is_some() {
        let unsupported =
            |e: cardinal_uml::Error| cardinal_reverse::ReverseError::Unsupported(e.to_string());
        return cardinal_uml::mermaid::read(text)
            .and_then(|imp| {
                let page = imp
                    .pages
                    .into_iter()
                    .next()
                    .ok_or(cardinal_uml::Error::Empty)?;
                Ok(Imported {
                    diagram: page.diagram,
                    warnings: imp.warnings,
                })
            })
            .map_err(unsupported);
    }
    cardinal_interop::parse_mermaid(text)
        .map(|diagram| Imported {
            diagram,
            warnings: Vec::new(),
        })
        .map_err(|errs| {
            cardinal_reverse::ReverseError::Unsupported(
                errs.iter()
                    .take(3)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        })
}

/// Reads `text` of kind `kind` into a diagram laid out for the screen; `name` names what the text leaves unnamed.
pub fn read_text(
    kind: ImportKind,
    text: &str,
    name: &str,
) -> Result<Imported, cardinal_reverse::ReverseError> {
    match kind {
        ImportKind::Bpmn => cardinal_drawio::bpmn::read_bpmn(text, name)
            .map(|diagram| Imported {
                diagram,
                warnings: Vec::new(),
            })
            .map_err(|e| cardinal_reverse::ReverseError::Unsupported(e.to_string())),
        ImportKind::Outline => cardinal_interop::outline::mind_map_from_markdown(text, name)
            .map(|mut diagram| {
                cardinal_layout::keep_arranged(&mut diagram);
                Imported {
                    diagram,
                    warnings: Vec::new(),
                }
            })
            .ok_or(cardinal_reverse::ReverseError::Unsupported(
                tr!("workspace.outline_empty").into(),
            )),
        ImportKind::Json => cardinal_interop::nosql::diagram_from_json(text, name)
            .map(|mut diagram| {
                cardinal_layout::arrange(&mut diagram, &Default::default());
                Imported {
                    diagram,
                    warnings: Vec::new(),
                }
            })
            .map_err(cardinal_reverse::ReverseError::Unsupported),
        ImportKind::Sql => cardinal_reverse::import_sql(text, sniff_dialect(text)).map(arranged),
        ImportKind::Dbml => cardinal_reverse::import_dbml(text).map(arranged),
        ImportKind::Prisma => cardinal_reverse::import_prisma(text).map(arranged),
        ImportKind::Mermaid => mermaid_import(text),
        ImportKind::Eraser => eraser_import(text),
    }
}

/// The diagram of `import`, called `name` when it has no name of its own, with the import's warnings in its notes.
pub fn noted(import: Imported, name: &str) -> cardinal_core::Diagram {
    let Imported {
        mut diagram,
        warnings,
    } = import;
    if diagram.name.is_empty() {
        diagram.name = name.to_string();
    }
    if !warnings.is_empty() {
        diagram.notes = tr!(
            "workspace.import_warnings_note",
            list = warnings.join("\n- ")
        );
    }
    diagram
}

/// Reads the text file `file` of kind `kind` into a project, with one diagram per block when it is Markdown with
/// several Mermaid blocks.
///
/// # Errors
///
/// When the text is not UTF-8 or holds nothing its kind can read.
pub fn read_text_file(
    kind: ImportKind,
    file: &str,
    bytes: Vec<u8>,
) -> anyhow::Result<cardinal_core::project::Project> {
    let text = String::from_utf8(bytes)?;
    let name = std::path::Path::new(file)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let blocks = match kind {
        ImportKind::Mermaid => cardinal_interop::mermaid_blocks(&text),
        _ => Vec::new(),
    };
    let texts = if blocks.is_empty() {
        vec![text]
    } else {
        blocks
    };
    let mut project = cardinal_core::project::Project::new(name.clone());
    for (i, text) in texts.iter().enumerate() {
        let title = if i == 0 {
            name.clone()
        } else {
            format!("{name} {}", i + 1)
        };
        project.add_model(noted(read_text(kind, text, &name)?, &title));
    }
    Ok(project)
}

/// Reads Eraser diagram-as-code, with the statements it skipped as warnings.
pub fn eraser_import(text: &str) -> Result<Imported, cardinal_reverse::ReverseError> {
    cardinal_interop::parse_eraser(text)
        .map(|read| Imported {
            diagram: read.diagram,
            warnings: read.warnings.iter().map(ToString::to_string).collect(),
        })
        .map_err(|errs| {
            cardinal_reverse::ReverseError::Unsupported(
                errs.iter()
                    .take(3)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        })
}

/// The repository under `folder` with every model laid out.
#[cfg(not(target_family = "wasm"))]
pub fn read_repository(
    folder: &std::path::Path,
) -> Result<cardinal_reverse::RepositoryImport, cardinal_reverse::ReverseError> {
    let mut import = cardinal_reverse::import_repository(folder)?;
    for model in &mut import.project.models {
        cardinal_layout::arrange(&mut model.diagram, &Default::default());
        model.diagram.refit_groups();
    }
    Ok(import)
}

/// `imp` with its diagram laid out; importers leave that to the caller.
pub fn arranged(mut imp: Imported) -> Imported {
    cardinal_layout::arrange(&mut imp.diagram, &Default::default());
    imp.diagram.refit_groups();
    imp
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::DiagramKind;

    #[test]
    fn pasted_schemas_are_recognised() {
        let mmd = "---
title: x
---
%% c
erDiagram
  A ||--o{ B : has
";
        assert_eq!(sniff_schema(mmd), Some(ImportKind::Mermaid));
        assert_eq!(
            sniff_schema("create table t (id int primary key);"),
            Some(ImportKind::Sql)
        );
        assert_eq!(
            sniff_schema(
                "model User {
  id Int @id
}"
            ),
            Some(ImportKind::Prisma)
        );
        assert_eq!(
            sniff_schema("// use prisma-8\nmodel User {\n  name String\n}"),
            Some(ImportKind::Prisma)
        );
        assert_eq!(
            sniff_schema("// shop\nTable users as U {\n  id int [pk]\n}\n"),
            Some(ImportKind::Dbml)
        );
        assert_eq!(kind_of("shop.DBML"), Some(ImportKind::Dbml));
        assert_eq!(sniff_schema("just some plain text"), None);
    }

    #[test]
    fn pasted_text_with_any_mermaid_header_or_a_mermaid_block_is_mermaid() {
        let sequence = "sequenceDiagram
    Alice->>John: Hello John, how are you?
";
        assert_eq!(sniff_schema(sequence), Some(ImportKind::Mermaid));
        assert_eq!(
            sniff_schema(
                "gantt
    title A Gantt Diagram
"
            ),
            Some(ImportKind::Mermaid)
        );
        let markdown = "# Notes

```mermaid
flowchart LR
    A --> B
```
";
        assert_eq!(sniff_schema(markdown), Some(ImportKind::Mermaid));
    }

    #[test]
    fn pasted_eraser_text_is_eraser_and_imports() {
        let cloud = "Main Server [icon: aws-ec2, color: blue] {
  Server [icon: aws-ec2]
  Data [icon: aws-rds]
}
Server > Data
";
        assert_eq!(sniff_schema(cloud), Some(ImportKind::Eraser));
        let imported = eraser_import(cloud).expect("reads");
        assert_eq!(imported.diagram.kind, DiagramKind::SystemDesign);
        assert!(imported.warnings.is_empty());
        assert_eq!(kind_of("checkout.eraser"), Some(ImportKind::Eraser));
    }
}
