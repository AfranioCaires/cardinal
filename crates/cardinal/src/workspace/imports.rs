//! Importing schemas into a new document: SQL DDL, DBML, Prisma, Mermaid and Eraser diagram-as-code, plus deducing a conceptual model from a logical one.
//!
//! [`sniff_schema`] recognizes pasted text so Ctrl+V on any screen can import it. Imported documents open dirty, since they have no file yet.
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;
pub(crate) use cardinal_reverse::sniff_dialect;
use cardinal_reverse::Imported;
#[cfg(not(target_family = "wasm"))]
use gpui::AppContext as _;
use gpui::Context;

use super::{Tone, Workspace};
use crate::doc::Document;
use crate::panels::unsupported::Unsupported;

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
    title: fn() -> &'static str,
    filter: fn() -> &'static str,
    /// The extensions the file dialog shows.
    dialog: &'static [&'static str],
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

/// Every import the menus and the palette offer: the schema languages, then the other tools whose files Cardinal
/// reads (draw.io, Excalidraw, Astah, StarUML, Enterprise Architect...).
pub(crate) fn import_commands() -> Vec<(String, crate::commands::Cmd)> {
    use crate::commands::Cmd;
    let schemas = ImportKind::ALL
        .into_iter()
        .map(|k| ((k.spec().label)().to_string(), Cmd::Import(k)));
    let tools = crate::formats::dialog_filters()
        .into_iter()
        .filter(|(n, _)| n != crate::formats::CARDINAL_NAME)
        .map(|(n, exts)| {
            let mut shown: Vec<String> = Vec::new();
            for extension in exts.iter().map(|e| e.to_lowercase()) {
                if !shown.contains(&extension) {
                    shown.push(extension);
                }
            }
            (format!("{n} (.{})", shown.join(", .")), Cmd::OpenFormat(n))
        });
    #[cfg(not(target_family = "wasm"))]
    let folders = [
        (
            tr!("palette.import_prisma_folder").to_string(),
            Cmd::ImportPrismaFolder,
        ),
        (
            tr!("palette.import_repository").to_string(),
            Cmd::ImportRepository,
        ),
    ];
    #[cfg(target_family = "wasm")]
    let folders: [(String, Cmd); 0] = [];
    schemas.chain(folders).chain(tools).collect()
}

/// Guesses the schema language of pasted text: Mermaid by any Mermaid diagram header or a ```` ```mermaid ```` block, SQL by `CREATE TABLE`, DBML by a `Table ... {` line, Prisma by its `// use prisma-8` line or `model` with `@id`, Eraser by its properties and statements; `None` for anything else.
pub(crate) fn sniff_schema(text: &str) -> Option<ImportKind> {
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
pub(crate) fn kind_of(file: &str) -> Option<ImportKind> {
    let ext = std::path::Path::new(file)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())?;
    ImportKind::ALL
        .into_iter()
        .find(|k| k.spec().files.contains(&ext.as_str()))
}

/// The keyword of Mermaid `text` when it is a diagram Cardinal does not read, such as `gantt`.
fn unsupported_mermaid(text: &str) -> Option<&'static str> {
    let header = cardinal_interop::mermaid_header(text)?;
    let read =
        cardinal_interop::mermaid_reads(header) || cardinal_uml::mermaid::kind(text).is_some();
    (!read).then_some(header)
}

/// Whether `bytes` is Mermaid text, for files whose extension does not say so (`.uml` is shared with XMI and
/// Visual Studio models).
#[cfg(not(target_family = "wasm"))]
pub(crate) fn is_mermaid(bytes: &[u8]) -> bool {
    cardinal_interop::mermaid_header(&String::from_utf8_lossy(bytes)).is_some()
}

/// Reads one Mermaid diagram: class, sequence and state diagrams through the UML reader, ER and flowcharts here.
fn mermaid_import(text: &str) -> Result<Imported, cardinal_reverse::ReverseError> {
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
fn read_text(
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
fn noted(import: Imported, name: &str) -> cardinal_core::Diagram {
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
pub(crate) fn read_text_file(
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
fn eraser_import(text: &str) -> Result<Imported, cardinal_reverse::ReverseError> {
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
pub(crate) fn read_repository(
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
fn arranged(mut imp: Imported) -> Imported {
    cardinal_layout::arrange(&mut imp.diagram, &Default::default());
    imp.diagram.refit_groups();
    imp
}

/// What an import's status line counts: the tables of a logical or document model, the entities of a conceptual one,
/// and the shapes of anything else, or of a data model that came in without any of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ImportedNoun {
    Tables,
    Entities,
    Elements,
}

impl ImportedNoun {
    fn count(diagram: &cardinal_core::Diagram) -> (ImportedNoun, usize) {
        let counted = |keep: fn(&cardinal_core::ElementKind) -> bool| {
            diagram.elements.iter().filter(|e| keep(&e.kind)).count()
        };
        let own = match diagram.kind {
            DiagramKind::Logical | DiagramKind::Document => Some((
                ImportedNoun::Tables,
                counted(|k| matches!(k, cardinal_core::ElementKind::Table(_))),
            )),
            DiagramKind::Conceptual => Some((
                ImportedNoun::Entities,
                counted(cardinal_core::ElementKind::is_entity),
            )),
            _ => None,
        };
        own.filter(|(_, n)| *n > 0).unwrap_or_else(|| {
            (
                ImportedNoun::Elements,
                counted(|k| k.is_box() && !matches!(k, cardinal_core::ElementKind::Attribute(_))),
            )
        })
    }
}

impl Workspace {
    /// Asks for a file of `kind` and imports it.
    pub fn import_dialog(&mut self, kind: ImportKind, cx: &mut Context<Self>) {
        let spec = kind.spec();
        let dlg = rfd::AsyncFileDialog::new()
            .set_title((spec.title)())
            .add_filter((spec.filter)(), spec.dialog);
        if kind == ImportKind::Prisma {
            cx.spawn(async move |this, cx| {
                let Some(handles) = dlg.pick_files().await else {
                    return;
                };
                let mut files = Vec::new();
                for handle in handles {
                    files.push((handle.file_name(), handle.read().await));
                }
                if let Some(this) = this.upgrade() {
                    this.update(cx, |this, cx| this.import_prisma_selection(files, cx));
                }
            })
            .detach();
            return;
        }
        cx.spawn(async move |this, cx| {
            let Some(file_handle) = dlg.pick_file().await else {
                return;
            };
            let (name, bytes) = (file_handle.file_name(), file_handle.read().await);
            if let Some(this) = this.upgrade() {
                #[cfg(not(target_family = "wasm"))]
                this.update(cx, |this, cx| {
                    let path = file_handle.path().to_path_buf();
                    this.reading(path, cx, |this, cx| {
                        this.import_bytes(kind, &name, bytes, cx)
                    });
                });
                #[cfg(target_family = "wasm")]
                this.update(cx, |this, cx| this.import_bytes(kind, &name, bytes, cx));
            }
        })
        .detach();
    }

    /// Imports the Prisma files picked together: one file as a plain import, several as one schema split across files.
    fn import_prisma_selection(
        &mut self,
        mut files: Vec<(String, Vec<u8>)>,
        cx: &mut Context<Self>,
    ) {
        if files.len() == 1 {
            let (name, bytes) = files.remove(0);
            self.import_bytes(ImportKind::Prisma, &name, bytes, cx);
            return;
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut texts = Vec::new();
        for (name, bytes) in files {
            match String::from_utf8(bytes) {
                Ok(text) => texts.push((name, text)),
                Err(error) => {
                    self.fail(
                        crate::workspace::said!(tr!(
                            "workspace.read_failed",
                            name = name,
                            error = error
                        )),
                        None,
                    );
                    cx.notify();
                    return;
                }
            }
        }
        let stem = texts
            .first()
            .and_then(|(name, _)| std::path::Path::new(name).file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.finish_import(cardinal_reverse::import_prisma_files(&texts), &stem, cx);
    }

    /// Asks for a folder and imports every `.prisma` file under it as one schema.
    #[cfg(not(target_family = "wasm"))]
    pub fn import_prisma_folder_dialog(&mut self, cx: &mut Context<Self>) {
        let dlg =
            rfd::AsyncFileDialog::new().set_title(tr!("workspace.import_prisma_folder_title"));
        cx.spawn(async move |this, cx| {
            let Some(handle) = dlg.pick_folder().await else {
                return;
            };
            let folder = handle.path().to_path_buf();
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    let name = folder
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    this.reading(folder.clone(), cx, |this, cx| {
                        this.finish_import(cardinal_reverse::import_prisma_dir(&folder), &name, cx)
                    });
                });
            }
        })
        .detach();
    }

    /// Asks for a folder and opens every data model found in it as one new project.
    #[cfg(not(target_family = "wasm"))]
    pub fn import_repository_dialog(&mut self, cx: &mut Context<Self>) {
        let dlg = rfd::AsyncFileDialog::new().set_title(tr!("workspace.import_repository_title"));
        cx.spawn(async move |this, cx| {
            let Some(handle) = dlg.pick_folder().await else {
                return;
            };
            let folder = handle.path().to_path_buf();
            // Walking a large repository takes long enough to freeze the window.
            let result = cx
                .background_spawn({
                    let folder = folder.clone();
                    async move { read_repository(&folder) }
                })
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    this.reading(folder, cx, |this, cx| this.open_repository(result, cx));
                });
            }
        })
        .detach();
    }

    #[cfg(not(target_family = "wasm"))]
    fn open_repository(
        &mut self,
        result: Result<cardinal_reverse::RepositoryImport, cardinal_reverse::ReverseError>,
        cx: &mut Context<Self>,
    ) {
        let import = match result {
            Ok(import) => import,
            Err(error) => {
                self.fail(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    None,
                );
                cx.notify();
                return;
            }
        };
        let n = import.project.models.len();
        let w = import.warnings.len();
        let id = self.new_doc_id();
        let mut doc = Document::from_project(id, import.project);
        self.seed_defaults(&mut doc);
        doc.needs_fit = true;
        doc.dirty = true;
        self.add_doc(doc, cx);
        let line = if w == 0 {
            tr_n!("workspace.imported_models", n)
        } else {
            tr_n!("workspace.imported_models_warn", n)
        };
        self.say(
            line.replace("{w}", &w.to_string()),
            if w == 0 { Tone::Ok } else { Tone::Info },
        );
    }

    /// Opens a finished import, or reports why it failed in the status bar.
    fn finish_import(
        &mut self,
        result: Result<Imported, cardinal_reverse::ReverseError>,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        match result.map(arranged) {
            Ok(imp) => self.open_imported(imp, name, cx),
            Err(error) => {
                self.fail(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    None,
                );
                cx.notify();
            }
        }
    }

    /// Imports UTF-8 content of kind `kind` as a new document named after `name`.
    /// SQL dialect is guessed from the text. Failures are reported in the status bar.
    pub(crate) fn import_bytes(
        &mut self,
        kind: ImportKind,
        name: &str,
        bytes: Vec<u8>,
        cx: &mut Context<Self>,
    ) {
        let mut text = match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) => {
                let name = name.to_string();
                self.fail(
                    crate::workspace::said!(tr!(
                        "workspace.read_failed",
                        name = name,
                        error = error
                    )),
                    None,
                );
                cx.notify();
                return;
            }
        };
        let stem = std::path::Path::new(name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if kind == ImportKind::Mermaid {
            let blocks = cardinal_interop::mermaid_blocks(&text);
            if blocks.len() > 1 {
                self.import_mermaid_blocks(&blocks, &stem, cx);
                return;
            }
            if let Some(block) = blocks.into_iter().next() {
                text = block;
            }
        }
        if let Some(header) = unsupported_mermaid(&text).filter(|_| kind == ImportKind::Mermaid) {
            self.report_unsupported(
                Unsupported {
                    kind: tr!("workspace.unsupported_mermaid", name = header),
                    name: stem,
                    text,
                },
                cx,
            );
            return;
        }
        let res = read_text(kind, &text, &stem);
        match res {
            Ok(imp) => {
                self.open_imported(imp, &stem, cx);
                if kind == ImportKind::Eraser {
                    self.show_text_as(crate::panels::text_sync::TextLanguage::Eraser);
                }
            }
            Err(error) => {
                self.fail(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    None,
                );
                cx.notify();
            }
        }
    }

    /// Reports a file of a kind no editor reads, such as `.eraserdiagram`; false for any other file.
    pub(crate) fn refuse_unsupported_file(
        &mut self,
        name: &str,
        bytes: impl FnOnce() -> Vec<u8>,
        cx: &mut Context<Self>,
    ) -> bool {
        let path = std::path::Path::new(name);
        let unsupported = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("eraserdiagram"));
        if !unsupported {
            return false;
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.report_unsupported(
            Unsupported {
                kind: tr!("workspace.unsupported_file", name = name),
                name: stem,
                text: String::from_utf8_lossy(&bytes()).into_owned(),
            },
            cx,
        );
        true
    }

    /// Opens the Mermaid blocks of one Markdown document as one new document with a model per block.
    fn import_mermaid_blocks(&mut self, blocks: &[String], name: &str, cx: &mut Context<Self>) {
        let mut opened = false;
        for (i, block) in blocks.iter().enumerate() {
            let imp = match mermaid_import(block) {
                Ok(imp) => imp,
                Err(error) => {
                    self.fail(
                        crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                        None,
                    );
                    continue;
                }
            };
            if !opened {
                self.open_imported(imp, name, cx);
                opened = true;
                continue;
            }
            let diagram = noted(imp, &format!("{name} {}", i + 1));
            if let Some(doc) = self.doc_mut() {
                doc.add_model(diagram);
            }
        }
        if opened {
            self.after_switch(cx);
        }
        cx.notify();
    }

    /// Opens an import result as a new tab, putting any warnings in the diagram notes and a count in the status bar.
    pub fn open_imported(&mut self, imp: Imported, name: &str, cx: &mut Context<Self>) {
        let w = imp.warnings.len();
        let diagram = noted(imp, name);
        let (noun, n) = ImportedNoun::count(&diagram);
        let id = self.new_doc_id();
        let dialect = cardinal_reverse::dbml_dialect(&diagram);
        let mut doc = Document::new(id, diagram);
        if let Some(dialect) = dialect {
            doc.seed_setting(crate::panels::sql::DIALECT_KEY, dialect.name());
        }
        doc.needs_fit = true;
        doc.dirty = true;
        self.add_doc(doc, cx);
        let line = match (noun, w) {
            (ImportedNoun::Tables, 0) => tr_n!("workspace.imported_tables", n),
            (ImportedNoun::Entities, 0) => tr_n!("workspace.imported_entities", n),
            (ImportedNoun::Elements, 0) => tr_n!("workspace.imported_elements", n),
            (ImportedNoun::Tables, _) => tr_n!("workspace.imported_tables_warn", n),
            (ImportedNoun::Entities, _) => tr_n!("workspace.imported_entities_warn", n),
            (ImportedNoun::Elements, _) => tr_n!("workspace.imported_elements_warn", n),
        };
        self.say(
            line.replace("{w}", &w.to_string()),
            if w == 0 { Tone::Ok } else { Tone::Info },
        );
    }

    /// Deduces a conceptual model from the active logical diagram and adds it as a new model; the deductions made are written to its notes.
    pub fn suggest_conceptual(&mut self, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        let Some(doc) = self.doc_mut() else { return };
        if doc.diagram.kind != DiagramKind::Logical {
            self.say(
                crate::workspace::said!(tr!("workspace.suggest_needs_logical")),
                Tone::Info,
            );
            cx.notify();
            return;
        }
        let suggestion = cardinal_reverse::suggest_conceptual(&doc.diagram);
        let mut diagram = suggestion.diagram;
        cardinal_layout::arrange(&mut diagram, &Default::default());
        if !suggestion.notes.is_empty() {
            diagram.notes = tr!(
                "workspace.deduced_note",
                list = suggestion.notes.join("\n- ")
            );
        }
        doc.add_model(diagram);
        doc.needs_fit = true;
        self.say(
            crate::workspace::said!(tr!("workspace.suggested")),
            Tone::Ok,
        );
        self.after_switch(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn an_import_is_counted_in_a_noun_its_diagram_has() {
        let flowchart = cardinal_interop::parse_mermaid(
            "flowchart LR\n  A[Order] --> B[Pack]\n  B --> C[Ship]\n",
        )
        .unwrap();
        let (noun, n) = ImportedNoun::count(&flowchart);
        assert!(matches!(noun, ImportedNoun::Elements));
        assert_eq!(n, 3);

        let empty = cardinal_core::Diagram::new(DiagramKind::Conceptual, "x");
        assert!(matches!(
            ImportedNoun::count(&empty),
            (ImportedNoun::Elements, 0)
        ));

        let tables =
            cardinal_interop::parse_mermaid("erDiagram\n  CUSTOMER ||--o{ ORDER : places\n")
                .unwrap();
        let (noun, n) = ImportedNoun::count(&tables);
        assert!(!matches!(noun, ImportedNoun::Elements));
        assert_eq!(n, 2);
    }
}
