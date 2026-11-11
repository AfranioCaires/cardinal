use base64::Engine;
use percent_encoding::percent_decode_str;

/// Decodes the text of a compressed `<diagram>`: base64, then raw deflate, then URL decoding.
///
/// Very old files skipped the URL encoding step, so inflated text that already starts with
/// `<` is returned as is.
pub(crate) fn compressed(text: &str) -> Result<String, String> {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(cleaned.as_bytes())
        .map_err(|e| format!("base64: {e}"))?;
    let inflated =
        miniz_oxide::inflate::decompress_to_vec(&bytes).map_err(|e| format!("inflate: {e:?}"))?;
    let inflated = String::from_utf8(inflated).map_err(|e| format!("utf-8: {e}"))?;
    if inflated.trim_start().starts_with('<') {
        return Ok(inflated);
    }
    url(&inflated)
}

/// Undoes `encodeURIComponent`, as used in compressed pages and clipboard data.
pub(crate) fn url(text: &str) -> Result<String, String> {
    percent_decode_str(text)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|e| format!("utf-8: {e}"))
}

/// Inverse of [`compressed`], producing what draw.io writes for a compressed page.
#[cfg(test)]
pub(crate) fn compress(xml: &str) -> String {
    use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
    // The characters `encodeURIComponent` leaves alone.
    const URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'!')
        .remove(b'~')
        .remove(b'*')
        .remove(b'\'')
        .remove(b'(')
        .remove(b')');
    let encoded = utf8_percent_encode(xml, URI_COMPONENT).to_string();
    let deflated = miniz_oxide::deflate::compress_to_vec(encoded.as_bytes(), 6);
    base64::engine::general_purpose::STANDARD.encode(deflated)
}
