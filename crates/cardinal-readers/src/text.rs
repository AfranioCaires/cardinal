//! Text decoding for files that do not always hold valid UTF-8.

/// Decodes file bytes to a string, dropping a UTF-8 byte order mark. Bytes that are not valid UTF-8 are read as
/// Windows-1252, the charset Java and Windows tools fall back to while declaring UTF-8.
pub fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => cp1252(bytes),
    }
}

/// The first `len` bytes of `bytes` as text, invalid UTF-8 replaced: enough for a format sniffer to look at.
pub fn head(bytes: &[u8], len: usize) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(&bytes[..bytes.len().min(len)])
}

/// Windows-1252 text.
pub fn cp1252(raw: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    raw.iter()
        .map(|&b| match b {
            0x80..=0x9f => HIGH[(b - 0x80) as usize],
            _ => b as char,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_windows_1252() {
        assert_eq!(decode_text(&[b'C', 0xF3, b'd', 0x80]), "Cód€");
        assert_eq!(decode_text("\u{feff}Có".as_bytes()), "Có");
    }
}
