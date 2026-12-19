//! The 1-bit pictures of the Dither aesthetic: the cover's figure and the strips between sections, an 8x8 Bayer
//! ordered dither written as PNG.

use std::sync::{Mutex, OnceLock};

use ttf_parser::{Face, OutlineBuilder};

const BAYER_SIDE: usize = 8;
const SUPERSAMPLE: usize = 2;
const FONT: &[u8] = include_bytes!("../fonts/Geist-SemiBold.ttf");
const FIGURE_CACHE_CAP: usize = 16;

/// The cover's figure `text`, such as `47 min`: a number and, after a space, a smaller unit.
pub(crate) fn figure_png(text: &str) -> Vec<u8> {
    static FIGURES: OnceLock<Mutex<Vec<(String, Vec<u8>)>>> = OnceLock::new();
    let cache = FIGURES.get_or_init(Mutex::default);
    if let Ok(guard) = cache.lock() {
        if let Some((_, bytes)) = guard.iter().find(|(key, _)| key == text) {
            return bytes.clone();
        }
    }
    let bytes = build_figure_png(text);
    if let Ok(mut guard) = cache.lock() {
        if !guard.iter().any(|(key, _)| key == text) {
            if guard.len() >= FIGURE_CACHE_CAP {
                guard.remove(0);
            }
            guard.push((text.to_string(), bytes.clone()));
        }
    }
    bytes
}

fn build_figure_png(text: &str) -> Vec<u8> {
    let (width, height) = (200, 134);
    let mask = glyph_mask(text, width, height);
    let halo = blur(&blur(&mask, width, height, 7), width, height, 7);
    let field: Vec<f32> = mask
        .iter()
        .zip(&halo)
        .enumerate()
        .map(|(i, (ink, halo))| {
            if *ink > 0.5 {
                0.74 + 0.26 * ((i / width) as f32 / height as f32)
            } else {
                (halo * 0.7).min(0.36)
            }
        })
        .collect();
    png(width, height, &field)
}

/// A strip of three rows whose dots are densest in the middle.
pub(crate) fn strip_png() -> Vec<u8> {
    static STRIP: OnceLock<Vec<u8>> = OnceLock::new();
    STRIP
        .get_or_init(|| {
            let (width, height) = (134, 3);
            let field: Vec<f32> = (0..width * height)
                .map(|i| {
                    let x = (i % width) as f32 / width as f32;
                    0.08 + 0.84 * (x * std::f32::consts::PI).sin().abs()
                })
                .collect();
            png(width, height, &field)
        })
        .clone()
}

/// Coverage of `text` in a `width` x `height` field, 1 inside a glyph and 0 outside.
fn glyph_mask(text: &str, width: usize, height: usize) -> Vec<f32> {
    let mut mask = vec![0.0; width * height];
    let Ok(face) = Face::parse(FONT, 0) else {
        return mask;
    };
    let (number, unit) = text.split_once(' ').unwrap_or((text, ""));
    let units = f32::from(face.units_per_em());
    let number_size = height as f32 * 0.74;
    let unit_size = height as f32 * 0.24;
    let advance = |word: &str, size: f32, spacing: f32| -> f32 {
        word.chars()
            .map(|c| glyph_advance(&face, c) / units * size + spacing * size)
            .sum()
    };
    let gap = width as f32 * 0.03;
    let natural = advance(number, number_size, -0.07)
        + if unit.is_empty() {
            0.0
        } else {
            gap + advance(unit, unit_size, -0.03)
        };
    let fit = (width as f32 * 0.9 / natural.max(1.0)).min(1.0);
    let (number_size, unit_size) = (number_size * fit, unit_size * fit);
    let line_top = height as f32 * 0.12;
    let baseline = line_top
        + (number_size
            - (f32::from(face.ascender()) - f32::from(face.descender())) / units * number_size)
            / 2.0
        + f32::from(face.ascender()) / units * number_size;
    let mut contours = Vec::new();
    let mut x = width as f32 * 0.06;
    for (index, (word, size, spacing)) in [(number, number_size, -0.07), (unit, unit_size, -0.03)]
        .into_iter()
        .enumerate()
    {
        if index == 1 {
            x += gap * fit;
        }
        for c in word.chars() {
            if let Some(glyph) = face.glyph_index(c) {
                let mut outline = Outline::new(size / units, x, baseline);
                face.outline_glyph(glyph, &mut outline);
                contours.extend(outline.finish());
            }
            x += glyph_advance(&face, c) / units * size + spacing * size;
        }
    }
    for y in 0..height {
        for column in 0..width {
            let mut inside = 0;
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let point = (
                        column as f32 + (sx as f32 + 0.5) / SUPERSAMPLE as f32,
                        y as f32 + (sy as f32 + 0.5) / SUPERSAMPLE as f32,
                    );
                    inside += usize::from(winding(&contours, point) != 0);
                }
            }
            if let Some(cell) = mask.get_mut(y * width + column) {
                *cell = inside as f32 / (SUPERSAMPLE * SUPERSAMPLE) as f32;
            }
        }
    }
    mask
}

fn glyph_advance(face: &Face, c: char) -> f32 {
    face.glyph_index(c)
        .and_then(|glyph| face.glyph_hor_advance(glyph))
        .map_or(0.0, f32::from)
}

/// A glyph outline as closed polylines in pixels, y pointing down.
struct Outline {
    scale: f32,
    left: f32,
    baseline: f32,
    contours: Vec<Vec<(f32, f32)>>,
}

impl Outline {
    fn new(scale: f32, left: f32, baseline: f32) -> Self {
        Self {
            scale,
            left,
            baseline,
            contours: Vec::new(),
        }
    }

    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (self.left + x * self.scale, self.baseline - y * self.scale)
    }

    fn last(&self) -> (f32, f32) {
        self.contours
            .last()
            .and_then(|c| c.last())
            .copied()
            .unwrap_or_default()
    }

    fn push(&mut self, point: (f32, f32)) {
        if let Some(contour) = self.contours.last_mut() {
            contour.push(point);
        }
    }

    fn finish(self) -> Vec<Vec<(f32, f32)>> {
        self.contours
    }
}

const CURVE_STEPS: usize = 8;

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        let start = self.point(x, y);
        self.contours.push(vec![start]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let point = self.point(x, y);
        self.push(point);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (from, control, to) = (self.last(), self.point(x1, y1), self.point(x, y));
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            self.push((
                u * u * from.0 + 2.0 * u * t * control.0 + t * t * to.0,
                u * u * from.1 + 2.0 * u * t * control.1 + t * t * to.1,
            ));
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (from, a, b, to) = (
            self.last(),
            self.point(x1, y1),
            self.point(x2, y2),
            self.point(x, y),
        );
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            self.push((
                u * u * u * from.0
                    + 3.0 * u * u * t * a.0
                    + 3.0 * u * t * t * b.0
                    + t * t * t * to.0,
                u * u * u * from.1
                    + 3.0 * u * u * t * a.1
                    + 3.0 * u * t * t * b.1
                    + t * t * t * to.1,
            ));
        }
    }

    fn close(&mut self) {}
}

/// The non-zero winding number of `point` against the closed `contours`.
fn winding(contours: &[Vec<(f32, f32)>], point: (f32, f32)) -> i32 {
    let mut total = 0;
    for contour in contours {
        let next = contour.iter().cycle().skip(1);
        for (from, to) in contour.iter().zip(next) {
            if (from.1 <= point.1) == (to.1 <= point.1) {
                continue;
            }
            let crossing = from.0 + (point.1 - from.1) / (to.1 - from.1) * (to.0 - from.0);
            if crossing > point.0 {
                total += if to.1 > from.1 { 1 } else { -1 };
            }
        }
    }
    total
}

/// A box blur of radius `radius` along both axes.
fn blur(source: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let pass = |input: &[f32], along_x: bool| -> Vec<f32> {
        let (length, lines) = if along_x {
            (width, height)
        } else {
            (height, width)
        };
        let at = |line: usize, i: usize| {
            if along_x {
                line * width + i
            } else {
                i * width + line
            }
        };
        let mut out = vec![0.0; input.len()];
        for line in 0..lines {
            for i in 0..length {
                let from = i.saturating_sub(radius);
                let to = (i + radius).min(length - 1);
                let sum: f32 = (from..=to)
                    .map(|j| input.get(at(line, j)).copied().unwrap_or(0.0))
                    .sum();
                if let Some(cell) = out.get_mut(at(line, i)) {
                    *cell = sum / (to - from + 1) as f32;
                }
            }
        }
        out
    };
    pass(&pass(source, true), false)
}

/// The Bayer matrix of side [`BAYER_SIDE`], thresholds in 0..64.
fn bayer(x: usize, y: usize) -> usize {
    let mut value = 0;
    for level in 0..3 {
        let (bx, by) = ((x >> level) & 1, (y >> level) & 1);
        value = value * 4
            + match (by, bx) {
                (0, 0) => 0,
                (0, _) => 2,
                (_, 0) => 3,
                _ => 1,
            };
    }
    value
}

/// A 1-bit gray PNG whose pixel is black where `field` (0 white to 1 black) passes the Bayer threshold.
fn png(width: usize, height: usize, field: &[f32]) -> Vec<u8> {
    let row_bytes = width.div_ceil(8);
    let mut raw = Vec::with_capacity((row_bytes + 1) * height);
    for y in 0..height {
        raw.push(0);
        for byte in 0..row_bytes {
            let mut bits = 0u8;
            for bit in 0..8 {
                let x = byte * 8 + bit;
                let ink = field.get(y * width + x).is_some_and(|value| {
                    x < width
                        && *value > (bayer(x % BAYER_SIDE, y % BAYER_SIDE) as f32 + 0.5) / 64.0
                });
                bits = (bits << 1) | u8::from(!ink);
            }
            raw.push(bits);
        }
    }
    let mut header = Vec::new();
    header.extend((width as u32).to_be_bytes());
    header.extend((height as u32).to_be_bytes());
    header.extend([1, 0, 0, 0, 0]);
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib_stored(&raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

/// `png`, one of this module's 1-bit grey pictures, drawn in `ink` and `paper` instead of black and white.
pub(crate) fn tinted(png: &[u8], ink: (u8, u8, u8), paper: (u8, u8, u8)) -> Vec<u8> {
    // Signature (8 bytes), then IHDR: length, type, 13 bytes of data, CRC. The colour type is byte 9 of the data.
    const IHDR_END: usize = 8 + 4 + 4 + 13 + 4;
    let (Some(data), Some(rest)) = (png.get(16..29), png.get(IHDR_END..)) else {
        return png.to_vec();
    };
    let mut header = data.to_vec();
    if let Some(color_type) = header.get_mut(9) {
        *color_type = 3;
    }
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    chunk(&mut out, b"IHDR", &header);
    chunk(
        &mut out,
        b"PLTE",
        &[ink.0, ink.1, ink.2, paper.0, paper.1, paper.2],
    );
    out.extend_from_slice(rest);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(out.get(start..).unwrap_or_default());
    out.extend(crc.to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// A zlib stream of uncompressed blocks: the pictures are a few kilobytes.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut blocks = data.chunks(65535).peekable();
    if blocks.peek().is_none() {
        out.extend([1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(block) = blocks.next() {
        let length = block.len() as u16;
        out.push(u8::from(blocks.peek().is_none()));
        out.extend(length.to_le_bytes());
        out.extend((!length).to_le_bytes());
        out.extend(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    out.extend(((b << 16) | a).to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tinted_picture_keeps_its_dots_and_takes_the_palette() {
        let gray = strip_png();
        let tinted = tinted(&gray, (237, 237, 237), (17, 17, 17));
        assert_eq!(tinted.get(25), Some(&3));
        assert_eq!(tinted.get(37..41), Some(&b"PLTE"[..]));
        assert!(tinted.ends_with(gray.get(33..).unwrap_or_default()));
    }

    #[test]
    fn the_figure_is_a_one_bit_png_with_ink_and_paper() {
        let bytes = figure_png("47 min");
        assert!(bytes.starts_with(&[137, 80, 78, 71]));
        assert_eq!(bytes.get(24), Some(&1), "bit depth");
        let decoded = decode(&bytes);
        let ink = decoded.iter().filter(|bit| !**bit).count();
        assert!(ink > decoded.len() / 20, "{ink} of {}", decoded.len());
        assert!(ink < decoded.len() / 2);
    }

    #[test]
    fn the_strip_is_densest_in_the_middle() {
        let decoded = decode(&strip_png());
        let ink_in = |from: usize, to: usize| {
            (0..3)
                .flat_map(|y| (from..to).map(move |x| (x, y)))
                .filter(|(x, y)| !decoded[y * 134 + x])
                .count()
        };
        assert!(ink_in(50, 84) > ink_in(0, 34));
    }

    /// The pixels of a stored-block 1-bit PNG written here, true for white.
    fn decode(png: &[u8]) -> Vec<bool> {
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap()) as usize;
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap()) as usize;
        let idat = png.windows(4).position(|w| w == b"IDAT").unwrap();
        let mut at = idat + 4 + 2;
        let mut raw: Vec<u8> = Vec::new();
        loop {
            let last = png[at] == 1;
            let length = u16::from_le_bytes([png[at + 1], png[at + 2]]) as usize;
            raw.extend(&png[at + 5..at + 5 + length]);
            at += 5 + length;
            if last {
                break;
            }
        }
        let row = width.div_ceil(8) + 1;
        (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| raw[y * row + 1 + x / 8] >> (7 - x % 8) & 1 == 1)
            .collect()
    }
}
