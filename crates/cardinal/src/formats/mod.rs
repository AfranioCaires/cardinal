use std::sync::OnceLock;

use cardinal_core::project::Project;
use cardinal_core::{format, Diagram};
use cardinal_i18n::tr;

use crate::render::embed::{self, Embedded};

/// What every file format answers and the registry that tries them in order.
mod registry;

pub use registry::{Format, Opened, Origin, Registry};

/// The formats of this session: the built-in ones, in the order files are recognized.
pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut r = Registry::default();
        r.register(Box::new(Picture));
        r.register(Box::new(Excalidraw));
        r.register(Box::new(Drawio));
        r.register(Box::new(Native));
        r.register(Box::new(Recovery));
        r.register(Box::new(TemplatePack));
        r.register(Box::new(Legacy));
        r
    })
}

fn one(project: Project) -> Result<Vec<Opened>, String> {
    Ok(vec![Opened::own(project)])
}

/// Cardinal's own files.
struct Native;

impl Format for Native {
    fn id(&self) -> &str {
        "cardinal"
    }
    fn name(&self) -> String {
        "Cardinal".into()
    }
    fn extensions(&self) -> Vec<String> {
        vec![format::EXTENSION.into(), "brm4".into()]
    }
    fn recognizes(&self, bytes: &[u8], _: &str) -> bool {
        format::looks_native(bytes)
    }
    fn read(&self, bytes: &[u8], _: &str) -> Result<Vec<Opened>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| tr!("files.bad_encoding").to_string())?;
        one(format::read(text).map_err(|e| e.to_string())?)
    }
    fn write(&self, project: &Project, _: &Diagram) -> Option<Result<Vec<u8>, String>> {
        Some(
            format::write(project)
                .map(String::into_bytes)
                .map_err(|e| e.to_string()),
        )
    }
}

/// PNG and SVG pictures exported with the diagram inside.
struct Picture;

impl Format for Picture {
    fn id(&self) -> &str {
        "picture"
    }
    fn name(&self) -> String {
        tr!("workspace.filter_image").into()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["png".into(), "svg".into()]
    }
    fn recognizes(&self, bytes: &[u8], _: &str) -> bool {
        embed::is_png(bytes) || embed::is_svg(bytes)
    }
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String> {
        let project = match embed::extract(bytes) {
            Some(Embedded::Native(text)) => format::read(&text).map_err(|e| e.to_string())?,
            Some(Embedded::Drawio(text)) => drawio_project(&text, name)?,
            None => return Err(tr!("files.no_embedded").into()),
        };
        Ok(vec![Opened {
            project,
            origin: Origin::Picture,
        }])
    }
}

/// Excalidraw scenes, which hold the one model on screen.
struct Excalidraw;

impl Format for Excalidraw {
    fn id(&self) -> &str {
        "excalidraw"
    }
    fn name(&self) -> String {
        "Excalidraw".into()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["excalidraw".into()]
    }
    fn recognizes(&self, bytes: &[u8], _: &str) -> bool {
        cardinal_excalidraw::looks_like_excalidraw(bytes)
    }
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String> {
        one(excalidraw_project(&String::from_utf8_lossy(bytes), name)?)
    }
    fn write(&self, _: &Project, active: &Diagram) -> Option<Result<Vec<u8>, String>> {
        Some(Ok(cardinal_excalidraw::write(active).into_bytes()))
    }
}

/// draw.io files, one page per model.
struct Drawio;

impl Format for Drawio {
    fn id(&self) -> &str {
        "drawio"
    }
    fn name(&self) -> String {
        "draw.io".into()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["drawio".into(), "xml".into()]
    }
    fn recognizes(&self, bytes: &[u8], _: &str) -> bool {
        cardinal_drawio::looks_like_drawio(bytes)
    }
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String> {
        one(drawio_project(&String::from_utf8_lossy(bytes), name)?)
    }
    fn write(&self, project: &Project, _: &Diagram) -> Option<Result<Vec<u8>, String>> {
        Some(Ok(drawio_text(project).into_bytes()))
    }
}

fn imported(diagram: Diagram, label: String, warnings: Vec<String>, unsaved: bool) -> Opened {
    Opened {
        project: Project::single(diagram),
        origin: Origin::Imported {
            label,
            warnings,
            unsaved,
        },
    }
}

/// The crash recovery files of the old Java app, holding every diagram that was open.
struct Recovery;

impl Format for Recovery {
    fn id(&self) -> &str {
        "legacy-recovery"
    }
    fn name(&self) -> String {
        tr!("workspace.filter_brmodelo").into()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["chc".into()]
    }
    fn recognizes(&self, _: &[u8], ext: &str) -> bool {
        ext == "chc"
    }
    fn read(&self, bytes: &[u8], _: &str) -> Result<Vec<Opened>, String> {
        let all = cardinal_legacy::read_autosave(bytes).map_err(|e| e.to_string())?;
        if all.is_empty() {
            return Err(tr!("files.nothing_recoverable").into());
        }
        Ok(all
            .into_iter()
            .map(|imp| {
                imported(
                    imp.diagram,
                    tr!("files.legacy_recovered").into(),
                    imp.warnings,
                    true,
                )
            })
            .collect())
    }
}

/// The template packs of the old Java app, one document per template.
struct TemplatePack;

impl Format for TemplatePack {
    fn id(&self) -> &str {
        "legacy-templates"
    }
    fn name(&self) -> String {
        tr!("workspace.filter_brmodelo").into()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["brmt".into(), "brMt".into()]
    }
    fn recognizes(&self, _: &[u8], ext: &str) -> bool {
        ext == "brmt"
    }
    fn read(&self, bytes: &[u8], _: &str) -> Result<Vec<Opened>, String> {
        let parts = cardinal_legacy::read_templates(bytes).map_err(|e| e.to_string())?;
        Ok(parts
            .into_iter()
            .map(|t| {
                let mut d = t.diagram;
                d.name = t.title;
                imported(d, tr!("files.legacy_template").into(), Vec::new(), false)
            })
            .collect())
    }
}

/// Diagrams of the old Java app, serialized or in its XML. Tried last: it takes whatever no other format did.
struct Legacy;

impl Format for Legacy {
    fn id(&self) -> &str {
        "legacy"
    }
    fn name(&self) -> String {
        tr!("workspace.filter_brmodelo").into()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["brm3".into(), "brM3".into(), "xml".into()]
    }
    fn recognizes(&self, _: &[u8], _: &str) -> bool {
        true
    }
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String> {
        let imp = cardinal_legacy::open(bytes, name).map_err(|e| e.to_string())?;
        let label = legacy_label(imp.format, imp.version.as_deref());
        Ok(vec![imported(imp.diagram, label, imp.warnings, false)])
    }
}

/// Localized origin label of a legacy import, naming the format and, for serialized files, the producing version.
fn legacy_label(format: cardinal_legacy::LegacyFormat, version: Option<&str>) -> String {
    match (format, version) {
        (cardinal_legacy::LegacyFormat::Xml, _) => tr!("files.legacy_xml").into(),
        (cardinal_legacy::LegacyFormat::Serialized, Some(v)) => {
            tr!("files.legacy_serialized", version = v).into()
        }
        (cardinal_legacy::LegacyFormat::Serialized, None) => {
            tr!("files.legacy_serialized_unknown").into()
        }
    }
}

/// A project with the one model of the Excalidraw scene `text`, named `name`.
pub fn excalidraw_project(text: &str, name: &str) -> Result<Project, String> {
    let scene = cardinal_excalidraw::read(text).map_err(|e| e.to_string())?;
    let mut d = scene.diagram;
    if !name.trim().is_empty() {
        d.name = name.to_string();
    }
    let mut project = Project::new(name);
    project.add_model(d);
    Ok(project)
}

/// A project with one model per page of the draw.io content `text`, named `name`.
pub fn drawio_project(text: &str, name: &str) -> Result<Project, String> {
    let pages = cardinal_drawio::read(text).map_err(|e| e.to_string())?;
    let mut project = Project::new(name);
    for p in pages {
        let mut d = p.diagram;
        if d.name.trim().is_empty() {
            d.name = p.name;
        }
        project.add_model(d);
    }
    Ok(project)
}

/// Every model of `project` as one page of a draw.io file.
pub fn drawio_text(project: &Project) -> String {
    let ready: Vec<Diagram> = project
        .models
        .iter()
        .map(|m| crate::render::services::drawio_ready(&m.diagram))
        .collect();
    let pages: Vec<(&str, &Diagram)> = ready.iter().map(|d| (d.name.as_str(), d)).collect();
    cardinal_drawio::write(&pages)
}

/// The extensions of the files that are imported into a model rather than opened as a document.
const IMPORTED: [&str; 5] = ["sql", "ddl", "mmd", "mermaid", "prisma"];

/// Every extension the open dialog accepts: the formats' and the imported files'.
pub fn readable_extensions() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let all = registry()
        .all()
        .flat_map(|f| f.extensions())
        .chain(IMPORTED.map(String::from));
    for e in all {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// One file dialog filter per format name, Cardinal's own first, with the extensions of every format of that name.
pub fn dialog_filters() -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for f in registry().all() {
        let name = f.name();
        let at = out.iter().position(|(n, _)| *n == name).unwrap_or_else(|| {
            out.push((name, Vec::new()));
            out.len() - 1
        });
        for e in f.extensions() {
            if !out[at].1.contains(&e) {
                out[at].1.push(e);
            }
        }
    }
    out.sort_by_key(|(n, _)| *n != Native.name());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_recognized_by_the_right_format() {
        let r = registry();
        let scene = br#"{"type": "excalidraw", "elements": []}"#;
        assert_eq!(r.detect(scene, "").map(|f| f.id()), Some("excalidraw"));
        let native = format::write(&Project::new("p")).unwrap();
        assert_eq!(
            r.detect(native.as_bytes(), "").map(|f| f.id()),
            Some("cardinal")
        );
        assert_eq!(
            r.detect(b"??", "chc").map(|f| f.id()),
            Some("legacy-recovery")
        );
        assert_eq!(r.detect(b"??", "").map(|f| f.id()), Some("legacy"));
        assert_eq!(r.writer("drawio").map(|f| f.id()), Some("drawio"));
        assert!(r.writer("xml").is_none());
    }
}
