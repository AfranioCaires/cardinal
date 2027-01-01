//! Cardinal's files: recognizing and reading every format Cardinal opens (its own, draw.io, Excalidraw, Astah,
//! StarUML and the other UML tools, brModelo, pictures that carry a diagram), writing the ones it saves to, and the
//! text imports and exports.

use std::sync::OnceLock;

use cardinal_core::project::Project;
use cardinal_core::{format, Diagram};
use cardinal_i18n::tr;

use crate::embed::Embedded;

/// The diagram stored inside exported images, and reading it back.
pub mod embed;
/// Writing a diagram in the text formats of other tools.
pub mod exports;
/// Reading schemas and diagram-as-code into diagrams.
pub mod imports;
/// What every file format answers and the registry that tries them in order.
mod registry;

pub use registry::{Format, Opened, Origin, Registry};

/// The formats of this session: the built-in ones, in the order files are recognized.
pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registry = Registry::default();
        registry.register(Box::new(Picture));
        // Before draw.io: a Cardinal file can quote draw.io markup in its text, and its own header is unambiguous.
        registry.register(Box::new(Native));
        registry.register(Box::new(Excalidraw));
        registry.register(Box::new(Drawio));
        registry.register(Box::new(Recovery));
        registry.register(Box::new(TemplatePack));
        // Before the brModelo importer: Astah projects are Java serialization streams too.
        registry.register(Box::new(Astah));
        for format in UML {
            registry.register(Box::new(format));
        }
        registry.register(Box::new(BrModelo));
        registry
    })
}

/// The format of pasted text, judged by content alone. brModelo, which the registry tries last and which takes any
/// file, only takes text whose root element is its `DIAGRAMA`, so a pasted sentence is never read as a diagram.
pub fn detect_pasted(text: &str) -> Option<&'static dyn Format> {
    let bytes = text.as_bytes();
    registry().all().find(|f| {
        if f.id() == BRMODELO_ID {
            cardinal_brmodelo::looks_like_xml(text)
        } else {
            f.recognizes(bytes, "")
        }
    })
}

const BRMODELO_ID: &str = "brmodelo";

fn one(project: Project) -> Result<Vec<Opened>, String> {
    Ok(vec![Opened::own(project)])
}

/// The name of Cardinal's own format in file dialogs.
pub const CARDINAL_NAME: &str = "Cardinal";

/// The id of Cardinal's own format.
pub const NATIVE_ID: &str = "cardinal";

/// The parts of `project` that a file in the format with id `format` cannot hold, named for the user; empty when it
/// keeps them all.
pub fn left_out(format: &str, project: &Project) -> Vec<String> {
    let other_diagrams = match format {
        "excalidraw" => project.models.len() > 1,
        "drawio" => false,
        _ => return Vec::new(),
    };
    [
        (other_diagrams, tr!("files.part.other_diagrams")),
        (!project.papers.is_empty(), tr!("files.part.documents")),
        (
            !project.presentations.is_empty(),
            tr!("files.part.presentations"),
        ),
        (!project.comments.is_empty(), tr!("files.part.comments")),
    ]
    .into_iter()
    .filter(|(lost, _)| *lost)
    .map(|(_, part)| part.to_string())
    .collect()
}

/// The status message for a save to `path` in the format with id `format` that left parts of `project` out.
pub fn left_out_message(format: &str, project: &Project, path: &std::path::Path) -> Option<String> {
    let parts = left_out(format, project);
    if parts.is_empty() {
        return None;
    }
    let name = registry()
        .by_id(format)
        .map_or_else(|| format.to_string(), |f| f.name());
    Some(tr!(
        "files.left_out",
        path = path.display(),
        format = name,
        parts = parts.join(", ")
    ))
}

/// Cardinal's own files.
struct Native;

impl Format for Native {
    fn id(&self) -> &str {
        NATIVE_ID
    }
    fn name(&self) -> String {
        CARDINAL_NAME.into()
    }
    fn extensions(&self) -> Vec<String> {
        vec![format::EXTENSION.into()]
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
        let ready = cardinal_scene::services::cards_as_text(active);
        Some(Ok(cardinal_excalidraw::write(&ready).into_bytes()))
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
        "brmodelo-recovery"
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
        let all = cardinal_brmodelo::read_autosave(bytes).map_err(|e| e.to_string())?;
        if all.diagrams.is_empty() {
            return Err(all
                .warnings
                .into_iter()
                .next()
                .unwrap_or_else(|| tr!("files.nothing_recoverable").into()));
        }
        let mut skipped = Some(all.warnings);
        Ok(all
            .diagrams
            .into_iter()
            .map(|imp| {
                let mut warnings = imp.warnings;
                warnings.extend(skipped.take().unwrap_or_default());
                imported(
                    imp.diagram,
                    tr!("files.brmodelo_recovered").into(),
                    warnings,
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
        "brmodelo-templates"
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
        let pack = cardinal_brmodelo::read_templates(bytes).map_err(|e| e.to_string())?;
        if pack.templates.is_empty() {
            return Err(pack
                .warnings
                .into_iter()
                .next()
                .unwrap_or_else(|| tr!("files.nothing_recoverable").into()));
        }
        let mut skipped = Some(pack.warnings);
        Ok(pack
            .templates
            .into_iter()
            .map(|t| {
                let mut diagram = t.diagram;
                diagram.name = t.title;
                let warnings = skipped.take().unwrap_or_default();
                imported(
                    diagram,
                    tr!("files.brmodelo_template").into(),
                    warnings,
                    false,
                )
            })
            .collect())
    }
}

/// A project with one model per imported page.
fn pages_project(name: &str, pages: impl IntoIterator<Item = (String, Diagram)>) -> Project {
    let mut project = Project::new(name);
    for (page, mut diagram) in pages {
        if diagram.name.trim().is_empty() {
            diagram.name = page;
        }
        project.add_model(diagram);
    }
    project
}

/// An imported project; saving writes a Cardinal file, never over the other tool's.
fn imported_project(project: Project, label: String, warnings: Vec<String>) -> Vec<Opened> {
    vec![Opened {
        project,
        origin: Origin::Imported {
            label,
            warnings,
            unsaved: false,
        },
    }]
}

/// Astah projects (`.asta`, older `.jude`).
struct Astah;

impl Format for Astah {
    fn id(&self) -> &str {
        "astah"
    }
    fn name(&self) -> String {
        "Astah".into()
    }
    fn extensions(&self) -> Vec<String> {
        vec!["asta".into(), "jude".into()]
    }
    fn recognizes(&self, bytes: &[u8], _: &str) -> bool {
        cardinal_astah::looks_like_astah(bytes)
    }
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String> {
        let imp = cardinal_astah::read(bytes).map_err(|e| e.to_string())?;
        let label = match imp.version {
            Some(v) => tr!("files.astah_version", version = v),
            None => tr!("files.astah").into(),
        };
        let project = pages_project(name, imp.pages.into_iter().map(|p| (p.name, p.diagram)));
        Ok(imported_project(project, label, imp.warnings))
    }
}

/// A UML modeling tool read through `cardinal_uml`.
struct Uml {
    id: &'static str,
    name: &'static str,
    label: &'static str,
    extensions: &'static [&'static str],
    looks_like: fn(&[u8]) -> bool,
    read: fn(&[u8]) -> Result<cardinal_uml::Import, cardinal_uml::Error>,
}

/// The UML tools, in the order they are tried.
const UML: [Uml; 9] = [
    Uml {
        id: "staruml",
        name: "StarUML",
        label: "StarUML · .mdj",
        extensions: &["mdj"],
        looks_like: cardinal_uml::staruml::looks_like,
        read: cardinal_uml::staruml::read,
    },
    Uml {
        id: "umlet",
        name: "UMLet",
        label: "UMLet · .uxf",
        extensions: &["uxf"],
        looks_like: cardinal_uml::umlet::looks_like,
        read: cardinal_uml::umlet::read,
    },
    Uml {
        id: "argouml",
        name: "ArgoUML",
        label: "ArgoUML · .zargo",
        extensions: &["zargo"],
        looks_like: cardinal_uml::argouml::looks_like,
        read: cardinal_uml::argouml::read,
    },
    Uml {
        id: "astah-sysml",
        name: "Astah",
        label: "Astah SysML · .axmz",
        extensions: &["axmz"],
        looks_like: cardinal_uml::axmz::looks_like,
        read: cardinal_uml::axmz::read,
    },
    Uml {
        id: "enterprise-architect",
        name: "Enterprise Architect",
        label: "Enterprise Architect · .eap/.qea",
        extensions: &["eap", "eapx", "qea", "qeax"],
        looks_like: cardinal_uml::ea::looks_like,
        read: cardinal_uml::ea::read,
    },
    Uml {
        id: "visual-paradigm",
        name: "Visual Paradigm",
        label: "Visual Paradigm · .vpp",
        extensions: &["vpp"],
        looks_like: cardinal_uml::vpp::looks_like,
        read: cardinal_uml::vpp::read,
    },
    Uml {
        id: "visual-studio-uml",
        name: "Visual Studio UML",
        label: "Visual Studio UML · .uml",
        extensions: &["uml"],
        looks_like: cardinal_uml::vs::looks_like,
        read: cardinal_uml::vs::read,
    },
    Uml {
        id: "xmi",
        name: "XMI (UML)",
        label: "XMI (UML)",
        extensions: &["xmi", "uml"],
        looks_like: cardinal_uml::xmi::looks_like,
        read: cardinal_uml::xmi::read,
    },
    Uml {
        id: "plantuml",
        name: "PlantUML",
        label: "PlantUML",
        extensions: &["puml", "plantuml", "pu", "iuml", "wsd"],
        looks_like: cardinal_uml::plantuml::looks_like,
        read: cardinal_uml::plantuml::read,
    },
];

impl Format for Uml {
    fn id(&self) -> &str {
        self.id
    }
    fn name(&self) -> String {
        self.name.into()
    }
    fn extensions(&self) -> Vec<String> {
        self.extensions.iter().map(|e| e.to_string()).collect()
    }
    fn recognizes(&self, bytes: &[u8], _: &str) -> bool {
        (self.looks_like)(bytes)
    }
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String> {
        let imp = (self.read)(bytes).map_err(|e| e.to_string())?;
        let project = pages_project(name, imp.pages.into_iter().map(|p| (p.name, p.diagram)));
        Ok(imported_project(project, self.label.into(), imp.warnings))
    }
}

/// Diagrams of the old Java app, serialized or in its XML. Tried last: it takes whatever no other format did.
struct BrModelo;

impl Format for BrModelo {
    fn id(&self) -> &str {
        BRMODELO_ID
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
        let imp = cardinal_brmodelo::open(bytes, name).map_err(|e| e.to_string())?;
        let label = brmodelo_label(imp.format, imp.version.as_deref());
        Ok(vec![imported(imp.diagram, label, imp.warnings, false)])
    }
}

/// Localized origin label of a brModelo 3 import, naming the format and, for serialized files, the producing version.
fn brmodelo_label(format: cardinal_brmodelo::FileFormat, version: Option<&str>) -> String {
    match (format, version) {
        (cardinal_brmodelo::FileFormat::Xml, _) => tr!("files.brmodelo_xml").into(),
        (cardinal_brmodelo::FileFormat::Serialized, Some(v)) => {
            tr!("files.brmodelo_serialized", version = v)
        }
        (cardinal_brmodelo::FileFormat::Serialized, None) => {
            tr!("files.brmodelo_serialized_unknown").into()
        }
    }
}

/// A project with the one model of the Excalidraw scene `text`, named `name`.
pub fn excalidraw_project(text: &str, name: &str) -> Result<Project, String> {
    let scene = cardinal_excalidraw::read(text).map_err(|e| e.to_string())?;
    let mut diagram = scene.diagram;
    if !name.trim().is_empty() {
        diagram.name = name.to_string();
    }
    let mut project = Project::new(name);
    project.add_model(diagram);
    Ok(project)
}

/// A project with one model per page of the draw.io content `text`, named `name`.
pub fn drawio_project(text: &str, name: &str) -> Result<Project, String> {
    let pages = cardinal_drawio::read(text).map_err(|e| e.to_string())?;
    let mut project = Project::new(name);
    for page in pages {
        let mut diagram = page.diagram;
        if diagram.name.trim().is_empty() {
            diagram.name = page.name;
        }
        project.add_model(diagram);
    }
    Ok(project)
}

/// Every model of `project` as one page of a draw.io file.
pub fn drawio_text(project: &Project) -> String {
    let ready: Vec<Diagram> = project
        .models
        .iter()
        .map(|m| cardinal_scene::services::drawio_ready(&m.diagram))
        .collect();
    let pages: Vec<(&str, &Diagram)> = ready.iter().map(|d| (d.name.as_str(), d)).collect();
    cardinal_drawio::write(&pages)
}

/// Every extension the open dialog accepts: the formats' and the imported files'.
pub fn readable_extensions() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let all = registry().all().flat_map(|f| f.extensions()).chain(
        crate::imports::ImportKind::ALL
            .into_iter()
            .flat_map(|k| k.spec().files)
            .map(|e| e.to_string()),
    );
    for extension in all {
        if !out.contains(&extension) {
            out.push(extension);
        }
    }
    out
}

/// The name of the other tool whose files use extension `ext`, such as `draw.io` for `drawio`: `None` for Cardinal's
/// own files, pictures, the old Java app's files, and extensions more than one tool uses.
pub fn tool_for_extension(ext: &str) -> Option<String> {
    let mut names = registry()
        .all()
        .filter(|f| !matches!(f.id(), NATIVE_ID | "picture") && !f.id().starts_with("brmodelo"))
        .filter(|f| f.extensions().iter().any(|e| e.eq_ignore_ascii_case(ext)))
        .map(|f| f.name());
    let first = names.next()?;
    names.all(|n| n == first).then_some(first)
}

/// One file dialog filter per format name, Cardinal's own first, with the extensions of every format of that name.
pub fn dialog_filters() -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for format in registry().all() {
        let name = format.name();
        let at = out.iter().position(|(n, _)| *n == name).unwrap_or_else(|| {
            out.push((name, Vec::new()));
            out.len() - 1
        });
        for extension in format.extensions() {
            if !out[at].1.contains(&extension) {
                out[at].1.push(extension);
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
    fn the_installer_registers_only_files_cardinal_opens() {
        let data = include_str!("../../../packaging/windows/associations.toml");
        let quoted = |key: &str| -> Vec<String> {
            data.lines()
                .filter(|line| line.trim_start().starts_with(key))
                .flat_map(|line| line.split('"').skip(1).step_by(2).map(str::to_string))
                .collect()
        };
        let listed: Vec<String> = quoted("extension");
        assert!(listed.contains(&format::EXTENSION.to_string()));
        assert!(listed.len() > 1);
        let readable = readable_extensions();
        for extension in &listed {
            assert!(
                readable.iter().any(|r| r.eq_ignore_ascii_case(extension)),
                "Cardinal does not open .{extension}"
            );
        }
    }

    #[test]
    fn files_are_recognized_by_the_right_format() {
        let registry = registry();
        let scene = br#"{"type": "excalidraw", "elements": []}"#;
        assert_eq!(
            registry.detect(scene, "").map(|f| f.id()),
            Some("excalidraw")
        );
        let native = format::write(&Project::new("p")).unwrap();
        assert_eq!(
            registry.detect(native.as_bytes(), "").map(|f| f.id()),
            Some("cardinal")
        );
        assert_eq!(
            registry.detect(b"??", "chc").map(|f| f.id()),
            Some("brmodelo-recovery")
        );
        assert_eq!(registry.detect(b"??", "").map(|f| f.id()), Some("brmodelo"));
        assert_eq!(registry.writer("drawio").map(|f| f.id()), Some("drawio"));
        assert!(registry.writer("xml").is_none());
    }

    #[test]
    fn a_cardinal_file_quoting_drawio_markup_opens_as_cardinal() {
        let mut project = Project::new("p");
        project.add_model(Diagram::new(
            cardinal_core::DiagramKind::Flowchart,
            "<mxGraphModel>",
        ));
        let native = format::write(&project).unwrap();
        assert!(cardinal_drawio::looks_like_drawio(native.as_bytes()));
        assert_eq!(
            registry()
                .detect(native.as_bytes(), "cardinal")
                .map(|f| f.id()),
            Some(NATIVE_ID)
        );
    }

    #[test]
    fn a_save_to_another_tools_format_names_what_it_leaves_out() {
        let mut project = Project::new("p");
        project.add_model(Diagram::new(cardinal_core::DiagramKind::Flowchart, "a"));
        assert!(left_out("drawio", &project).is_empty());
        assert!(left_out("excalidraw", &project).is_empty());
        project.add_model(Diagram::new(cardinal_core::DiagramKind::Flowchart, "b"));
        project.add_paper("notes");
        assert_eq!(
            left_out("drawio", &project),
            vec![tr!("files.part.documents").to_string()]
        );
        assert_eq!(left_out("excalidraw", &project).len(), 2);
        assert!(left_out(NATIVE_ID, &project).is_empty());
        let message =
            left_out_message("drawio", &project, std::path::Path::new("a.drawio")).unwrap();
        assert!(message.contains("draw.io"), "{message}");
    }
}
