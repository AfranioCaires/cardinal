//! Standalone XMI files (`.xmi`, `.uml`): XMI 1.x from Umbrello and older tools, XMI 2.x from the UML 2 tools.

use cardinal_legacy::xml;

use crate::{model, xmi1, xmi2, Error, Import};

/// Whether `bytes` is an XMI document holding a UML model.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2000)]);
    (head.contains("<XMI") || head.contains("<xmi:XMI") || head.contains("xmlns:xmi="))
        && (head.contains("UML") || head.contains("uml:") || head.contains("/uml"))
}

/// Reads an XMI document: its stored diagrams when there are any, or the model laid out automatically.
pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let text = xml::decode_text(bytes);
    let doc = xml::parse(&text).map_err(|e| Error::Xml(e.to_string()))?;
    let mut warnings = Vec::new();
    let v1 = text.contains("xmi.version=\"1.") || text.contains("<XMI ") || text.contains("<XMI>");
    let (m, mut pages) = if v1 {
        let m = xmi1::read_model(&doc);
        let pages = xmi1::umbrello_pages(&doc, &m, &mut warnings);
        (m, pages)
    } else {
        let m = xmi2::read_model(&doc);
        let pages = xmi2::diagram_pages(&doc, &m, &mut warnings);
        (m, pages)
    };
    if pages.is_empty() {
        pages = model::auto_pages(&m);
        if !pages.is_empty() {
            warnings.push(
                "the file holds no diagram layout; the model was laid out automatically".into(),
            );
        }
    }
    if pages.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Import { pages, warnings })
}
