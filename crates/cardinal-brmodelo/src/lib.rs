//! Reader and writer for brModelo 3 files, the format Cardinal replaces.
//!
//! brModelo 3 saves in two shapes. The `.brM3` file is a Java serialization stream (a
//! `GuardaPadraoBrM` wrapper whose `diagrama` field holds a second, inner stream with the
//! `Diagrama` object), and the exported XML is a `<DIAGRAMA>` document. [`open`] sniffs the
//! header and picks the reader. Both readers produce the same intermediate list of
//! [`item::Item`]s, which [`item::Mapper`] turns into [`cardinal_core::Element`]s, so the
//! mapping rules live in one place.
//!
//! * [`javaser`] decodes the serialization stream into a generic object graph.
//! * [`from_serialized`] reads that graph and [`xml`] plus [`from_xml`] read the XML; both
//!   expose the same [`item::Props`] view of an element's properties.
//! * [`to_xml`] writes a [`Diagram`] back as XML that brModelo 3 can load.
//!
//! Entry points are [`open`], [`open_xml`], [`read_templates`] (the bundled
//! template library) and [`read_autosave`] (the crash-recovery file). Problems that do not
//! stop the import, such as a line with fewer than two vertices, are returned in
//! [`Imported::warnings`] instead of failing. The field-by-field format is documented in
//! `docs/brmodelo-inventory.md`.

mod from_serialized;
mod from_xml;
mod item;
pub mod to_xml;

use cardinal_core::{Diagram, DiagramKind};

pub use cardinal_core::extra::BRMODELO_CLASS;
use cardinal_i18n::tr;
use cardinal_readers::{javaser, text, xml};

/// Why a brModelo file could not be imported.
#[derive(Debug)]
pub enum Error {
    /// The Java serialization stream is truncated or malformed.
    Stream(javaser::SerError),
    /// The XML text is not well formed.
    Xml(xml::XmlError),
    /// The file parsed but does not contain a brModelo diagram; the payload says why.
    NotADiagram(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Stream(error) => f.write_str(&tr!("brmodelo.error.corrupt", detail = error)),
            Error::Xml(error) => std::fmt::Display::fmt(error, f),
            Error::NotADiagram(why) => f.write_str(&tr!("brmodelo.error.not_a_diagram", why = why)),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Stream(error) => Some(error),
            Error::Xml(error) => Some(error),
            Error::NotADiagram(_) => None,
        }
    }
}

impl From<javaser::SerError> for Error {
    fn from(ser_error: javaser::SerError) -> Self {
        Error::Stream(ser_error)
    }
}

impl From<xml::XmlError> for Error {
    fn from(xml_error: xml::XmlError) -> Self {
        Error::Xml(xml_error)
    }
}

/// Which on-disk shape a brModelo diagram was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFormat {
    /// .brM3 Java serialization stream.
    Serialized,
    /// Exported `<DIAGRAMA>` XML document.
    Xml,
}

/// A diagram read from a brModelo file, with import metadata.
#[derive(Debug)]
pub struct Imported {
    pub diagram: Diagram,
    pub format: FileFormat,
    /// Value of `versaoDiagrama` in the `.brM3` wrapper. `None` for XML and for bare inner streams.
    pub version: Option<String>,
    /// Localized messages for content that was dropped or repaired during import.
    pub warnings: Vec<String>,
}

/// Imports a brModelo file, choosing the reader from the first bytes: a Java stream goes to [`open_brm3`], anything else is decoded with [`text::decode_text`] and passed to [`open_xml`].
///
/// `name` becomes the diagram's name, since neither format stores one.
pub fn open(bytes: &[u8], name: &str) -> Result<Imported, Error> {
    if javaser::is_stream(bytes) {
        open_brm3(bytes, name)
    } else {
        open_xml(&text::decode_text(bytes), name)
    }
}

/// Imports a `.brM3` file.
///
/// Accepts the usual `GuardaPadraoBrM` wrapper (whose payload is a second stream) and a bare `Diagrama` stream. A missing diagram type defaults to a conceptual model. Fails with [`Error::NotADiagram`] when the root object is neither class.
pub(crate) fn open_brm3(bytes: &[u8], name: &str) -> Result<Imported, Error> {
    let outer = javaser::parse(bytes)?;
    let root = outer
        .root()
        .ok_or_else(|| Error::NotADiagram("empty".into()))?;
    let wrapped = root.is_a("GuardaPadraoBrM");
    if !wrapped && !root.is_a("Diagrama") {
        return Err(Error::NotADiagram(root.class_name().to_string()));
    }
    let (inner_bytes, version) = if wrapped {
        let diagram_bytes = root
            .obj_field("diagrama")
            .and_then(|o| o.bytes())
            .ok_or_else(|| Error::NotADiagram(tr!("brmodelo.error.no_diagram").into()))?;
        (
            diagram_bytes,
            root.str_field("versaoDiagrama").map(str::to_string),
        )
    } else {
        (bytes.to_vec(), None)
    };
    let inner = javaser::parse(&inner_bytes)?;
    let object = inner
        .root()
        .filter(|d| d.is_a("Diagrama"))
        .ok_or_else(|| Error::NotADiagram(tr!("brmodelo.error.unexpected_object").into()))?;
    let (meta, items) = from_serialized::read_root(object);
    let kind = meta.kind.unwrap_or(DiagramKind::Conceptual);
    let (elements, warnings) = item::Mapper::new().map_all(items);
    let mut diagram = Diagram::new(kind, name);
    diagram.author = meta.author;
    diagram.notes = meta.notes;
    diagram.elements = elements;
    sql_options(&mut diagram, meta.sql_separator, meta.sql_prefix);
    Ok(Imported {
        diagram,
        format: FileFormat::Serialized,
        version,
        warnings,
    })
}

/// Whether `text` is a brModelo XML export: its root element, after an optional XML declaration, is `DIAGRAMA`.
pub fn looks_like_xml(text: &str) -> bool {
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    if rest.starts_with("<?xml") {
        let Some(end) = rest.find("?>") else {
            return false;
        };
        rest = rest.get(end + 2..).unwrap_or("").trim_start();
    }
    rest.strip_prefix("<DIAGRAMA")
        .and_then(|after| after.chars().next())
        .is_some_and(|c| c.is_whitespace() || c == '>' || c == '/')
}

/// Imports an XML export from `text`, which must already be decoded.
///
/// Unlike [`open_brm3`], an unknown or missing `TIPO` attribute is an error, because the XML gives no other hint of the diagram kind.
pub fn open_xml(text: &str, name: &str) -> Result<Imported, Error> {
    let doc = xml::parse(text)?;
    let root = doc
        .child("DIAGRAMA")
        .ok_or_else(|| Error::NotADiagram(tr!("brmodelo.error.no_diagram_tag").into()))?;
    let (meta, items) = from_xml::read_root(root);
    let kind = meta
        .kind
        .ok_or_else(|| Error::NotADiagram(tr!("brmodelo.error.unknown_kind").into()))?;
    let (elements, warnings) = item::Mapper::new().map_all(items);
    let mut diagram = Diagram::new(kind, name);
    diagram.author = meta.author;
    diagram.notes = meta.notes;
    diagram.elements = elements;
    sql_options(&mut diagram, meta.sql_separator, meta.sql_prefix);
    Ok(Imported {
        diagram,
        format: FileFormat::Xml,
        version: None,
        warnings,
    })
}

/// Copies the logical model's SQL statement separator and schema prefix into `Diagram::extra`. Defaults (`;` and an empty prefix) are not stored.
fn sql_options(diagram: &mut Diagram, sep: Option<String>, prefix: Option<String>) {
    if diagram.kind != DiagramKind::Logical {
        return;
    }
    if let Some(separator) = sep.filter(|s| s != ";") {
        diagram
            .extra
            .insert(cardinal_core::extra::STATEMENT_SEPARATOR.into(), separator);
    }
    if let Some(text) = prefix.filter(|p| !p.is_empty()) {
        diagram
            .extra
            .insert(cardinal_core::extra::SCHEMA_PREFIX.into(), text);
    }
}

/// An entry of the brModelo template library, as read by [`read_templates`].
#[derive(Debug)]
pub struct Template {
    pub title: String,
    /// `None` when the stored type name is not recognized.
    pub kind: Option<DiagramKind>,
    /// Encoded preview image bytes, empty when the template has none.
    pub thumbnail: Vec<u8>,
    pub diagram: Diagram,
}

/// The entries of a template library that could be read, and a message for each one that could not.
#[derive(Debug)]
pub struct Templates {
    pub templates: Vec<Template>,
    pub warnings: Vec<String>,
}

/// Reads the brModelo template library, a serialized list whose entries carry a title, a preview image and the diagram as XML.
///
/// Entries whose XML cannot be imported are left out and named in [`Templates::warnings`].
pub fn read_templates(bytes: &[u8]) -> Result<Templates, Error> {
    let stream = javaser::parse(bytes)?;
    let root = stream
        .root()
        .ok_or_else(|| Error::NotADiagram("empty".into()))?;
    let list = root
        .obj_field("lista")
        .ok_or_else(|| Error::NotADiagram(root.class_name().into()))?;
    let mut out = Vec::new();
    let mut warnings = Vec::new();
    for value in list.list() {
        let Some(handle) = value.as_handle() else {
            continue;
        };
        let part = stream.obj(handle);
        let title = part.str_field("titulo").unwrap_or("").to_string();
        let xml = part.str_field("XMLCopiado").unwrap_or("");
        let imp = match open_xml(xml, &title) {
            Ok(imp) => imp,
            Err(error) => {
                warnings.push(tr!(
                    "brmodelo.template_skipped",
                    title = title,
                    error = error
                ));
                continue;
            }
        };
        out.push(Template {
            title,
            kind: part
                .field("tipoDeDiagrama")
                .and_then(|v| stream.str(v))
                .and_then(DiagramKind::from_brmodelo),
            thumbnail: part
                .obj_field("byteImage")
                .and_then(|b| b.bytes())
                .unwrap_or_default(),
            diagram: imp.diagram,
        });
    }
    Ok(Templates {
        templates: out,
        warnings,
    })
}

/// The diagrams recovered from an autosave file, and a message for each payload that could not be read.
#[derive(Debug, Default)]
pub struct Recovered {
    pub diagrams: Vec<Imported>,
    pub warnings: Vec<String>,
}

/// Reads the brModelo autosave file: a list of `.brM3` payloads, one per open diagram.
///
/// Each diagram is named after its `Tag` field. Payloads that fail to import are left out and counted in
/// [`Recovered::warnings`]; an empty stream yields nothing.
pub fn read_autosave(bytes: &[u8]) -> Result<Recovered, Error> {
    let stream = javaser::parse(bytes)?;
    let Some(root) = stream.root() else {
        return Ok(Recovered::default());
    };
    let mut out = Recovered::default();
    for value in root.list() {
        let Some(payload) = value.as_handle().and_then(|h| stream.obj(h).bytes()) else {
            continue;
        };
        let tag = javaser::parse(&payload)
            .ok()
            .and_then(|o| {
                o.root()
                    .and_then(|r| r.str_field("Tag").map(str::to_string))
            })
            .unwrap_or_default();
        match open_brm3(&payload, &tag) {
            Ok(imp) => out.diagrams.push(imp),
            Err(error) => {
                out.warnings
                    .push(tr!("brmodelo.autosave_skipped", name = tag, error = error))
            }
        }
    }
    Ok(out)
}
