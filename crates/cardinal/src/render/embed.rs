use cardinal_core::project::Project;
use cardinal_core::Diagram;

/// Keyword of the PNG text chunk, and id of the SVG `metadata` element, that carry the Cardinal project.
const NATIVE_KEY: &str = "cardinal";
/// Keyword of the PNG text chunk draw.io reads its diagram from.
const DRAWIO_KEY: &str = "mxfile";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// One diagram written twice: as a Cardinal project, which reopens without loss, and as a draw.io file, which draw.io can edit.
pub struct Payload {
    pub native: String,
    pub drawio: String,
}

impl Payload {
    /// Both forms of `diagram`, as a project holding that one model.
    pub fn of(diagram: &Diagram) -> Self {
        let mut project = Project::new(diagram.name.clone());
        project.add_model(diagram.clone());
        Self {
            native: cardinal_core::format::write(&project).unwrap_or_default(),
            drawio: cardinal_drawio::write(&[(
                diagram.name.as_str(),
                &crate::render::services::drawio_ready(diagram),
            )]),
        }
    }
}

/// A diagram found inside an image, in the best form the image had.
#[derive(Debug, PartialEq)]
pub enum Embedded {
    Native(String),
    Drawio(String),
}

/// Whether `bytes` start like a PNG file.
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(PNG_SIGNATURE)
}

/// Whether `bytes` look like an SVG document.
pub fn is_svg(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    head.trim_start().starts_with("<svg") || (head.contains("<?xml") && head.contains("<svg"))
}

/// The diagram stored in a PNG or SVG exported with the diagram embedded, if `bytes` is one.
pub fn extract(bytes: &[u8]) -> Option<Embedded> {
    if is_png(bytes) {
        return png_extract(bytes);
    }
    if is_svg(bytes) {
        return svg_extract(&String::from_utf8_lossy(bytes));
    }
    None
}

/// Percent-encodes `text` the way JavaScript's `encodeURIComponent` does, which is how draw.io stores text in PNG
/// chunks.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        let keep = byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte);
        if keep {
            out.push(byte as char);
            continue;
        }
        out.push_str(&format!("%{byte:02X}"));
    }
    out
}

/// Reverses [`percent_encode`]; malformed escapes are kept as they are.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// CRC-32 as PNG chunks use it (ISO 3309, reflected, polynomial `0xEDB88320`).
fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in parts.iter().flat_map(|p| p.iter()) {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// A PNG `tEXt` chunk holding `keyword` and `text`.
fn text_chunk(keyword: &str, text: &str) -> Vec<u8> {
    let mut data = keyword.as_bytes().to_vec();
    data.push(0);
    data.extend_from_slice(text.as_bytes());
    let mut chunk = (data.len() as u32).to_be_bytes().to_vec();
    chunk.extend_from_slice(b"tEXt");
    chunk.extend_from_slice(&data);
    chunk.extend_from_slice(&crc32(&[b"tEXt", &data]).to_be_bytes());
    chunk
}

/// Every chunk of `png` as (type, data), stopping at the first truncated one.
fn chunks(png: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut v = Vec::new();
    let mut at = PNG_SIGNATURE.len();
    while at + 12 <= png.len() {
        let len = u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as usize;
        let end = at + 12 + len;
        if end > png.len() {
            break;
        }
        v.push((&png[at + 4..at + 8], &png[at + 8..at + 8 + len]));
        at = end;
    }
    v
}

/// `png` with the payload added as two `tEXt` chunks right after the header. Returns `png` unchanged when it has no header.
pub fn png_embed(png: &[u8], payload: &Payload) -> Vec<u8> {
    let Some((kind, data)) = chunks(png).first().copied() else {
        return png.to_vec();
    };
    if kind != b"IHDR" {
        return png.to_vec();
    }
    let split = PNG_SIGNATURE.len() + 12 + data.len();
    let mut out = png[..split].to_vec();
    out.extend(text_chunk(DRAWIO_KEY, &percent_encode(&payload.drawio)));
    out.extend(text_chunk(NATIVE_KEY, &percent_encode(&payload.native)));
    out.extend_from_slice(&png[split..]);
    out
}

/// The diagram in the text chunks of `png`, preferring the Cardinal project over the draw.io file.
fn png_extract(png: &[u8]) -> Option<Embedded> {
    let mut drawio = None;
    for (kind, data) in chunks(png) {
        if kind != b"tEXt" {
            continue;
        }
        let Some(nul) = data.iter().position(|b| *b == 0) else {
            continue;
        };
        let text = || percent_decode(&String::from_utf8_lossy(&data[nul + 1..]));
        match &data[..nul] {
            k if k == NATIVE_KEY.as_bytes() => return Some(Embedded::Native(text())),
            k if k == DRAWIO_KEY.as_bytes() => drawio = Some(Embedded::Drawio(text())),
            _ => {}
        }
    }
    drawio
}

/// Escapes `text` for an XML attribute or text node, newlines included so attribute values keep them.
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
}

/// Reverses [`xml_escape`], plus any other numeric character reference.
fn xml_unescape(escaped: &str) -> String {
    let mut out = String::with_capacity(escaped.len());
    let mut rest = escaped;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else { break };
        let entity = &rest[1..end];
        let named = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => None,
        };
        let numeric = || {
            let text = entity.strip_prefix('#')?;
            let code = match text.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => text.parse().ok()?,
            };
            char::from_u32(code)
        };
        match named.or_else(numeric) {
            Some(character) => {
                out.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The attribute and element that put the payload into an SVG: `content` on the root, which draw.io opens, and a `metadata` element for Cardinal.
pub fn svg_parts(payload: &Payload) -> (String, String) {
    (
        format!(" content=\"{}\"", xml_escape(&payload.drawio)),
        format!(
            "<metadata id=\"{NATIVE_KEY}\">{}</metadata>\n",
            xml_escape(&payload.native)
        ),
    )
}

/// The diagram in an SVG written with [`svg_parts`], preferring the Cardinal project over the draw.io file.
fn svg_extract(svg: &str) -> Option<Embedded> {
    let open = format!("<metadata id=\"{NATIVE_KEY}\">");
    if let Some(start) = svg.find(&open) {
        let body = &svg[start + open.len()..];
        if let Some(end) = body.find("</metadata>") {
            return Some(Embedded::Native(xml_unescape(&body[..end])));
        }
    }
    let root = &svg[svg.find("<svg")?..];
    let root = &root[..root.find('>')?];
    let start = root.find(" content=\"")? + " content=\"".len();
    let len = root[start..].find('"')?;
    Some(Embedded::Drawio(xml_unescape(&root[start..start + len])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload() -> Payload {
        Payload {
            native: "{\"name\":\"Ação & <co>\"}\nline".into(),
            drawio: "<mxfile><diagram name=\"a b\">x</diagram></mxfile>".into(),
        }
    }

    #[test]
    fn percent_encoding_round_trips_and_matches_encode_uri_component() {
        assert_eq!(percent_encode("a b<é>"), "a%20b%3C%C3%A9%3E");
        let text = "plain (ok) 100% \"quoted\" ção";
        assert_eq!(percent_decode(&percent_encode(text)), text);
    }

    #[test]
    fn an_exported_selection_opens_again_with_only_what_was_selected() {
        use crate::render::export::{png_with, svg_with, ImageOptions};
        use cardinal_core::{DiagramKind, ElementKind, Rect};
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "shop");
        let order = diagram.add(
            ElementKind::Entity,
            Rect::new(0.0, 0.0, 100.0, 40.0),
            "Order",
        );
        diagram.add(
            ElementKind::Entity,
            Rect::new(200.0, 0.0, 100.0, 40.0),
            "Client",
        );
        let image_options = ImageOptions {
            only: vec![order],
            transparent: true,
            embed: true,
        };
        let svg = svg_with(&diagram, &image_options).into_bytes();
        for (file, bytes) in [
            ("a.png", png_with(&diagram, &image_options, 1.0).unwrap()),
            ("a.svg", svg),
        ] {
            let docs = crate::io::open_bytes(bytes, file, None, &mut 0).unwrap();
            let texts: Vec<&str> = docs[0]
                .diagram
                .elements
                .iter()
                .map(|e| e.text.as_str())
                .collect();
            assert_eq!(texts, ["Order"], "{file}");
            assert!(docs[0].path.is_none());
        }
        let plain = png_with(&diagram, &ImageOptions::default(), 1.0).unwrap();
        assert!(crate::io::open_bytes(plain, "b.png", None, &mut 0).is_err());
    }

    #[test]
    fn crc_matches_the_png_reference_value() {
        assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
    }

    #[test]
    fn png_payload_comes_back_and_the_native_form_wins() {
        let mut png = PNG_SIGNATURE.to_vec();
        let ihdr = [0u8; 13];
        png.extend((13u32).to_be_bytes());
        png.extend(b"IHDR");
        png.extend(ihdr);
        png.extend(crc32(&[b"IHDR", &ihdr]).to_be_bytes());
        png.extend(0u32.to_be_bytes());
        png.extend(b"IEND");
        png.extend(crc32(&[b"IEND"]).to_be_bytes());
        let sample = payload();
        let out = png_embed(&png, &sample);
        assert_eq!(extract(&out), Some(Embedded::Native(sample.native)));
        let kinds: Vec<&[u8]> = chunks(&out).into_iter().map(|(k, _)| k).collect();
        assert_eq!(kinds, [b"IHDR", b"tEXt", b"tEXt", b"IEND"]);
        assert_eq!(extract(&png), None);
    }

    #[test]
    fn svg_payload_comes_back_and_draw_io_content_is_a_fallback() {
        let sample = payload();
        let (attr, meta) = svg_parts(&sample);
        let full = format!("<svg xmlns=\"x\"{attr}>\n{meta}<rect/></svg>");
        assert_eq!(
            extract(full.as_bytes()),
            Some(Embedded::Native(sample.native.clone()))
        );
        let drawio_only = format!("<?xml version=\"1.0\"?>\n<svg{attr}><rect/></svg>");
        assert_eq!(
            extract(drawio_only.as_bytes()),
            Some(Embedded::Drawio(sample.drawio))
        );
        assert_eq!(extract(b"<svg><rect/></svg>"), None);
    }
}
