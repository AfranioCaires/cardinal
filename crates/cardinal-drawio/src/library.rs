use cardinal_core::{layout, Diagram};
use serde::{Deserialize, Serialize};

use crate::xml::{self, Node};
use crate::{decode, read, write, Error};

/// One shape of a draw.io custom library, as stored in the JSON array inside `<mxlibrary>`.
#[derive(Serialize, Deserialize)]
struct Entry {
    /// An `<mxGraphModel>`, as XML or compressed. Image entries have `data` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    xml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default)]
    w: f32,
    #[serde(default)]
    h: f32,
}

/// Reads a draw.io custom library file, returning each shape's title (empty when it has none) and content.
///
/// Image-only entries are skipped, since they carry no cells.
pub fn read_library(text: &str) -> Result<Vec<(String, Diagram)>, Error> {
    let root = xml::parse(text.trim_start_matches('\u{feff}').trim())?;
    if root.name != "mxlibrary" {
        return Err(Error::NotDrawio(root.name));
    }
    let entries: Vec<Entry> =
        serde_json::from_str(root.text.trim()).map_err(|e| Error::Library(e.to_string()))?;
    let mut out = Vec::new();
    for (i, entry) in entries.into_iter().enumerate() {
        let Some(text) = entry.xml.filter(|x| !x.trim().is_empty()) else {
            continue;
        };
        let title = entry.title.unwrap_or_default();
        let model = if text.trim_start().starts_with('<') {
            text
        } else {
            decode::compressed(&text).map_err(|reason| Error::Compressed {
                page: title.clone(),
                reason: format!("entry {}: {reason}", i + 1),
            })?
        };
        let Some(page) = read(&model)?.into_iter().next() else {
            continue;
        };
        out.push((title, page.diagram));
    }
    Ok(out)
}

/// Writes `(title, diagram)` pairs as a draw.io custom library, which draw.io opens from File > Open Library.
pub fn write_library(items: &[(&str, &Diagram)]) -> String {
    let entries: Vec<Entry> = items
        .iter()
        .map(|(title, diagram)| {
            let size = layout::extent(diagram).unwrap_or_default();
            Entry {
                xml: Some(write::model(diagram).to_xml()),
                title: Some(title.to_string()),
                w: size.w.round(),
                h: size.h.round(),
            }
        })
        .collect();
    let mut lib = Node::new("mxlibrary");
    lib.text = serde_json::to_string(&entries).unwrap_or_else(|_| "[]".into());
    lib.to_xml()
}
