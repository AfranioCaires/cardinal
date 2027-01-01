//! What the wide web app's shell needs from the core: the start screen's kinds, examples and document templates,
//! opening the files of other tools, and exporting to the formats the core writes.

use cardinal_core::codec::escape_xml;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::space::SpaceManifest;
use cardinal_core::text::fold;
use cardinal_core::{describe, format, layout, Diagram, DiagramKind, ElementId};
use cardinal_editor::kinds::{self, sketch, sketch_extent, Category, Mark};
use cardinal_editor::templates::Template;
use cardinal_formats::embed::{self, Payload};
use cardinal_formats::exports::TextExport;
use cardinal_formats::imports::{kind_of, read_text_file};
use cardinal_formats::{registry, Origin};
use cardinal_i18n::tr;
use cardinal_scene::{accents, glyphs, themes, Palette};
use cardinal_sql::Dialect;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::home::{kind_id, kind_named, renamed_text};
use super::{css as rgba, json, Library};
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
    /// The tool the file came from, as the desktop's message names it; none for Cardinal's own files.
    label: Option<String>,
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

/// The accents theme family `family` offers, dressed for the dark or the light theme.
pub fn swatches(family: &str, dark: bool) -> Vec<Swatch> {
    themes::family(family)
        .accents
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

/// The accent id `id` stands for in theme family `family`, as the settings file may spell it; the family's first
/// accent for an unknown one.
pub fn accent_id(family: &str, id: &str) -> &'static str {
    themes::family(family).accent(id).id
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
            label: None,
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
            let (text, label, warnings) = match opened.origin {
                Origin::Own | Origin::Picture => (text, None, Vec::new()),
                Origin::Imported {
                    label, warnings, ..
                } if single => (renamed_text(&text, &stem)?, Some(label), warnings),
                Origin::Imported {
                    label, warnings, ..
                } => (text, Some(label), warnings),
            };
            Ok(Imported {
                text,
                label,
                warnings,
            })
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

/// What an image export of a diagram covers and how it looks, as the desktop's export dialog sets it.
#[derive(Clone, Debug, Default)]
pub struct Picture {
    /// Elements to draw, with everything attached to them; empty draws the whole diagram.
    pub only: Vec<ElementId>,
    /// Leaves the background out instead of painting it white.
    pub transparent: bool,
    /// Stores the drawn part inside the file, so Cardinal and draw.io open it as an editable diagram.
    pub embed: bool,
}

/// The part of `diagram` an export of `only` draws: those elements and everything attached to them, or all of it.
fn part(diagram: &Diagram, only: &[ElementId]) -> Diagram {
    let mut part = diagram.clone();
    if !only.is_empty() {
        let keep = layout::closure(diagram, only);
        part.elements.retain(|element| keep.contains(&element.id));
    }
    part
}

/// The part of `whole` that `options` selects as an SVG in the default light theme, whatever theme the app shows,
/// titled with its outline for screen readers, as the desktop's image export draws it.
fn picture(whole: &Diagram, options: &Picture) -> String {
    let diagram = &part(whole, &options.only);
    let (content, metadata) = if options.embed {
        embed::svg_parts(&Payload::of(diagram))
    } else {
        (String::new(), String::new())
    };
    let outline = describe::outline(diagram);
    let content =
        format!("{content} role=\"img\" aria-labelledby=\"cardinal-title cardinal-desc\"");
    let metadata = format!(
        "<title id=\"cardinal-title\">{}</title>\n<desc id=\"cardinal-desc\">{}</desc>\n{metadata}",
        escape_xml(&outline.alt),
        escape_xml(&outline.to_text())
    );
    let paper = (!options.transparent).then_some("#ffffff");
    cardinal_scene::svg::svg(diagram, Palette::light(), paper, &content, &metadata, None)
}

/// Diagram `model` of the `.cardinal` file `bytes` as an SVG picture of what `options` selects.
pub fn image_of(bytes: &[u8], model: &str, options: &Picture) -> Result<String, String> {
    let project = read_project(bytes)?;
    let diagram =
        diagram_of(&project, model).ok_or_else(|| tr!("phone.open_unreadable").to_string())?;
    Ok(picture(diagram, options))
}

/// The PNG `png` with the part of diagram `model` of the `.cardinal` file `bytes` that `only` selects stored inside,
/// as the desktop's export with the editable diagram included writes it.
pub fn png_with_diagram(
    png: &[u8],
    bytes: &[u8],
    model: &str,
    only: &[ElementId],
) -> Result<Vec<u8>, String> {
    let project = read_project(bytes)?;
    let diagram =
        diagram_of(&project, model).ok_or_else(|| tr!("phone.open_unreadable").to_string())?;
    Ok(embed::png_embed(png, &Payload::of(&part(diagram, only))))
}

/// Diagram `model` of the `.cardinal` file `bytes` in the format `id` of [`exports_of`]. SVG is drawn on white in
/// the light theme, and text in the project's SQL dialect, as the desktop's export is.
pub fn export_bytes(bytes: &[u8], model: &str, id: &str) -> Result<Vec<u8>, String> {
    let project = read_project(bytes)?;
    if id == cardinal_formats::NATIVE_ID {
        return written(&project).map(String::into_bytes);
    }
    let diagram =
        diagram_of(&project, model).ok_or_else(|| tr!("phone.open_unreadable").to_string())?;
    if id == "svg" || id == "png" {
        return Ok(picture(diagram, &Picture::default()).into_bytes());
    }
    if let Some(index) = id.strip_prefix("text-") {
        let export = index
            .parse::<usize>()
            .ok()
            .and_then(|index| TextExport::all(Some(diagram.kind)).get(index).copied())
            .ok_or_else(|| id.to_string())?;
        let dialect = cardinal_editor::sql::code_dialect(&project.settings);
        return Ok(export.render(diagram, dialect).into_bytes());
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
pub fn export_image(
    bytes: &[u8],
    model: &str,
    only: &str,
    transparent: bool,
    embed: bool,
) -> Result<String, JsError> {
    let options = Picture {
        only: ids(only)?,
        transparent,
        embed,
    };
    js(image_of(bytes, model, &options))
}

/// The ids in JSON array `text`; none for an empty text.
fn ids(text: &str) -> Result<Vec<ElementId>, JsError> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(|error| JsError::new(&error.to_string()))
}

/// The PNG `png` with the part of diagram `model` of the `.cardinal` file `bytes` that the ids in JSON array `only`
/// select stored inside, so Cardinal and draw.io open the picture as an editable diagram.
#[wasm_bindgen]
pub fn embed_in_png(png: &[u8], bytes: &[u8], model: &str, only: &str) -> Result<Vec<u8>, JsError> {
    js(png_with_diagram(png, bytes, model, &ids(only)?))
}

/// JSON array of `{family, dark, name, sheet, edge, accent}`: the themes of the settings' select, light then dark.
#[wasm_bindgen]
pub fn theme_list() -> Result<String, JsError> {
    json(&themes())
}

/// The accent theme family `family` keeps when chosen with accent `accent`.
#[wasm_bindgen]
pub fn theme_accent(family: &str, accent: &str) -> String {
    family_accent(family, accent).to_string()
}

/// JSON array of `[variable, value]`: the stylesheet tokens theme family `family` with `accent` changes, in one mode.
/// It also makes every scene drawn from now on take that family's colours.
#[wasm_bindgen]
pub fn set_theme(family: &str, accent: &str, dark: bool) -> Result<String, JsError> {
    super::THEME.with_borrow_mut(|theme| *theme = (family.to_string(), accent.to_string()));
    json(&theme_tokens(family, accent, dark))
}

/// JSON array of `{id, label}`: the SQL dialects a new project can start with.
#[wasm_bindgen]
pub fn sql_dialects() -> Result<String, JsError> {
    json(&dialects())
}

/// JSON array of `{label, entries: [[action, keys]]}`: the shortcuts page's areas for the search `query`.
#[wasm_bindgen]
pub fn shortcut_list(query: &str) -> Result<String, JsError> {
    json(&shortcuts(query))
}

/// A theme family as the settings' theme select lists it, in one mode: its name and the colours of its swatch.
#[derive(Serialize, Debug)]
pub struct Theme {
    family: &'static str,
    dark: bool,
    name: String,
    sheet: String,
    edge: String,
    accent: String,
}

/// The themes the settings offer: every family light, then every family dark, as the desktop's select lists them.
pub fn themes() -> Vec<Theme> {
    [false, true]
        .into_iter()
        .flat_map(|dark| {
            themes::FAMILIES.iter().map(move |family| {
                let neutrals = family.neutrals(dark);
                let accent = family.accents.first().map_or(neutrals.accent, |def| {
                    cardinal_scene::rgb(if dark {
                        def.dark.accent
                    } else {
                        def.light.accent
                    })
                });
                Theme {
                    family: family.id,
                    dark,
                    name: if dark {
                        tr!("settings.theme_dark", name = family.name)
                    } else {
                        family.name.to_string()
                    },
                    sheet: rgba(neutrals.sheet),
                    edge: rgba(neutrals.hairline_strong),
                    accent: rgba(accent),
                }
            })
        })
        .collect()
}

/// The accent the family `family` keeps when it is chosen with `accent`: `accent` if the family has it, else its
/// first, as the desktop does on a change of theme.
pub fn family_accent(family: &str, accent: &str) -> &'static str {
    themes::family(family).accent(accent).id
}

/// The stylesheet tokens that theme family `family` with accent `accent` changes from the stylesheet's own (the
/// Cardinal family with its first accent), as (CSS variable, value) pairs: none for the default, only the accent's for
/// another Cardinal accent, all of them for another family.
pub fn theme_tokens(family: &str, accent: &str, dark: bool) -> Vec<(&'static str, String)> {
    let chosen = themes::family(family);
    let colors = chosen.resolve(dark, accent);
    let first = chosen.accents.first().map(|def| def.id);
    let default = std::ptr::eq(chosen, &themes::FAMILIES[0]);
    if default && first == Some(chosen.accent(accent).id) {
        return Vec::new();
    }
    let accent_tokens = [
        ("--accent", colors.accent),
        ("--accent-hover", colors.accent_hover),
        ("--accent-text", colors.accent_text),
        ("--on-accent", colors.on_accent),
        ("--accent-wash", colors.accent_wash),
        ("--danger", colors.danger),
        ("--danger-wash", colors.danger_wash),
    ];
    let neutral_tokens = [
        ("--chrome", colors.chrome),
        ("--panel", colors.panel),
        ("--raised", colors.raised),
        ("--floating", colors.raised),
        ("--recessed", colors.recessed),
        ("--desk", colors.recessed),
        ("--hover", colors.hover),
        ("--selected", colors.selected),
        ("--pressed", colors.pressed),
        ("--hairline", colors.hairline),
        ("--hairline-strong", colors.hairline_strong),
        ("--handle", colors.hairline_strong),
        ("--border-hover", colors.border_hover),
        ("--text", colors.text),
        ("--text-muted", colors.text_muted),
        ("--text-faint", colors.text_faint),
        ("--primary", colors.text),
        ("--primary-hover", colors.primary_hover),
        ("--on-primary", colors.on_primary),
        ("--warning", colors.warning),
        ("--warning-wash", colors.warning_wash),
        ("--ink", colors.ink),
        ("--ink-muted", colors.ink_muted),
        ("--grid", colors.grid),
        ("--shape-fill", colors.shape_fill),
        ("--sheet", colors.sheet),
    ];
    let neutrals = if default {
        &[][..]
    } else {
        &neutral_tokens[..]
    };
    accent_tokens
        .iter()
        .chain(neutrals)
        .map(|(name, color)| (*name, rgba(*color)))
        .collect()
}

/// A SQL dialect as the settings' select lists it: the name the settings file stores and the label shown.
#[derive(Serialize, Debug)]
pub struct DialectName {
    id: &'static str,
    label: &'static str,
}

/// Every SQL dialect a new project can start with, in the desktop's order.
pub fn dialects() -> Vec<DialectName> {
    Dialect::ALL
        .iter()
        .map(|dialect| DialectName {
            id: dialect.name(),
            label: dialect.label(),
        })
        .collect()
}

/// One area of the shortcuts page: its heading and its (action, keys) rows.
#[derive(Serialize, Debug)]
pub struct ShortcutArea {
    label: &'static str,
    entries: Vec<(String, String)>,
}

/// Every action with a shortcut: its area id, its name and its first key, in the desktop keymap's order
/// (`crates/cardinal/src/workspace/actions.rs`, which this mirrors).
fn keymap() -> Vec<(&'static str, String, &'static str)> {
    vec![
        (
            "general",
            tr!(
                "palette.new_diagram_kind",
                kind = DiagramKind::Conceptual.label()
            ),
            "ctrl-n",
        ),
        (
            "general",
            tr!(
                "palette.new_diagram_kind",
                kind = DiagramKind::Logical.label()
            ),
            "ctrl-shift-n",
        ),
        ("general", tr!("settings.keys.open").to_string(), "ctrl-o"),
        ("general", tr!("settings.keys.save").to_string(), "ctrl-s"),
        ("general", tr!("menu.save_as").to_string(), "ctrl-shift-s"),
        ("general", tr!("menu.close_tab").to_string(), "ctrl-w"),
        ("editing", tr!("settings.keys.undo").to_string(), "ctrl-z"),
        ("editing", tr!("settings.keys.redo").to_string(), "ctrl-y"),
        ("editing", tr!("settings.keys.copy").to_string(), "ctrl-c"),
        ("editing", tr!("menu.cut").to_string(), "ctrl-x"),
        ("editing", tr!("settings.keys.paste").to_string(), "ctrl-v"),
        (
            "editing",
            tr!("settings.keys.duplicate").to_string(),
            "ctrl-d",
        ),
        (
            "editing",
            tr!("menu.copy_style").to_string(),
            "ctrl-shift-c",
        ),
        (
            "editing",
            tr!("menu.paste_style").to_string(),
            "ctrl-shift-v",
        ),
        (
            "document",
            tr!("settings.keys.paste_plain").to_string(),
            "ctrl-shift-v",
        ),
        ("document", tr!("settings.keys.indent").to_string(), "tab"),
        (
            "document",
            tr!("settings.keys.outdent").to_string(),
            "shift-tab",
        ),
        ("editing", tr!("menu.lock").to_string(), "ctrl-alt-l"),
        ("editing", tr!("menu.group").to_string(), "ctrl-g"),
        ("editing", tr!("menu.ungroup").to_string(), "ctrl-shift-u"),
        ("editing", tr!("menu.select_all").to_string(), "ctrl-a"),
        ("editing", tr!("settings.keys.delete").to_string(), "delete"),
        ("canvas", tr!("settings.keys.zoom_in").to_string(), "="),
        ("canvas", tr!("settings.keys.zoom_out").to_string(), "-"),
        ("canvas", tr!("settings.keys.fit").to_string(), "shift-1"),
        (
            "canvas",
            tr!("settings.keys.zoom_reset").to_string(),
            "shift-0",
        ),
        (
            "general",
            tr!("settings.keys.interface_bigger").to_string(),
            "ctrl-=",
        ),
        (
            "general",
            tr!("settings.keys.interface_smaller").to_string(),
            "ctrl--",
        ),
        (
            "general",
            tr!("settings.keys.interface_actual").to_string(),
            "ctrl-0",
        ),
        ("canvas", tr!("menu.organize").to_string(), "ctrl-l"),
        (
            "canvas",
            tr!("settings.keys.tidy").to_string(),
            "ctrl-shift-l",
        ),
        (
            "general",
            tr!("settings.keys.palette").to_string(),
            "ctrl-k",
        ),
        ("general", tr!("palette.settings").to_string(), "ctrl-,"),
        ("general", tr!("settings.keys.menu").to_string(), "f10"),
        ("general", tr!("settings.keys.find").to_string(), "ctrl-f"),
        ("general", tr!("palette.find_replace").to_string(), "ctrl-h"),
        (
            "canvas",
            tr!("settings.keys.side_panel").to_string(),
            "ctrl-\\",
        ),
        (
            "canvas",
            tr!("settings.keys.tool_names").to_string(),
            "ctrl-shift-b",
        ),
        (
            "general",
            tr!("settings.keys.primary").to_string(),
            "ctrl-enter",
        ),
        (
            "presentation",
            tr!("slides.present.start").to_string(),
            "f5",
        ),
        (
            "presentation",
            tr!("slides.present.here").to_string(),
            "shift-f5",
        ),
        (
            "presentation",
            tr!("slides.present.presenter").to_string(),
            "ctrl-f5",
        ),
        ("general", tr!("settings.keys.export").to_string(), "ctrl-e"),
        ("editing", tr!("menu.copy_image").to_string(), "shift-alt-c"),
        ("editing", tr!("menu.rotate_right").to_string(), "ctrl-r"),
        (
            "editing",
            tr!("menu.rotate_left").to_string(),
            "ctrl-shift-r",
        ),
        ("general", tr!("settings.keys.items").to_string(), "ctrl-p"),
        (
            "general",
            tr!("palette.project_panel").to_string(),
            "ctrl-shift-e",
        ),
        (
            "general",
            tr!("palette.show_frame_meter").to_string(),
            "ctrl-shift-f12",
        ),
        (
            "general",
            tr!("settings.keys.next_tab").to_string(),
            "ctrl-tab",
        ),
        (
            "general",
            tr!("settings.keys.prev_tab").to_string(),
            "ctrl-shift-tab",
        ),
        ("general", tr!("settings.keys.cancel").to_string(), "escape"),
        ("editing", tr!("menu.rename").to_string(), "f2"),
        ("canvas", tr!("settings.keys.sibling").to_string(), "enter"),
        ("canvas", tr!("settings.keys.child").to_string(), "tab"),
        (
            "canvas",
            tr!("settings.keys.sql_panel").to_string(),
            "ctrl-shift-q",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 1),
            "ctrl-alt-1",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 2),
            "ctrl-alt-2",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 3),
            "ctrl-alt-3",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 4),
            "ctrl-alt-4",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 5),
            "ctrl-alt-5",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 6),
            "ctrl-alt-6",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 7),
            "ctrl-alt-7",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 8),
            "ctrl-alt-8",
        ),
        (
            "general",
            tr!("settings.keys.workspace", number = 9),
            "ctrl-alt-9",
        ),
        (
            "general",
            tr!("menu.space_search").to_string(),
            "ctrl-shift-f",
        ),
        ("general", tr!("settings.keys.quit").to_string(), "alt-f4"),
        ("editing", tr!("settings.keys.bold").to_string(), "ctrl-b"),
        ("editing", tr!("settings.keys.italic").to_string(), "ctrl-i"),
        (
            "editing",
            tr!("settings.keys.underline").to_string(),
            "ctrl-u",
        ),
        (
            "document",
            tr!("settings.keys.paragraph").to_string(),
            "ctrl-alt-0",
        ),
        (
            "document",
            tr!("settings.keys.heading", level = 1),
            "ctrl-alt-1",
        ),
        (
            "document",
            tr!("settings.keys.heading", level = 2),
            "ctrl-alt-2",
        ),
        (
            "document",
            tr!("settings.keys.heading", level = 3),
            "ctrl-alt-3",
        ),
        (
            "document",
            tr!("settings.keys.numbers").to_string(),
            "ctrl-shift-7",
        ),
        (
            "document",
            tr!("settings.keys.bullets").to_string(),
            "ctrl-shift-8",
        ),
    ]
}

/// `key` as the desktop spells a shortcut, such as `Ctrl Shift S`.
fn shown(key: &str) -> String {
    let (mods, last) = match key.strip_suffix("--") {
        Some(rest) => (rest, "-"),
        None if key == "-" => ("", key),
        None => key.rsplit_once('-').unwrap_or(("", key)),
    };
    let last = match last {
        "enter" => "Enter".to_string(),
        "delete" => "Del".to_string(),
        "escape" => "Esc".to_string(),
        "backspace" => "Backspace".to_string(),
        "tab" => "Tab".to_string(),
        k => k.to_uppercase(),
    };
    mods.split('-')
        .filter(|m| !m.is_empty())
        .map(|m| {
            let mut chars = m.chars();
            chars
                .next()
                .map(|f| f.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .chain([last])
        .collect::<Vec<_>>()
        .join(" ")
}

/// The shortcuts page's areas, each with the actions whose name or keys contain `query`, ignoring case and accents; areas left
/// empty are dropped.
pub fn shortcuts(query: &str) -> Vec<ShortcutArea> {
    let query = fold(query.trim());
    let all = keymap();
    [
        ("general", tr!("settings.keys.general")),
        ("editing", tr!("settings.keys.editing")),
        ("canvas", tr!("settings.keys.canvas")),
        ("document", tr!("settings.keys.document")),
        ("presentation", tr!("settings.keys.presentation")),
    ]
    .into_iter()
    .map(|(area, label)| ShortcutArea {
        label,
        entries: all
            .iter()
            .filter(|(of, ..)| *of == area)
            .map(|(_, name, key)| (name.clone(), shown(key)))
            .filter(|(name, keys)| fold(name).contains(&query) || fold(keys).contains(&query))
            .collect(),
    })
    .filter(|area| !area.entries.is_empty())
    .collect()
}

/// The main action the title bar offers for a diagram of kind `kind` (as the file list names kinds): `toLogical`,
/// `sql`, or empty for none, as the desktop's kinds define it.
pub fn primary_of(kind: &str) -> &'static str {
    match kind_named(kind)
        .ok()
        .and_then(|kind| kinds::ui(kind).primary)
    {
        Some(kinds::Primary::ToLogical) => "toLogical",
        Some(kinds::Primary::Sql) => "sql",
        None => "",
    }
}

/// The main action of kind `kind`: `toLogical`, `sql` or empty.
#[wasm_bindgen]
pub fn primary_action(kind: &str) -> String {
    primary_of(kind).to_string()
}

/// The workspace's name in `manifest`, the text of the web's `space.json`; the default name when it has none.
pub fn space_name_of(manifest: &str) -> String {
    SpaceManifest::parse(manifest)
        .ok()
        .map(|manifest| manifest.name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| tr!("workspace.space_default_name").to_string())
}

/// `manifest` with the workspace renamed `name`, trimmed, keeping its recent files and preferences, as the desktop's
/// web build renames its one workspace.
pub fn space_renamed_to(manifest: &str, name: &str) -> Result<String, String> {
    let mut space = SpaceManifest::parse(manifest).unwrap_or_default();
    space.name = name.trim().to_string();
    space.to_text().map_err(|error| error.to_string())
}

/// The workspace's name in `manifest`, the text of `space.json`.
#[wasm_bindgen]
pub fn space_name(manifest: &str) -> String {
    space_name_of(manifest)
}

/// `manifest` with the workspace renamed `name`.
#[wasm_bindgen]
pub fn space_renamed(manifest: &str, name: &str) -> Result<String, JsError> {
    js(space_renamed_to(manifest, name))
}

/// A diagram the user saved to start new ones from, as the desktop stores it in `templates.json`.
#[derive(Serialize, Deserialize, Debug)]
struct Mine {
    name: String,
    diagram: Diagram,
}

/// The user's templates in the text of `templates.json`; none for an empty or unreadable text, as the desktop reads it.
fn mine_of(list: &str) -> Vec<Mine> {
    serde_json::from_str(list).unwrap_or_default()
}

/// One of the user's templates as the start screen's card shows it.
#[derive(Serialize, Debug)]
pub struct MineCard {
    name: String,
    kind: String,
}

/// The user's templates in `list`, the text of `templates.json`, oldest first.
pub fn mine_cards(list: &str) -> Vec<MineCard> {
    mine_of(list)
        .into_iter()
        .map(|mine| MineCard {
            name: mine.name,
            kind: kind_id(mine.diagram.kind),
        })
        .collect()
}

/// `list` with the part of diagram `model` of the `.cardinal` file `bytes` that `only` selects added as a template,
/// named after the diagram or its kind, as the desktop's Save as template does; with the name it took.
pub fn mine_added(
    list: &str,
    bytes: &[u8],
    model: &str,
    only: &[ElementId],
) -> Result<(String, String), String> {
    let project = read_project(bytes)?;
    let diagram =
        diagram_of(&project, model).ok_or_else(|| tr!("phone.open_unreadable").to_string())?;
    let name = if diagram.name.trim().is_empty() {
        diagram.kind.label().to_string()
    } else {
        diagram.name.clone()
    };
    let mut all = mine_of(list);
    all.push(Mine {
        name: name.clone(),
        diagram: part(diagram, only),
    });
    let text = serde_json::to_string(&all).map_err(|error| error.to_string())?;
    Ok((text, name))
}

/// `list` without its template `index`.
pub fn mine_removed(list: &str, index: usize) -> Result<String, String> {
    let mut all = mine_of(list);
    if index < all.len() {
        all.remove(index);
    }
    serde_json::to_string(&all).map_err(|error| error.to_string())
}

/// A new file holding a copy of template `index` of `list`, named after it.
pub fn mine_text(list: &str, index: usize) -> Result<String, String> {
    let mine = mine_of(list)
        .into_iter()
        .nth(index)
        .ok_or_else(|| index.to_string())?;
    let mut project = Project::new(mine.name.as_str());
    project.add_model(mine.diagram);
    written(&project)
}

/// JSON array of `{name, kind}`: the user's templates in `list`, the text of `templates.json`.
#[wasm_bindgen]
pub fn template_cards(list: &str) -> Result<String, JsError> {
    json(&mine_cards(list))
}

/// JSON `[list, name]`: `list` with a template of what the ids in JSON array `only` select of diagram `model` of
/// `bytes` (all of it when empty), and the template's name.
#[wasm_bindgen]
pub fn template_added(
    list: &str,
    bytes: &[u8],
    model: &str,
    only: &str,
) -> Result<String, JsError> {
    json(&js(mine_added(list, bytes, model, &ids(only)?))?)
}

/// `list` without its template `index`.
#[wasm_bindgen]
pub fn template_removed(list: &str, index: usize) -> Result<String, JsError> {
    js(mine_removed(list, index))
}

/// The text of a new `.cardinal` file made from template `index` of `list`.
#[wasm_bindgen]
pub fn template_file(list: &str, index: usize) -> Result<String, JsError> {
    js(mine_text(list, index))
}

/// JSON array of `{id, label, accent, hover, on, wash, text, danger}` of the accents of theme family `family`, for
/// the dark or light theme.
#[wasm_bindgen]
pub fn accent_swatches(family: &str, dark: bool) -> Result<String, JsError> {
    json(&swatches(family, dark))
}

/// The accent id the stored setting `id` stands for in theme family `family`.
#[wasm_bindgen]
pub fn accent_named(family: &str, id: &str) -> String {
    accent_id(family, id).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(path: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn accents_come_in_both_themes_and_old_names_still_resolve() {
        let light = swatches("cardinal", false);
        assert_eq!(light.len(), swatches("cardinal", true).len());
        assert_eq!(light[0].accent, "#C41E3A");
        assert_eq!(accent_id("cardinal", "petroleo"), "teal");
        assert_eq!(accent_id("cardinal", "nothing"), "cardinal");
        assert_eq!(swatches("nothing", false).len(), light.len());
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
    fn a_dark_document_cover_is_drawn_on_the_chosen_familys_panel() {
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
        assert_eq!(
            crate::dark_sheet(),
            cardinal_paper::labels::DARK_SHEET.to_lowercase()
        );
        let plain = document_cover_svg(&slug, true, today).unwrap();
        crate::THEME.with_borrow_mut(|theme| *theme = ("solarized".to_string(), String::new()));
        let panel = crate::dark_sheet();
        assert_ne!(panel, cardinal_paper::labels::DARK_SHEET.to_lowercase());
        let solarized = document_cover_svg(&slug, true, today).unwrap();
        assert_ne!(plain, solarized);
        assert!(solarized.to_lowercase().contains(&panel));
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
        assert!(opened[0]
            .label
            .as_deref()
            .is_some_and(|label| label.starts_with("brModelo 3")));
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
        let white = image_of(bytes, "", &Picture::default()).unwrap();
        let clear = image_of(
            bytes,
            "",
            &Picture {
                transparent: true,
                ..Picture::default()
            },
        )
        .unwrap();
        assert!(white.contains("#ffffff") && white.len() > clear.len());
    }

    fn first_element(bytes: &[u8]) -> ElementId {
        let project = read_project(bytes).unwrap();
        project.models[0].diagram.elements[0].id
    }

    #[test]
    fn an_image_of_the_selection_draws_less_and_an_embedded_one_opens_again() {
        let text = example_text(Template::ALL[0].id()).unwrap();
        let bytes = text.as_bytes();
        let whole = image_of(bytes, "", &Picture::default()).unwrap();
        let only = vec![first_element(bytes)];
        let some = image_of(
            bytes,
            "",
            &Picture {
                only: only.clone(),
                ..Picture::default()
            },
        )
        .unwrap();
        assert!(some.len() < whole.len());
        assert!(embed::extract(whole.as_bytes()).is_none());
        let embedded = image_of(
            bytes,
            "",
            &Picture {
                embed: true,
                ..Picture::default()
            },
        )
        .unwrap();
        assert!(embed::extract(embedded.as_bytes()).is_some());
        let png = fixture("crates/cardinal/assets/logo/cardinal-icon-16.png");
        let with = png_with_diagram(&png, bytes, "", &only).unwrap();
        assert!(with.len() > png.len());
        assert!(embed::extract(&with).is_some());
    }

    #[test]
    fn a_text_export_writes_sql_in_the_project_dialect() {
        let text = example_text(Template::ALL[0].id()).unwrap();
        let mut project = format::read(&text).unwrap();
        project.settings.insert(
            cardinal_editor::sql::DIALECT_KEY.to_string(),
            serde_json::Value::String(Dialect::MySql.name().to_string()),
        );
        let mysql = written(&project).unwrap();
        let texts = |bytes: &[u8]| {
            exports_of(bytes, "")
                .unwrap()
                .into_iter()
                .filter(|export| export.id.starts_with("text-"))
                .map(|export| export_bytes(bytes, "", &export.id).unwrap())
                .collect::<Vec<_>>()
        };
        assert_ne!(texts(mysql.as_bytes()), texts(text.as_bytes()));
    }

    #[test]
    fn themes_list_every_family_light_then_dark_and_recolour_the_stylesheet() {
        let all = themes();
        assert_eq!(all.len(), 2 * themes::FAMILIES.len());
        assert!(!all[0].dark && all[all.len() - 1].dark);
        assert_ne!(all[0].name, all[themes::FAMILIES.len()].name);
        assert!(theme_tokens("cardinal", "cardinal", false).is_empty());
        let teal = theme_tokens("cardinal", "teal", true);
        assert!(teal.iter().all(|(name, _)| !name.starts_with("--chrome")));
        assert!(teal.iter().any(|(name, _)| *name == "--accent"));
        let solarized = theme_tokens("solarized", "", false);
        assert!(solarized.iter().any(|(name, _)| *name == "--chrome"));
        assert_eq!(
            family_accent("solarized", "cardinal"),
            themes::family("solarized").accents[0].id
        );
        assert_eq!(family_accent("cardinal", "teal"), "teal");
    }

    #[test]
    fn the_default_theme_draws_scenes_as_before() {
        assert_eq!(crate::palette(false), Palette::light());
        assert_eq!(crate::palette(true), Palette::dark());
    }

    #[test]
    fn dialects_and_shortcuts_come_as_the_desktop_lists_them() {
        assert_eq!(dialects().len(), Dialect::ALL.len());
        let all = shortcuts("");
        assert_eq!(all.len(), 5);
        assert_eq!(
            all.iter().map(|area| area.entries.len()).sum::<usize>(),
            keymap().len()
        );
        assert_eq!(shown("ctrl-shift-s"), "Ctrl Shift S");
        assert_eq!(shown("ctrl--"), "Ctrl -");
        assert_eq!(shown("delete"), "Del");
        let found = shortcuts("ctrl shift s");
        assert!(found
            .iter()
            .all(|area| area.entries.iter().all(|(_, keys)| keys == "Ctrl Shift S")));
        assert!(shortcuts("no such shortcut at all").is_empty());
    }

    #[test]
    fn templates_are_saved_listed_opened_and_removed() {
        let text = example_text(Template::ALL[0].id()).unwrap();
        let bytes = text.as_bytes();
        let (list, name) = mine_added("", bytes, "", &[]).unwrap();
        let (list, _) = mine_added(&list, bytes, "", &[first_element(bytes)]).unwrap();
        let cards = mine_cards(&list);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].name, name);
        let opened = format::read(&mine_text(&list, 1).unwrap()).unwrap();
        assert!(
            opened.models[0].diagram.elements.len()
                < read_project(bytes).unwrap().models[0]
                    .diagram
                    .elements
                    .len()
        );
        assert!(mine_text(&list, 9).is_err());
        assert_eq!(mine_cards(&mine_removed(&list, 0).unwrap()).len(), 1);
        assert!(mine_cards("not json").is_empty());
    }

    #[test]
    fn the_title_bar_offers_the_main_action_of_each_kind() {
        assert_eq!(primary_of("conceptual"), "toLogical");
        assert_eq!(primary_of("logical"), "sql");
        assert_eq!(primary_of("flowchart"), "");
        assert_eq!(primary_of("nothing"), "");
    }

    #[test]
    fn the_workspace_keeps_its_recent_files_when_renamed() {
        assert_eq!(space_name_of(""), tr!("workspace.space_default_name"));
        let mut space = SpaceManifest::new("Casa");
        space.prefs = Default::default();
        let text = space.to_text().unwrap();
        assert_eq!(space_name_of(&text), "Casa");
        let renamed = space_renamed_to(&text, "  Faculdade ").unwrap();
        assert_eq!(space_name_of(&renamed), "Faculdade");
        assert_eq!(
            space_name_of(&space_renamed_to("", "Novo").unwrap()),
            "Novo"
        );
    }
}
