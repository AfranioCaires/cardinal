//! Export of Cardinal diagrams and documents as editable Office files: Visio drawings (`.vsdx`), PowerPoint slides
//! (`.pptx`) and Word documents (`.docx`).
//!
//! All are Office Open XML packages. In a drawing every node becomes a shape with the diagram's position, text and
//! colors, and every line becomes a connector glued to its two shapes, so the file stays editable in Visio,
//! PowerPoint and LibreOffice. Kinds that draw a special glyph (entity-relationship, UML, BPMN, data flow, network
//! devices...) are written as the closest basic shape with the same text, which loses what the glyph draws inside
//! the outline: UML compartment rules, crow's feet and other end decorations, icons, pictures, rotation and curved
//! bends. A Word document is written from a neutral [`docx::Document`] that the caller builds.

/// Word packages.
pub mod docx;
/// PowerPoint packages.
pub mod pptx;
/// The positioned shapes and connectors both writers draw.
pub mod scene;
/// Visio packages.
pub mod vsdx;
mod xml;
mod zip;

#[cfg(test)]
mod tests;

pub use docx::write as write_docx;
pub use pptx::{
    write as write_pptx, write_deck as write_pptx_deck, write_slides as write_pptx_slides,
};
pub use scene::Scene;
pub use vsdx::{write as write_vsdx, write_page as write_vsdx_page};

use xml::Xml;

/// `docProps/core.xml`, the same in every package; `title` may be empty.
fn core_properties(title: &str) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "cp:coreProperties",
        &[
            (
                "xmlns:cp",
                "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
            ),
            ("xmlns:dc", "http://purl.org/dc/elements/1.1/"),
            ("xmlns:dcterms", "http://purl.org/dc/terms/"),
            ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ],
    );
    if !title.is_empty() {
        xml.start("dc:title", &[]).text(title).end();
    }
    xml.start("dc:creator", &[]).text("Cardinal").end();
    xml.finish()
}

/// `docProps/app.xml` naming the application the file claims to be for.
fn app_properties(application: &str) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start(
        "Properties",
        &[(
            "xmlns",
            "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
        )],
    );
    xml.start("Application", &[]).text(application).end();
    xml.finish()
}
