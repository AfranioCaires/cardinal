//! Images placed on Astah diagrams.
//!
//! An `ImagePresentation` keeps its picture decoded, as `imageWidth × imageHeight` ARGB pixels in the
//! `int[]` `imagePixels`, row by row from the top. They are encoded here as a PNG so the image shape can show
//! them.

use cardinal_core::Picture;
use cardinal_readers::javaser::Obj;

/// The image of presentation `object`, if it holds pixels.
pub fn of(object: Obj) -> Option<Picture> {
    let w = usize::try_from(object.int_field("imageWidth")?).ok()?;
    let h = usize::try_from(object.int_field("imageHeight")?).ok()?;
    let px = object.obj_field("imagePixels")?.array_items()?;
    if w == 0 || h == 0 || px.len() < w.checked_mul(h)? {
        return None;
    }
    let argb: Vec<u32> = px[..w * h]
        .iter()
        .map(|v| v.as_i64().unwrap_or(0) as u32)
        .collect();
    Some(Picture::from_bytes(
        "image/png",
        &png(w as u32, h as u32, &argb),
    ))
}

/// An RGBA PNG of `argb` pixels.
fn png(w: u32, h: u32, argb: &[u32]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w as usize * 4 + 1) * h as usize);
    for row in argb.chunks(w as usize) {
        raw.push(0);
        for pixel in row {
            raw.extend_from_slice(&[
                (pixel >> 16) as u8,
                (pixel >> 8) as u8,
                *pixel as u8,
                (pixel >> 24) as u8,
            ]);
        }
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(
        &mut out,
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6),
    );
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_has_valid_checksums() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        let image = png(2, 1, &[0xFF00_00FF, 0x8000_FF00]);
        assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(image.ends_with(&[0xAE, 0x42, 0x60, 0x82]));
    }
}
