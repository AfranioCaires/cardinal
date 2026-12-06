//! A ZIP writer for in-memory packages: deflated entries, no encryption, no ZIP64.

use miniz_oxide::deflate::compress_to_vec;

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// ZIP version 2.0, enough for deflate.
const VERSION: u16 = 20;
/// The general purpose flag that marks file names as UTF-8.
const UTF8: u16 = 1 << 11;
const DEFLATE: u16 = 8;
const LEVEL: u8 = 6;

/// One finished entry, kept to write the central directory after the data.
struct Written {
    name: String,
    crc: u32,
    compressed: u32,
    size: u32,
    offset: u32,
}

/// Packs `entries` (name and content) into a ZIP archive, in order.
///
/// OOXML wants `[Content_Types].xml` first, so callers list it first.
pub fn pack<Name: AsRef<str>>(entries: &[(Name, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut written = Vec::with_capacity(entries.len());
    for (name, data) in entries {
        let deflated = compress_to_vec(data, LEVEL);
        let entry = Written {
            name: name.as_ref().to_string(),
            crc: crc32(data),
            compressed: deflated.len() as u32,
            size: data.len() as u32,
            offset: out.len() as u32,
        };
        out.extend(LOCAL.to_le_bytes());
        header(&mut out, &entry);
        out.extend((entry.name.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(entry.name.as_bytes());
        out.extend(deflated);
        written.push(entry);
    }
    let directory = out.len() as u32;
    for entry in &written {
        out.extend(CENTRAL.to_le_bytes());
        out.extend(VERSION.to_le_bytes());
        header(&mut out, entry);
        out.extend((entry.name.len() as u16).to_le_bytes());
        // Extra field, comment, disk number, internal and external attributes, all empty.
        out.extend([0u8; 12]);
        out.extend(entry.offset.to_le_bytes());
        out.extend(entry.name.as_bytes());
    }
    let size = out.len() as u32 - directory;
    out.extend(END.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((written.len() as u16).to_le_bytes());
    out.extend((written.len() as u16).to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(directory.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// The fields the local and the central headers share: version, flags, method, date, checksum and sizes.
fn header(out: &mut Vec<u8>, entry: &Written) {
    out.extend(VERSION.to_le_bytes());
    out.extend(UTF8.to_le_bytes());
    out.extend(DEFLATE.to_le_bytes());
    // 1980-01-01 00:00, the earliest date ZIP can say, keeps the output reproducible.
    out.extend(0u16.to_le_bytes());
    out.extend(0x0021u16.to_le_bytes());
    out.extend(entry.crc.to_le_bytes());
    out.extend(entry.compressed.to_le_bytes());
    out.extend(entry.size.to_le_bytes());
}

/// The CRC-32 ZIP uses (polynomial 0xEDB88320), computed bit by bit: packages are a few kilobytes.
pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}
