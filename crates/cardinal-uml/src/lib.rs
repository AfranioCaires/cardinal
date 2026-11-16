//! Reading the projects of UML modeling tools into Cardinal diagrams.
//!
//! Each tool has a module with a `looks_like` test and a `read` function that returns an [`Import`]: one
//! [`Page`] per diagram, with every view at the tool's position and size, drawn with the Cardinal shape for
//! its UML notation. Data Cardinal does not draw (tool ids, metaclasses, documentation) is kept in
//! [`cardinal_core::Element::extra`] and the element notes, under the keys in [`keys`].
//!
//! - [`staruml`]: StarUML `.mdj` projects (JSON).
//! - [`umlet`]: UMLet `.uxf` diagrams.
//! - [`argouml`]: ArgoUML `.zargo` projects (XMI 1.x and PGML).
//! - [`xmi`]: XMI files: UML 1.x (Umbrello, older tools) and UML 2.x (Papyrus/Eclipse `.uml`, Enterprise
//!   Architect, MagicDraw, Modelio...).
//! - [`vs`]: Visual Studio modeling project models (`.uml`).
//! - [`vpp`]: Visual Paradigm projects (`.vpp`), read from their SQLite database.
//! - [`ea`]: Enterprise Architect projects (`.eap` Jet and `.qea` SQLite databases).
//! - [`axmz`]: Astah SysML and System Safety projects (`.axmz`).
//! - [`plantuml`]: PlantUML text (`.puml`), laid out automatically.
//! - [`mermaid`]: Mermaid class, sequence and state diagrams, read through the PlantUML reader.
//!
//! The XMI, database and text readers fill the tool-independent model of `model`, whose metaclasses are
//! described once in `metaclass`; [`build`] holds the notation pieces every reader shares, including the
//! Astah reader of `cardinal-astah`.

use cardinal_core::Diagram;
use cardinal_i18n::tr;

pub mod argouml;
pub mod axmz;
pub mod build;
pub mod ea;
mod ea_xmi;
pub mod mermaid;
mod metaclass;
mod model;
pub mod plantuml;
mod plantuml_c4;
pub mod staruml;
mod umbrello;
pub mod umlet;
pub mod vpp;
pub mod vs;
pub mod xmi;
mod xmi1;
mod xmi2;

/// Extra keys under which tool data that Cardinal does not draw is kept. Saved documents carry them.
pub mod keys {
    /// Element and diagram extra: the tool's id of the model element (or diagram).
    pub const ID: &str = "uml.id";
    /// Element extra: the tool's id of the view the element was drawn from.
    pub const VIEW_ID: &str = "uml.view_id";
    /// Element extra: the metaclass of the model element in the tool, such as `UMLClass`.
    pub const METACLASS: &str = "uml.metaclass";
    /// Diagram extra: the tool's diagram type, such as `UMLClassDiagram`.
    pub const DIAGRAM_TYPE: &str = "uml.diagram_type";
}

/// One diagram of a project converted into a Cardinal diagram.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Diagram name as shown in the tool.
    pub name: String,
    pub diagram: Diagram,
}

/// The diagrams of a project.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    /// One page per diagram, in project order.
    pub pages: Vec<Page>,
    /// Version of the tool's file format, when the file records it.
    pub version: Option<String>,
    /// Human-readable notes about content that was approximated while importing.
    pub warnings: Vec<String>,
}

impl Import {
    /// The pages of a project, or [`Error::Empty`] when there are none.
    pub fn of(pages: Vec<Page>, warnings: Vec<String>) -> Result<Import, Error> {
        if pages.is_empty() {
            return Err(Error::Empty);
        }
        Ok(Import {
            pages,
            version: None,
            warnings,
        })
    }
}

/// Why a project could not be read.
#[derive(Debug)]
pub enum Error {
    Json(serde_json::Error),
    Xml(cardinal_readers::xml::XmlError),
    /// The file is a database or archive this crate recognizes, but it could not be opened.
    Unreadable,
    /// The project lacks a part every file of its tool has, such as a table or the model file.
    Missing(String),
    /// The file holds no diagram.
    Empty,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Json(error) => f.write_str(&tr!("uml.error.json", detail = error)),
            Error::Xml(error) => error.fmt(f),
            Error::Unreadable => f.write_str(tr!("uml.error.unreadable")),
            Error::Missing(part) => f.write_str(&tr!("uml.error.missing", part = part)),
            Error::Empty => f.write_str(tr!("uml.error.empty")),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Json(error) => Some(error),
            Error::Xml(error) => Some(error),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Error::Json(error)
    }
}

impl From<cardinal_readers::xml::XmlError> for Error {
    fn from(xml_error: cardinal_readers::xml::XmlError) -> Self {
        Error::Xml(xml_error)
    }
}
