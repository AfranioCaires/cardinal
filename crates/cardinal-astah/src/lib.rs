//! Reading Astah projects (`.asta`, and `.jude` from its JUDE days) into Cardinal diagrams.
//!
//! An Astah project is a ZIP archive whose `EntityStore` entry is a Java Object Serialization stream of the
//! whole model, the same encoding as brModelo 3 files, so it is decoded with
//! [`cardinal_readers::javaser`] and needs no Java runtime. The stream holds a `ModelManageInfo` (versions),
//! then an `EntityRoot` whose `store` is every model element and presentation. [`read`] turns each diagram of
//! the project into one [`Page`]; see [`diagram`] for how presentations map to elements.
//!
//! Astah writes four bytes of its own between the stream header and the first object, and ends the stream
//! with a reset; both are handled here.

use std::fmt;

use cardinal_i18n::tr;
use cardinal_readers::javaser::{self, Handle, Node, Obj, Stream};
use cardinal_readers::zip;
pub use cardinal_uml::{Import, Page};

mod class;
mod diagram;
mod er;
mod model;
mod picture;

/// Extra keys under which Astah data that Cardinal does not draw is kept.
///
/// Element keys live in [`cardinal_core::Element::extra`], diagram keys in [`Diagram::extra`].
pub mod keys {
    /// Element and diagram extra: the Astah id of the model element (or diagram).
    pub const ID: &str = "astah.id";
    /// Element extra: the Astah id of the presentation the element was drawn from.
    pub const PRESENTATION_ID: &str = "astah.presentation_id";
    /// Element extra: the presentation class, such as `ClassifierPresentation`.
    pub const PRESENTATION: &str = "astah.presentation";
    /// Element extra: the UML metaclass of the model element, such as `UClassifier` or `UAssociation`.
    pub const METACLASS: &str = "astah.metaclass";
    /// Element extra prefix: a tagged value, suffixed with its tag.
    pub const TAG: &str = "astah.tag.";
    /// Diagram extra: the Astah diagram type, such as `Class Diagram`.
    pub const DIAGRAM_TYPE: &str = "astah.diagram_type";
    /// Diagram extra: the package path of the diagram in the project tree, separated by `::`.
    pub const PACKAGE: &str = "astah.package";
}

/// Why an Astah project could not be read.
#[derive(Debug)]
pub enum Error {
    /// A ZIP archive without an `EntityStore` entry that could be read.
    NoModel,
    /// The model stream could not be decoded.
    Stream(javaser::SerError),
    /// The stream decoded but holds no Astah project.
    NotAstah,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoModel => f.write_str(tr!("astah.error.no_model")),
            Error::Stream(error) => f.write_str(&tr!("astah.error.corrupt", detail = error)),
            Error::NotAstah => f.write_str(tr!("astah.error.not_astah")),
        }
    }
}

impl std::error::Error for Error {}

impl From<javaser::SerError> for Error {
    fn from(ser_error: javaser::SerError) -> Self {
        Error::Stream(ser_error)
    }
}

/// Whether a Java serialization stream was written by Astah: its first class descriptors are in Astah's
/// `JP.co.esm.caddies` packages.
fn is_astah_stream(bytes: &[u8]) -> bool {
    javaser::is_stream(bytes) && {
        let head = &bytes[..bytes.len().min(512)];
        head.windows(17).any(|w| w == b"JP.co.esm.caddies")
    }
}

/// Whether `bytes` is an Astah project: a ZIP archive with an `EntityStore` entry, or the bare model stream.
pub fn looks_like_astah(bytes: &[u8]) -> bool {
    if zip::is_zip(bytes) {
        return zip::entries(bytes).iter().any(|e| is_entity_store(&e.name));
    }
    is_astah_stream(bytes)
}

fn is_entity_store(name: &str) -> bool {
    name.rsplit(['/', '\\']).next() == Some("EntityStore")
}

/// The model stream of a project: the `EntityStore` entry of an archive, or `bytes` itself.
fn entity_store(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    if !zip::is_zip(bytes) {
        return Ok(bytes.to_vec());
    }
    let entries = zip::entries(bytes);
    entries
        .iter()
        .filter(|e| is_entity_store(&e.name))
        .find_map(|e| zip::extract(bytes, e))
        .ok_or(Error::NoModel)
}

/// Decodes the model stream, skipping the bytes Astah writes after the stream header.
///
/// The first item after the header must be a type code (`0x70..=0x7E`). Astah puts a 4-byte field there
/// (`00 EE 00 01` in current versions), written straight to the underlying stream, which is dropped.
fn decode(stream: &[u8]) -> Result<Stream, Error> {
    let tc = |b: u8| (0x70..=0x7E).contains(&b);
    if stream.len() > 8 && !tc(stream[4]) && tc(stream[8]) {
        let mut fixed = stream[..4].to_vec();
        fixed.extend_from_slice(&stream[8..]);
        return Ok(javaser::parse(&fixed)?);
    }
    Ok(javaser::parse(stream)?)
}

/// Package path of diagram `dg`, from the model root down to its owner, without the root itself.
fn package_path(dg: Obj) -> String {
    let mut parts = Vec::new();
    let mut at = dg;
    for _ in 0..64 {
        let Some(ns) = at
            .obj_field("namespaceOwnership")
            .and_then(|o| o.obj_field("namespace"))
        else {
            break;
        };
        if ns.obj_field("namespaceOwnership").is_none() {
            break;
        }
        parts.push(model::name(ns).to_string());
        at = ns;
    }
    parts.reverse();
    parts.join("::")
}

/// Reads an Astah project: a `.asta` or `.jude` file, or the `EntityStore` stream inside one.
pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let raw = entity_store(bytes)?;
    if !javaser::is_stream(&raw) {
        return Err(Error::NotAstah);
    }
    let stream = decode(&raw)?;
    let mut model_version = None;
    let mut diagrams = Vec::new();
    for i in 0..stream.nodes.len() {
        let handle = Handle(i);
        if !matches!(stream.node(handle), Node::Object { .. }) {
            continue;
        }
        let object = stream.obj(handle);
        let text = object.simple_name();
        if text == "ModelManageInfo" {
            model_version = object.int_field("currentModelVersion");
        }
        // Every kind of diagram is a `UDiagramImp` or a subclass, with a `type` naming the kind.
        if object.is_a("UDiagramImp")
            || (text.ends_with("DiagramImp") && object.field("presentation").is_some())
        {
            diagrams.push(handle);
        }
    }
    if diagrams.is_empty() && model_version.is_none() {
        return Err(Error::NotAstah);
    }
    let mut warnings = Vec::new();
    let pages = diagrams
        .into_iter()
        .map(|handle| {
            let dg = stream.obj(handle);
            let (mut diagram, diagram_warnings) = diagram::convert(dg);
            warnings.extend(diagram_warnings);
            let path = package_path(dg);
            if !path.is_empty() {
                diagram.extra.insert(keys::PACKAGE.into(), path);
            }
            Page {
                name: model::name(dg).to_string(),
                diagram,
            }
        })
        .collect();
    Ok(Import {
        pages,
        version: model_version.map(|v| v.to_string()),
        warnings,
    })
}

#[cfg(test)]
mod tests;
