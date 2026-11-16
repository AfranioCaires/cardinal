//! Standalone XMI files (`.xmi`, `.uml`): XMI 1.x from Umbrello and older tools, XMI 2.x from the UML 2 tools.

use cardinal_readers::text::decode_text;
use cardinal_readers::xml;

use crate::{ea_xmi, model, umbrello, xmi1, xmi2, Error, Import};

/// Whether `bytes` is an XMI document holding a UML model.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = cardinal_readers::text::head(bytes, 2000);
    (head.contains("<XMI") || head.contains("<xmi:XMI") || head.contains("xmlns:xmi="))
        && (head.contains("UML") || head.contains("uml:") || head.contains("/uml"))
}

/// Reads an XMI document: its stored diagrams when there are any, or the model laid out automatically.
pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let text = decode_text(bytes);
    let doc = xml::parse(&text)?;
    let mut warnings = Vec::new();
    let v1 = text.contains("xmi.version=\"1.") || text.contains("<XMI ") || text.contains("<XMI>");
    let (model, pages) = if v1 {
        let model = xmi1::read_model(&doc);
        let pages = umbrello::pages(&doc, &model, &mut warnings);
        (model, pages)
    } else {
        let model = xmi2::read_model(&doc);
        let mut pages = xmi2::diagram_pages(&doc, &model, &mut warnings);
        pages.extend(ea_xmi::pages(&doc, &model, &mut warnings));
        (model, pages)
    };
    model::finish(&model, pages, warnings)
}
