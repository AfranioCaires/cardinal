//! Just enough of the ZIP format to pull one entry out of an archive: the central directory, stored and deflated entries.
//!
//! Several modeling tools save projects as ZIP archives: Astah (`.asta`), ArgoUML (`.zargo`), new Astah
//! (`.axmz`). Encryption, ZIP64 and spanned archives are not supported.

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Whether `bytes` starts like a ZIP archive.
pub fn is_zip(bytes: &[u8]) -> bool {
    u32_at(bytes, 0) == Some(LOCAL)
}

/// One entry of the central directory.
pub struct Entry {
    pub name: String,
    method: u16,
    compressed: usize,
    size: usize,
    local: usize,
}

/// Entries of the archive, in directory order. Empty when the end of central directory record is missing.
pub fn entries(bytes: &[u8]) -> Vec<Entry> {
    // The end record is at least 22 bytes and may be followed by a comment of up to 64 KiB.
    let lo = bytes.len().saturating_sub(22 + 0xFFFF);
    let Some(end) = (lo..=bytes.len().saturating_sub(22))
        .rev()
        .find(|&i| u32_at(bytes, i) == Some(END))
    else {
        return Vec::new();
    };
    let count = u16_at(bytes, end + 10).unwrap_or(0) as usize;
    let mut at = u32_at(bytes, end + 16).unwrap_or(0) as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(bytes, at) != Some(CENTRAL) {
            break;
        }
        let (
            Some(method),
            Some(compressed),
            Some(size),
            Some(name_len),
            Some(extra_len),
            Some(comment_len),
            Some(local),
        ) = (
            u16_at(bytes, at + 10),
            u32_at(bytes, at + 20),
            u32_at(bytes, at + 24),
            u16_at(bytes, at + 28),
            u16_at(bytes, at + 30),
            u16_at(bytes, at + 32),
            u32_at(bytes, at + 42),
        )
        else {
            break;
        };
        let name = bytes
            .get(at + 46..at + 46 + name_len as usize)
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .unwrap_or_default();
        out.push(Entry {
            name,
            method,
            compressed: compressed as usize,
            size: size as usize,
            local: local as usize,
        });
        at += 46 + name_len as usize + extra_len as usize + comment_len as usize;
    }
    out
}

/// The uncompressed content of `entry`, or `None` for an unsupported method or a damaged archive.
pub fn extract(bytes: &[u8], entry: &Entry) -> Option<Vec<u8>> {
    if u32_at(bytes, entry.local)? != LOCAL {
        return None;
    }
    let name_len = u16_at(bytes, entry.local + 26)? as usize;
    let extra_len = u16_at(bytes, entry.local + 28)? as usize;
    let start = entry.local + 30 + name_len + extra_len;
    let data = bytes.get(start..start.checked_add(entry.compressed)?)?;
    match entry.method {
        0 => Some(data.to_vec()),
        8 => {
            let out = miniz_oxide::inflate::decompress_to_vec(data).ok()?;
            (entry.size == 0 || out.len() == entry.size).then_some(out)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-entry stored archive built by hand.
    fn stored(name: &str, data: &[u8]) -> Vec<u8> {
        let mut archive = Vec::new();
        let name_len = name.len() as u16;
        let len = data.len() as u32;
        archive.extend(LOCAL.to_le_bytes());
        archive.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        archive.extend(len.to_le_bytes());
        archive.extend(len.to_le_bytes());
        archive.extend(name_len.to_le_bytes());
        archive.extend(0u16.to_le_bytes());
        archive.extend(name.as_bytes());
        archive.extend(data);
        let cd = archive.len() as u32;
        archive.extend(CENTRAL.to_le_bytes());
        archive.extend([20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        archive.extend(len.to_le_bytes());
        archive.extend(len.to_le_bytes());
        archive.extend(name_len.to_le_bytes());
        archive.extend([0; 12]);
        archive.extend(0u32.to_le_bytes());
        archive.extend(name.as_bytes());
        let cd_len = archive.len() as u32 - cd;
        archive.extend(END.to_le_bytes());
        archive.extend([0, 0, 0, 0, 1, 0, 1, 0]);
        archive.extend(cd_len.to_le_bytes());
        archive.extend(cd.to_le_bytes());
        archive.extend([0, 0]);
        archive
    }

    #[test]
    fn reads_a_stored_entry() {
        let archive = stored("project/EntityStore", b"hello");
        assert!(is_zip(&archive));
        let es = entries(&archive);
        assert_eq!(es.len(), 1);
        assert_eq!(es[0].name, "project/EntityStore");
        assert_eq!(extract(&archive, &es[0]).as_deref(), Some(&b"hello"[..]));
    }
}
