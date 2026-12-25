use cardinal_core::Diagram;

/// Colors, fonts and the other small conversions between Excalidraw element fields and Cardinal values.
mod format;
/// Reading `.excalidraw` scenes and Excalidraw clipboard JSON into Cardinal diagrams.
mod read;
/// Writing Cardinal diagrams as `.excalidraw` scenes.
mod write;

/// Round trips and mappings on small inline scenes.
#[cfg(test)]
mod tests;

/// Extra keys under which Excalidraw data that Cardinal does not model is preserved.
pub mod keys {
    /// Element extra: the original element JSON, used as the base when writing so unmodeled fields survive.
    pub const ELEMENT: &str = "excalidraw.element";
    /// Element extra: the original element id, reused when writing.
    pub const ID: &str = "excalidraw.id";
    /// Element extra: the JSON of the bound text element folded into this element.
    pub const TEXT: &str = "excalidraw.text";
    /// Field of an element's `customData` holding the Cardinal shape it was exported from.
    pub const SHAPE: &str = cardinal_core::codec::SHAPE_KEY;
    /// Field of an element's `customData` holding the bundled service icon it shows.
    pub const ICON: &str = cardinal_core::codec::ICON_KEY;
}

pub use read::read;
pub use write::write;

/// An Excalidraw scene converted into a Cardinal diagram.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// The scene as a [`cardinal_core::DiagramKind::Excalidraw`] board.
    pub diagram: Diagram,
    /// Human-readable notes about content that was approximated or left out while importing.
    pub warnings: Vec<String>,
}

/// Why an Excalidraw document could not be read. Displays as a translated message.
#[derive(Debug)]
pub enum Error {
    /// The text is not valid JSON.
    Json(String),
    /// The JSON parsed but is not an Excalidraw scene or clipboard payload.
    NotExcalidraw,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use cardinal_i18n::tr;
        f.write_str(&match self {
            Error::Json(reason) => tr!("excalidraw.error.json", reason = reason),
            Error::NotExcalidraw => tr!("excalidraw.error.not_excalidraw").to_string(),
        })
    }
}

impl std::error::Error for Error {}

/// Whether `input` looks like an Excalidraw scene or clipboard payload.
///
/// Only the first few kilobytes are inspected, so this is cheap enough to call on every paste.
pub fn looks_like_excalidraw(input: impl AsRef<[u8]>) -> bool {
    let bytes = input.as_ref();
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let compact: String = head.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("\"type\":\"excalidraw\"")
        || compact.contains("\"type\":\"excalidraw/clipboard\"")
}
