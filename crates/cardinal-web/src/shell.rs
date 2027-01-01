//! What the wide web app's shell needs from the core: the start screen's kinds, examples and document templates,
//! opening the files of other tools, and exporting to the formats the core writes.

use cardinal_core::project::{ModelId, Project};
use cardinal_core::{format, Diagram, DiagramKind};
use cardinal_editor::kinds::{self, sketch, sketch_extent, Category, Mark};
use cardinal_editor::templates::Template;
use cardinal_formats::exports::TextExport;
use cardinal_formats::imports::{kind_of, read_text_file};
use cardinal_formats::{registry, Origin};
use cardinal_i18n::tr;
use cardinal_scene::{accents, glyphs};
use cardinal_sql::Dialect;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::home::{kind_id, renamed_text};
use super::{json, palette, Library};
use cardinal_paper::Date;

#[derive(Serialize, Debug)]
pub struct Catalog {
    categories: Vec<CategoryEntry>,
    kinds: Vec<KindEntry>,
    examples: Vec<ExampleEntry>,
    documents: Vec<DocumentEntry>,
}

#[derive(Serialize, Debug)]
pub struct CategoryEntry {
    id: &'static str,
    label: &'static str,
    kinds: usize,
    examples: usize,
}

#[derive(Serialize, Debug)]
pub struct KindEntry {
    id: String,
    label: &'static str,
    chip: &'static str,
    detail: &'static str,
    category: &'static str,
    sketch: Sketch,
}

#[derive(Serialize, Debug)]
pub struct ExampleEntry {
    id: &'static str,
    label: &'static str,
    detail: &'static str,
    kind: String,
    chip: &'static str,
    category: &'static str,
}

#[derive(Serialize, Debug)]
pub struct DocumentEntry {
    id: String,
    label: String,
    detail: String,
    /// The subject's name, when the template has one the gallery knows.
    category: Option<&'static str>,
    /// The blank page, which the gallery draws as a "+".
    blank: bool,
}

/// A kind's small drawing: strokes in a box of `extent` (x, y, width, height).
#[derive(Serialize, Debug)]
pub struct Sketch {
    extent: [f32; 4],
    strokes: Vec<Stroke>,
}

#[derive(Serialize, Debug)]
pub struct Stroke {
    /// x and y in turn.
    points: Vec<f32>,
    closed: bool,
    /// Filled with the ink instead of the paper.
    solid: bool,
    dashed: bool,
}

/// A file read from another tool, or Cardinal's own, as `.cardinal` text.
#[derive(Serialize, Debug)]
pub struct Imported {
    text: String,
    warnings: Vec<String>,
}

/// A format the open diagram can be saved to.
#[derive(Serialize, Debug, PartialEq)]
pub struct Export {
    id: String,
    label: String,
    ext: String,
}

/// An accent of the Cardinal theme in one mode, as CSS colours.
#[derive(Serialize, Debug)]
pub struct Swatch {
    id: &'static str,
    label: &'static str,
    accent: String,
    hover: String,
    on: String,
    wash: String,
    text: String,
    /// The error colour and its wash, for an accent close to the theme's own error red.
    danger: Option<[String; 2]>,
}

fn css(color: u32) -> String {
    format!("#{color:06X}")
}

/// The accents the settings offer, dressed for the dark or the light theme.
pub fn swatches(dark: bool) -> Vec<Swatch> {
    accents::CARDINAL
        .iter()
        .map(|def| {
            let accent = if dark { def.dark } else { def.light };
            Swatch {
                id: def.id,
                label: def.label(),
                accent: css(accent.accent),
                hover: css(accents::hover(accent.accent, dark)),
                on: css(accent.on),
                wash: css(accent.wash),
                text: css(accent.text),
                danger: accent.danger.map(|(danger, wash)| [css(danger), css(wash)]),
            }
        })
        .collect()
}

/// The accent id `id` stands for, as the settings file may spell it; the first accent for an unknown one.
pub fn accent_id(id: &str) -> &'static str {
    let id = accents::canonical_accent(id);
    accents::CARDINAL
        .iter()
        .find(|def| def.id == id)
        .or_else(|| accents::CARDINAL.first())
        .map_or("", |def| def.id)
}

fn category_id(category: Category) -> &'static str {
    match category {
        Category::Data => "data",
        Category::Uml => "uml",
        Category::Architecture => "architecture",
        Category::Screens => "screens",
        Category::Structure => "structure",
        Category::Process => "process",
        Category::Planning => "planning",
        Category::Free => "free",
    }
}

fn points(points: &[cardinal_core::Point]) -> Vec<f32> {
    points.iter().flat_map(|point| [point.x, point.y]).collect()
}

/// The sketch of a new diagram of `kind`, as the start screen draws it.
pub fn sketch_of(kind: DiagramKind) -> Sketch {
    let marks = sketch(kind);
    let extent = sketch_extent(&marks);
    let mut strokes = Vec::new();
    for mark in &marks {
        match mark {
            Mark::Shape(glyph, rect) => {
                strokes.extend(glyphs::parts(*glyph, *rect).into_iter().map(|part| Stroke {
                    points: points(&part.pts),
                    closed: part.closed,
                    solid: part.solid,
                    dashed: part.dashed,
                }))
            }
            Mark::Line(line) | Mark::Dashed(line) => strokes.push(Stroke {
                points: points(line),
                closed: false,
                solid: false,
                dashed: matches!(mark, Mark::Dashed(_)),
            }),
        }
    }
    Sketch {
        extent: [extent.x, extent.y, extent.w, extent.h],
        strokes,
    }
}

/// The start screen's catalog in the active language.
pub fn catalog_now() -> Catalog {
    let categories = Category::ALL
        .into_iter()
        .map(|category| CategoryEntry {
            id: category_id(category),
            label: category.label(),
            kinds: category.kind_count(),
            examples: category.example_count(),
        })
        .collect();
    let kinds = kinds::kinds(None)
        .map(|kind| {
            let ui = kinds::ui(kind);
            KindEntry {
                id: kind_id(kind),
                label: kind.label(),
                chip: (ui.chip)(),
                detail: (ui.detail)(),
                category: category_id(ui.category),
                sketch: sketch_of(kind),
            }
        })
        .collect();
    let examples = kinds::examples(None)
        .map(|template| {
            let ui = kinds::ui(template.kind);
            ExampleEntry {
                id: template.id(),
                label: template.label(),
                detail: template.detail(),
                kind: kind_id(template.kind),
                chip: (ui.chip)(),
                category: category_id(ui.category),
            }
        })
        .collect();
    let documents = cardinal_paper::builtin_templates_shared(cardinal_i18n::language())
        .iter()
        .filter_map(|template| template.as_ref().ok())
        .map(|template| DocumentEntry {
            id: template.slug.clone(),
            label: template.title.clone(),
            detail: template.description.clone(),
            category: kinds::document_category(&template.category),
            blank: template.slug == cardinal_paper::labels::BLANK_TEMPLATE,
        })
        .collect();
    Catalog {
        categories,
        kinds,
        examples,
        documents,
    }
}

fn written(project: &Project) -> Result<String, String> {
    format::write(project).map_err(|error| error.to_string())
}

/// A new file holding the example `id`, named after it.
pub fn example_text(id: &str) -> Result<String, String> {
    let template = Template::named(id).ok_or_else(|| id.to_string())?;
    let mut project = Project::new(template.label());
    project.add_model(template.build());
    written(&project)
}

/// A new file holding a document from the bundled template `slug`.
pub fn document_text(slug: &str) -> Result<String, String> {
    let all = cardinal_paper::builtin_templates_shared(cardinal_i18n::language());
    let template = all
        .iter()
        .filter_map(|template| template.as_ref().ok())
        .find(|template| template.slug == slug)
        .ok_or_else(|| slug.to_string())?;
    let name = if template.name.is_empty() {
        &template.title
    } else {
        &template.name
    };
    let mut project = Project::new(name.as_str());
    project
        .papers
        .push(template.paper(ModelId("m1".into()), name.as_str()));
    written(&project)
}

/// Page 1 of the document from template `slug` as SVG, as the desktop draws its card on the start screen: on the
/// dark sheet when `dark`.
pub fn document_cover_svg(slug: &str, dark: bool, today: Date) -> Result<String, String> {
    let text = document_text(slug)?;
    let mut library = Library::open(text.as_bytes())?;
    let laid = library.lay_out("m1", dark, today);
    let cover = laid.and_then(|_| library.page(0).ok_or_else(|| slug.to_string()));
    cardinal_paper::forget_layouts();
    cover
}

/// The file `name` read into one `.cardinal` text per document it holds. A file of another tool is called what the
/// file is, whatever its pages are called inside.
pub fn import_of(name: &str, bytes: Vec<u8>) -> Result<Vec<Imported>, String> {
    let path = std::path::Path::new(name);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(kind) = kind_of(name) {
        let project = read_text_file(kind, name, bytes).map_err(|error| format!("{error:#}"))?;
        return Ok(vec![Imported {
            text: renamed_text(&written(&project)?, &stem)?,
            warnings: Vec::new(),
        }]);
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("");
    let format = registry()
        .detect(&bytes, extension)
        .ok_or_else(|| tr!("phone.open_unreadable").to_string())?;
    let opened = format.read(&bytes, &stem)?;
    let single = opened.len() == 1;
    opened
        .into_iter()
        .map(|opened| {
            let text = written(&opened.project)?;
            let (text, warnings) = match opened.origin {
                Origin::Own => (text, Vec::new()),
                Origin::Picture => (text, Vec::new()),
                Origin::Imported { warnings, .. } if single => {
                    (renamed_text(&text, &stem)?, warnings)
                }
                Origin::Imported { warnings, .. } => (text, warnings),
            };
            Ok(Imported { text, warnings })
        })
        .collect()
}

fn diagram_of<'a>(project: &'a Project, model: &str) -> Option<&'a Diagram> {
    project
        .models
        .iter()
        .find(|entry| entry.id.0 == model)
        .or_else(|| project.models.first())
        .map(|entry| &entry.diagram)
}

fn read_project(bytes: &[u8]) -> Result<Project, String> {
    let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
    format::read(text).map_err(|error| error.to_string())
}

fn format_name(id: &str) -> String {
    registry()
        .by_id(id)
        .map(|format| format.name())
        .unwrap_or_else(|| id.to_string())
}

/// The formats diagram `model` of the `.cardinal` file `bytes` saves to: Cardinal's own, draw.io, Excalidraw, the
/// pictures and the text formats of its kind. PNG is drawn by the browser from the SVG.
pub fn exports_of(bytes: &[u8], model: &str) -> Result<Vec<Export>, String> {
    let project = read_project(bytes)?;
    let kind = diagram_of(&project, model).map(|diagram| diagram.kind);
    let mut all = vec![
        Export {
            id: cardinal_formats::NATIVE_ID.into(),
            label: format_name(cardinal_formats::NATIVE_ID),
            ext: format::EXTENSION.into(),
        },
        Export {
            id: "svg".into(),
            label: tr!("menu.export_svg").trim_end_matches('…').into(),
            ext: "svg".into(),
        },
        Export {
            id: "png".into(),
            label: tr!("menu.export_png").trim_end_matches('…').into(),
            ext: "png".into(),
        },
    ];
    if kind.is_some() {
        for id in ["drawio", "excalidraw"] {
            let Some(format) = registry().by_id(id) else {
                continue;
            };
            all.push(Export {
                id: id.into(),
                label: format.name(),
                ext: format.extensions().first().cloned().unwrap_or_default(),
            });
        }
    }
    all.extend(
        TextExport::all(kind)
            .into_iter()
            .enumerate()
            .map(|(i, export)| Export {
                id: format!("text-{i}"),
                label: export.label(),
                ext: export.ext().into(),
            }),
    );
    Ok(all)
}

/// `diagram` as an SVG drawn in the light theme, on white or see-through, as the desktop's image export draws it.
fn picture(diagram: &Diagram, transparent: bool) -> String {
    let paper = (!transparent).then_some("#ffffff");
    cardinal_scene::svg::svg(diagram, palette(false), paper, "", "", None)
}

/// Diagram `model` of the `.cardinal` file `bytes` as an SVG picture, on white or see-through.
pub fn image_of(bytes: &[u8], model: &str, transparent: bool) -> Result<String, String> {
    let project = read_project(bytes)?;
    let diagram =
        diagram_of(&project, model).ok_or_else(|| tr!("phone.open_unreadable").to_string())?;
    Ok(picture(diagram, transparent))
}

/// Diagram `model` of the `.cardinal` file `bytes` in the format `id` of [`exports_of`]. SVG is drawn on white in
/// the light theme, as the desktop's export is.
pub fn export_bytes(bytes: &[u8], model: &str, id: &str) -> Result<Vec<u8>, String> {
    let project = read_project(bytes)?;
    if id == cardinal_formats::NATIVE_ID {
        return written(&project).map(String::into_bytes);
    }
    let diagram =
        diagram_of(&project, model).ok_or_else(|| tr!("phone.open_unreadable").to_string())?;
    if id == "svg" || id == "png" {
        return Ok(picture(diagram, false).into_bytes());
    }
    if let Some(index) = id.strip_prefix("text-") {
        let export = index
            .parse::<usize>()
            .ok()
            .and_then(|index| TextExport::all(Some(diagram.kind)).get(index).copied())
            .ok_or_else(|| id.to_string())?;
        return Ok(export.render(diagram, Dialect::default()).into_bytes());
    }
    let format = registry().by_id(id).ok_or_else(|| id.to_string())?;
    format
        .write(&project, diagram)
        .ok_or_else(|| id.to_string())?
}

fn js<T>(result: Result<T, String>) -> Result<T, JsError> {
    result.map_err(|error| JsError::new(&error))
}

/// JSON of the start screen: `{categories, kinds, examples, documents}`, in the active language.
#[wasm_bindgen]
pub fn catalog() -> Result<String, JsError> {
    json(&catalog_now())
}

/// The `.cardinal` text of a new file holding example `id`.
#[wasm_bindgen]
pub fn example_file(id: &str) -> Result<String, JsError> {
    js(example_text(id))
}

/// The `.cardinal` text of a new file holding a document from template `slug`.
#[wasm_bindgen]
pub fn document_from(slug: &str) -> Result<String, JsError> {
    js(document_text(slug))
}

/// Page 1 of the document from template `slug` as SVG, on the dark sheet when `dark`, dated `year`-`month`-`day`.
#[wasm_bindgen]
pub fn document_cover(
    slug: &str,
    dark: bool,
    year: i32,
    month: u8,
    day: u8,
) -> Result<String, JsError> {
    js(document_cover_svg(slug, dark, Date { year, month, day }))
}

/// JSON array of `{text, warnings}` of the documents in the file `name`, in any format the core reads.
#[wasm_bindgen]
pub fn import_file(name: &str, bytes: Vec<u8>) -> Result<String, JsError> {
    json(&js(import_of(name, bytes))?)
}

/// JSON array of the extensions, without the dot, of every file the core opens.
#[wasm_bindgen]
pub fn readable_extensions() -> Result<String, JsError> {
    json(&cardinal_formats::readable_extensions())
}

/// JSON array of `{id, label, ext}` of the formats diagram `model` of the `.cardinal` file `bytes` saves to.
#[wasm_bindgen]
pub fn export_formats(bytes: &[u8], model: &str) -> Result<String, JsError> {
    json(&js(exports_of(bytes, model))?)
}

/// The bytes of diagram `model` of the `.cardinal` file `bytes` in format `id`; PNG comes as the SVG to draw.
#[wasm_bindgen]
pub fn export_diagram(bytes: &[u8], model: &str, id: &str) -> Result<Vec<u8>, JsError> {
    js(export_bytes(bytes, model, id))
}

/// Diagram `model` of the `.cardinal` file `bytes` as an SVG picture, on white or see-through; PNG is drawn from it.
#[wasm_bindgen]
pub fn export_image(bytes: &[u8], model: &str, transparent: bool) -> Result<String, JsError> {
    js(image_of(bytes, model, transparent))
}

/// JSON array of `{id, label, accent, hover, on, wash, text, danger}` of the accents, for the dark or light theme.
#[wasm_bindgen]
pub fn accent_swatches(dark: bool) -> Result<String, JsError> {
    json(&swatches(dark))
}

/// The accent id the stored setting `id` stands for.
#[wasm_bindgen]
pub fn accent_named(id: &str) -> String {
    accent_id(id).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(path: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn accents_come_in_both_themes_and_old_names_still_resolve() {
        let light = swatches(false);
        assert_eq!(light.len(), swatches(true).len());
        assert_eq!(light[0].accent, "#C41E3A");
        assert_eq!(accent_id("petroleo"), "teal");
        assert_eq!(accent_id("nothing"), "cardinal");
        assert!(light.iter().any(|swatch| swatch.danger.is_some()));
    }

    #[test]
    fn the_catalog_counts_every_kind_and_example_once() {
        let catalog = catalog_now();
        assert_eq!(catalog.kinds.len(), DiagramKind::ALL.len());
        assert_eq!(catalog.examples.len(), Template::ALL.len());
        let kinds: usize = catalog
            .categories
            .iter()
            .map(|category| category.kinds)
            .sum();
        let examples: usize = catalog
            .categories
            .iter()
            .map(|category| category.examples)
            .sum();
        assert_eq!(
            (kinds, examples),
            (catalog.kinds.len(), catalog.examples.len())
        );
        assert!(catalog
            .kinds
            .iter()
            .all(|kind| !kind.sketch.strokes.is_empty()));
        assert!(!catalog.documents.is_empty());
    }

    #[test]
    fn every_example_and_document_template_opens() {
        for template in Template::ALL {
            let text = example_text(template.id()).unwrap();
            assert!(
                format::read(&text).unwrap().models.len() == 1,
                "{template:?}"
            );
        }
        for document in catalog_now().documents {
            let text = document_text(&document.id).unwrap();
            assert_eq!(
                format::read(&text).unwrap().papers.len(),
                1,
                "{}",
                document.id
            );
        }
        assert!(example_text("no_such_example").is_err());
    }

    #[test]
    fn a_document_cover_is_its_first_page_in_either_theme() {
        let today = Date {
            year: 2027,
            month: 1,
            day: 1,
        };
        let slug = catalog_now()
            .documents
            .into_iter()
            .find(|document| !document.blank)
            .unwrap()
            .id;
        let light = document_cover_svg(&slug, false, today).unwrap();
        let dark = document_cover_svg(&slug, true, today).unwrap();
        assert!(light.starts_with("<svg") || light.starts_with("<?xml"));
        assert_ne!(light, dark);
        assert!(document_cover_svg("no-such-template", false, today).is_err());
    }

    #[test]
    fn files_of_other_tools_open_as_cardinal_files_named_after_the_file() {
        let sql = b"create table cliente (id int primary key, nome text);".to_vec();
        let opened = import_of("loja.sql", sql).unwrap();
        let project = format::read(&opened[0].text).unwrap();
        assert_eq!(project.name, "loja");
        assert_eq!(project.models[0].diagram.kind, DiagramKind::Logical);
        let mermaid = b"flowchart TD\n  A[Start] --> B[End]\n".to_vec();
        let opened = import_of("fluxo.mmd", mermaid).unwrap();
        assert_eq!(format::read(&opened[0].text).unwrap().models.len(), 1);
        let brmodelo = fixture("crates/cardinal-brmodelo/fixtures/conceitual_pessoa.brM3");
        let opened = import_of("conceitual_pessoa.brM3", brmodelo).unwrap();
        let project = format::read(&opened[0].text).unwrap();
        assert_eq!(project.models[0].diagram.kind, DiagramKind::Conceptual);
        assert!(import_of("nothing.txt", b"hello".to_vec()).is_err());
    }

    #[test]
    fn a_diagram_exports_to_every_format_it_offers() {
        let text = example_text(Template::ALL[0].id()).unwrap();
        let bytes = text.as_bytes();
        let all = exports_of(bytes, "").unwrap();
        for id in ["cardinal", "svg", "png", "drawio", "excalidraw"] {
            assert!(all.iter().any(|export| export.id == id), "{id}");
        }
        for export in &all {
            let out = export_bytes(bytes, "", &export.id).unwrap();
            assert!(!out.is_empty(), "{}", export.id);
        }
        let drawio = export_bytes(bytes, "", "drawio").unwrap();
        let back = import_of("again.drawio", drawio).unwrap();
        assert!(!format::read(&back[0].text).unwrap().models.is_empty());
        assert!(export_bytes(bytes, "", "text-999").is_err());
        let white = image_of(bytes, "", false).unwrap();
        let clear = image_of(bytes, "", true).unwrap();
        assert!(white.contains("#ffffff") && white.len() > clear.len());
    }
}
