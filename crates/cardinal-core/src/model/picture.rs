use std::sync::Arc;

use base64::Engine as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Image formats a picture may hold, by MIME type and the file extensions that carry it.
pub const FORMATS: &[(&str, &[&str])] = &[
    ("image/png", &["png"]),
    ("image/jpeg", &["jpg", "jpeg", "jfif"]),
    ("image/gif", &["gif"]),
    ("image/webp", &["webp"]),
    ("image/svg+xml", &["svg"]),
    ("image/bmp", &["bmp"]),
];

/// The MIME type of an image file named `path`, by its extension; `None` when it is not one of [`FORMATS`].
pub fn mime_of_path(path: &str) -> Option<&'static str> {
    let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
    FORMATS
        .iter()
        .find(|(_, exts)| exts.contains(&ext.as_str()))
        .map(|(mime, _)| *mime)
}

/// The MIME type of image `bytes`, guessed from their first bytes; `None` when they are not one of [`FORMATS`].
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    let found = [
        (head.starts_with(b"\x89PNG\r\n\x1a\n"), "image/png"),
        (head.starts_with(&[0xFF, 0xD8, 0xFF]), "image/jpeg"),
        (head.starts_with(b"GIF8"), "image/gif"),
        (
            head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP"),
            "image/webp",
        ),
        (head.starts_with(b"BM"), "image/bmp"),
        (
            trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && text.contains("<svg")),
            "image/svg+xml",
        ),
    ];
    found.iter().find(|(hit, _)| *hit).map(|(_, mime)| *mime)
}

/// An image embedded in a diagram, kept as a `data:` URL.
///
/// Cloning shares the text, so the undo history and copies of a diagram hold one copy of each image.
/// Saved files store the URL itself.
#[derive(Clone)]
pub struct Picture {
    url: Arc<str>,
    id: u64,
}

impl Picture {
    /// A picture of image `bytes` in format `mime`, such as `image/png`.
    pub fn from_bytes(mime: &str, bytes: &[u8]) -> Self {
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        Self::new(format!("data:{mime};base64,{data}"))
    }

    /// The picture a `data:image/...` URL holds; `None` for any other URL, such as a web address.
    pub fn from_url(url: &str) -> Option<Self> {
        let rest = url.trim().strip_prefix("data:")?;
        let (head, _) = rest.split_once(',')?;
        head.starts_with("image/")
            .then(|| Self::new(url.trim().to_string()))
    }

    fn new(url: String) -> Self {
        let id = fnv(url.as_bytes());
        Self {
            url: url.into(),
            id,
        }
    }

    /// The `data:` URL, ready for an SVG `href`.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// A number that differs between pictures of different content.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The MIME type of the image, such as `image/png`.
    pub fn mime(&self) -> &str {
        let head = self.header();
        head.split(';').next().unwrap_or(head)
    }

    fn header(&self) -> &str {
        self.url
            .strip_prefix("data:")
            .and_then(|r| r.split_once(','))
            .map_or("", |(h, _)| h)
    }

    /// The image file itself; `None` when the URL does not decode.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let (_, body) = self.url.split_once(',')?;
        if self.header().ends_with(";base64") {
            let clean: String = body.chars().filter(|c| !c.is_whitespace()).collect();
            return base64::engine::general_purpose::STANDARD
                .decode(clean.trim_end_matches('='))
                .or_else(|_| {
                    base64::engine::general_purpose::STANDARD_NO_PAD
                        .decode(clean.trim_end_matches('='))
                })
                .ok();
        }
        Some(percent_decode(body))
    }

    /// The image as base64 text with no header, as draw.io and Excalidraw store it.
    pub fn base64(&self) -> String {
        let (_, body) = self.url.split_once(',').unwrap_or(("", ""));
        if self.header().ends_with(";base64") {
            return body.to_string();
        }
        base64::engine::general_purpose::STANDARD.encode(percent_decode(body))
    }
}

/// 64-bit FNV-1a, a stable hash for naming pictures by content.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The bytes of URL-encoded `text`, where `%41` stands for `A`.
fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    out
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.url, &other.url) || (self.id == other.id && self.url == other.url)
    }
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({}, {} bytes)", self.mime(), self.url.len())
    }
}

impl Serialize for Picture {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.url)
    }
}

impl<'de> Deserialize<'de> for Picture {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let url = String::deserialize(deserializer)?;
        Picture::from_url(&url).ok_or_else(|| serde::de::Error::custom("not an image data URL"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_come_back_from_the_url() {
        let picture = Picture::from_bytes("image/png", b"\x89PNG\r\n\x1a\nabc");
        assert_eq!(picture.mime(), "image/png");
        assert_eq!(picture.bytes().unwrap(), b"\x89PNG\r\n\x1a\nabc");
        assert_eq!(Picture::from_url(picture.url()), Some(picture.clone()));
        assert_eq!(sniff(&picture.bytes().unwrap()), Some("image/png"));
    }

    #[test]
    fn plain_svg_urls_decode_too() {
        let picture = Picture::from_url("data:image/svg+xml,%3Csvg%3E%3C/svg%3E").unwrap();
        assert_eq!(picture.bytes().unwrap(), b"<svg></svg>");
        assert_eq!(picture.base64(), "PHN2Zz48L3N2Zz4=");
        assert!(Picture::from_url("https://example.com/a.png").is_none());
    }

    #[test]
    fn file_names_and_contents_name_their_format() {
        assert_eq!(mime_of_path("C:/x/Photo.JPG"), Some("image/jpeg"));
        assert_eq!(mime_of_path("model.drawio"), None);
        assert_eq!(
            sniff(b"<?xml version=\"1.0\"?><svg/>"),
            Some("image/svg+xml")
        );
        assert_eq!(sniff(b"hello"), None);
    }
}
