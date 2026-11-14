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
//! - [`xmi`]: XMI files: UML 1.x (Umbrello, older tools) through [`xmi1`], UML 2.x (Papyrus/Eclipse `.uml`,
//!   Enterprise Architect, MagicDraw, Modelio...) through [`xmi2`]. The shared model is in [`model`].
//! - [`vs`]: Visual Studio modeling project models (`.uml`).
//! - [`vpp`]: Visual Paradigm projects (`.vpp`), read from their SQLite database.
//! - [`ea`]: Enterprise Architect projects (`.eap` Jet and `.qea` SQLite databases).
//! - [`axmz`]: Astah SysML and System Safety projects (`.axmz`).
//! - [`plantuml`]: PlantUML text (`.puml`), laid out automatically.
//! - [`mermaid`]: Mermaid class, sequence and state diagrams, read through the PlantUML reader.

use cardinal_core::Diagram;

pub mod argouml;
pub mod axmz;
pub(crate) mod build;
pub mod ea;
pub mod mermaid;
pub mod model;
pub mod plantuml;
mod plantuml_c4;
pub mod staruml;
pub mod umlet;
pub mod vpp;
pub mod vs;
pub mod xmi;
pub mod xmi1;
pub mod xmi2;

/// Extra keys under which tool data that Cardinal does not draw is kept.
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
    /// Human-readable notes about content that was approximated while importing.
    pub warnings: Vec<String>,
}

/// Whether `bytes` is a project of one of the tools this crate reads.
pub fn looks_like(bytes: &[u8]) -> bool {
    staruml::looks_like(bytes)
        || umlet::looks_like(bytes)
        || argouml::looks_like(bytes)
        || axmz::looks_like(bytes)
        || ea::looks_like(bytes)
        || vpp::looks_like(bytes)
        || vs::looks_like(bytes)
        || xmi::looks_like(bytes)
        || plantuml::looks_like(bytes)
}

/// Reads a project of any supported tool, with the name of its format (such as `StarUML · .mdj`).
pub fn read(bytes: &[u8]) -> Result<(Import, &'static str), Error> {
    if staruml::looks_like(bytes) {
        return Ok((staruml::read(bytes)?, "StarUML · .mdj"));
    }
    if umlet::looks_like(bytes) {
        return Ok((umlet::read(bytes)?, "UMLet · .uxf"));
    }
    if argouml::looks_like(bytes) {
        return Ok((argouml::read(bytes)?, "ArgoUML · .zargo"));
    }
    if axmz::looks_like(bytes) {
        return Ok((axmz::read(bytes)?, "Astah SysML · .axmz"));
    }
    if ea::looks_like(bytes) {
        return Ok((ea::read(bytes)?, "Enterprise Architect · .eap/.qea"));
    }
    if vpp::looks_like(bytes) {
        return Ok((vpp::read(bytes)?, "Visual Paradigm · .vpp"));
    }
    if vs::looks_like(bytes) {
        return Ok((vs::read(bytes)?, "Visual Studio UML · .uml"));
    }
    if xmi::looks_like(bytes) {
        return Ok((xmi::read(bytes)?, "XMI (UML)"));
    }
    if plantuml::looks_like(bytes) {
        return Ok((plantuml::read(bytes)?, "PlantUML"));
    }
    Err(Error::Empty)
}

/// Why a project could not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid XML: {0}")]
    Xml(String),
    #[error("the file holds no diagram")]
    Empty,
}
