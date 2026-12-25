use cardinal_core::Diagram;

/// Reading and writing BPMN 2.0 XML (`.bpmn`), as bpmn.io and Camunda Modeler save it.
pub mod bpmn;
/// The draw.io conventions shared by the reader and the writer.
mod codec;
/// Decoding of compressed `<diagram>` payloads and URL-encoded clipboard content.
mod decode;
/// Reading and writing draw.io custom shape libraries (`<mxlibrary>`).
mod library;
/// Reading `.drawio` files and clipboard XML into Cardinal diagrams.
mod read;
/// Parsing, editing and re-serializing draw.io style strings.
mod style;
/// Writing Cardinal diagrams as an uncompressed `<mxfile>`.
mod write;
/// A minimal owned XML tree on top of `quick-xml`, used for both reading and writing.
mod xml;

/// Unit tests with small inline fixtures.
#[cfg(test)]
mod tests;

/// Extra keys under which draw.io data that Cardinal does not model is preserved.
///
/// Element keys live in [`cardinal_core::Element::extra`], diagram keys in [`Diagram::extra`].
pub mod keys {
    /// Style key naming the bundled service icon a shape shows, read back into [`cardinal_core::extra::ICON`].
    pub const ICON: &str = cardinal_core::codec::ICON_KEY;
    /// Element extra: the original `style` attribute of the cell, used as the base when writing.
    pub const STYLE: &str = "drawio.style";
    /// Element extra: the original cell id, reused when writing so links into the file stay valid.
    pub const ID: &str = "drawio.id";
    /// Element extra: the original parent cell id (a layer, group or container).
    pub const PARENT: &str = "drawio.parent";
    /// Element extra: the raw HTML label, kept when it carried markup that plain text loses.
    pub const VALUE_HTML: &str = "drawio.value_html";
    /// Element extra: tag name of the `<UserObject>` or `<object>` wrapper around the cell.
    pub const WRAPPER: &str = "drawio.wrapper";
    /// Element extra prefix: attributes of the wrapper other than `id` and `label`.
    pub const WRAPPER_ATTR: &str = "drawio.object.";
    /// Element extra prefix: `mxCell` attributes Cardinal does not model, such as `connectable` or `collapsed`.
    pub const CELL_ATTR: &str = "drawio.cell.";
    /// Element extra prefix: `mxGeometry` attributes other than the bounds, such as `relative`.
    pub const GEOMETRY_ATTR: &str = "drawio.geometry.";
    /// Element extra: raw XML of `mxGeometry` children Cardinal does not model, such as `alternateBounds`.
    pub const GEOMETRY_XML: &str = "drawio.geometry_xml";
    /// Element extra: `x,y` label offset of a vertex with relative geometry.
    pub const OFFSET: &str = "drawio.offset";
    /// Line extra: original source id when it does not resolve to a Cardinal element.
    pub const SOURCE: &str = "drawio.source";
    /// Line extra: original target id when it does not resolve to a Cardinal element.
    pub const TARGET: &str = "drawio.target";
    /// Line extra prefix: raw XML of the label cell folded into the line, suffixed `a`, `b` or `m`.
    pub const LABEL_CELL: &str = "drawio.label.";

    /// Diagram extra: the `id` of the `<diagram>` element.
    pub const PAGE_ID: &str = cardinal_core::extra::PAGE_ID;
    /// Diagram extra: an empty `<mxGraphModel>` carrying the original model attributes (grid, page size...).
    pub const MODEL: &str = "drawio.model";
    /// Diagram extra: id of the root cell, usually `0`.
    pub const ROOT_ID: &str = "drawio.root_id";
    /// Diagram extra: raw XML of every layer cell in order; the first is the default layer.
    pub const LAYERS: &str = "drawio.layers";
    /// On a [`cardinal_core::Layer`]: the layer cell it was read from, as XML.
    pub const LAYER_CELL: &str = "drawio.layer_cell";
    /// Diagram extra: raw XML of structural cells (groups) that are not Cardinal elements.
    pub const STRUCTURAL: &str = "drawio.structural";
}

pub use library::{read_library, write_library};
pub use read::read;
pub use write::write;

/// One draw.io page converted into a Cardinal diagram.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Page name as shown on the draw.io tab, or a generated `Page-N`.
    pub name: String,
    /// The page content as a [`cardinal_core::DiagramKind::Free`] diagram.
    pub diagram: Diagram,
    /// Human-readable notes about content that was approximated while importing.
    pub warnings: Vec<String>,
}

/// Why a draw.io document could not be read. Displays as a translated message.
#[derive(Debug)]
pub enum Error {
    /// The text is not well-formed XML.
    Xml(String),
    /// The XML parsed but has no `<mxfile>`, `<diagram>` or `<mxGraphModel>` root.
    NotDrawio(String),
    /// A compressed page could not be decoded.
    Compressed { page: String, reason: String },
    /// An `<mxlibrary>` whose content is not the expected JSON list of shapes.
    Library(String),
    /// The XML parsed but its root is not a BPMN `<definitions>`.
    NotBpmn(String),
    /// A BPMN document with no BPMNDI shapes to draw.
    NoBpmnDrawing,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use cardinal_i18n::tr;
        f.write_str(&match self {
            Error::Xml(reason) => tr!("drawio.error.xml", reason = reason),
            Error::NotDrawio(root) => tr!("drawio.error.not_drawio", root = root),
            Error::Compressed { page, reason } => {
                tr!("drawio.error.compressed", page = page, reason = reason)
            }
            Error::Library(reason) => tr!("drawio.error.library", reason = reason),
            Error::NotBpmn(root) => tr!("drawio.error.not_bpmn", root = root),
            Error::NoBpmnDrawing => tr!("drawio.error.no_bpmn_drawing").to_string(),
        })
    }
}

impl std::error::Error for Error {}

/// Whether `input` looks like draw.io content: a file, a bare graph model or URL-encoded clipboard data.
///
/// Only the first few kilobytes are inspected, so this is cheap enough to call on every paste.
pub fn looks_like_drawio(input: impl AsRef<[u8]>) -> bool {
    let bytes = input.as_ref();
    let head = &bytes[..bytes.len().min(4096)];
    let head = String::from_utf8_lossy(head);
    let lower = head.to_ascii_lowercase();
    ["<mxfile", "<mxgraphmodel", "%3cmxgraphmodel", "%3cmxfile"]
        .iter()
        .any(|needle| lower.contains(needle))
}
