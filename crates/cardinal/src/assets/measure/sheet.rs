//! Contact sheets of every interface icon, before and after its [`Optics`], to judge the optical balance by eye.
//!
//! `CARDINAL_ICON_SHEET=<dir> cargo test -p cardinal --bin cardinal icon_contact_sheets` writes, for each slot size
//! and theme, `sheet-<size>-<theme>.png`: the icons as drawn on the left, as served on the right, one set per band
//! (Kubai, Lucide, database marks, rail glyphs). Each row starts with a reference square as wide as the set's median
//! ink, and faint lines mark the top and bottom of that square across the row. `row-<theme>.png` is a toolbar of
//! mixed icons at 16 and 20 pixels, as drawn above and as served below. `index.txt` names the icon in every cell.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::path::Path;

use resvg::tiny_skia;

use super::{ink, lucide, paint_glyph, rasterize_svg_at, tools, Optics, Tool, BRANDS, ICONS};
use crate::assets::{optical_svg, optics, source};

/// Icons per row of a band.
const COLUMNS: usize = 16;
/// Empty pixels around each icon's slot.
const GAP: u32 = 10;
/// Pixels of space between the two halves and around the sheet.
const MARGIN: u32 = 16;
/// Each sheet pixel becomes a square this many pixels wide, so single pixels stay visible.
const ZOOM: u32 = 3;

enum Drawing {
    Svg(Cow<'static, [u8]>),
    Glyph(Tool),
}

struct Entry {
    key: String,
    drawing: Drawing,
}

impl Entry {
    /// The icon's coverage in a square of `slot` pixels, as drawn or as served.
    fn coverage(&self, slot: u32, served: bool) -> Option<tiny_skia::Pixmap> {
        let optics = if served {
            optics(&self.key)
        } else {
            Optics::NONE
        };
        match &self.drawing {
            Drawing::Svg(svg) => {
                let svg = if served {
                    optical_svg(svg, optics).map_or(svg.clone(), Cow::Owned)
                } else {
                    svg.clone()
                };
                rasterize_svg_at(&svg, slot)
            }
            Drawing::Glyph(tool) => paint_glyph(*tool, slot, optics.fit(slot as f32), 1.5),
        }
    }
}

/// The bands of the sheet: Kubai's icons (once per file), the Lucide ones, the database marks and the rail glyphs.
fn bands() -> Vec<Vec<Entry>> {
    let mut kubai: Vec<Entry> = Vec::new();
    let mut seen: Vec<&[u8]> = Vec::new();
    for &(path, svg) in ICONS {
        if seen.contains(&svg) {
            continue;
        }
        seen.push(svg);
        kubai.push(Entry {
            key: path.to_string(),
            drawing: Drawing::Svg(Cow::Borrowed(svg)),
        });
    }
    let served = |paths: Vec<String>| -> Vec<Entry> {
        paths
            .into_iter()
            .filter_map(|key| {
                let svg = source(&key)?;
                Some(Entry {
                    key,
                    drawing: Drawing::Svg(svg),
                })
            })
            .collect()
    };
    let brands = served(BRANDS.iter().map(|(path, _)| path.to_string()).collect());
    let glyphs = tools()
        .into_iter()
        .map(|tool| Entry {
            key: tool.optics_key(),
            drawing: Drawing::Glyph(tool),
        })
        .collect();
    vec![kubai, served(lucide()), brands, glyphs]
}

/// The colours of one theme: paper, ink, the guides and the reference square.
struct Theme {
    name: &'static str,
    paper: [u8; 3],
    ink: [u8; 3],
    guide: [u8; 3],
    reference: [u8; 3],
}

const THEMES: [Theme; 2] = [
    Theme {
        name: "light",
        paper: [255, 255, 255],
        ink: [31, 35, 40],
        guide: [226, 230, 236],
        reference: [176, 184, 196],
    },
    Theme {
        name: "dark",
        paper: [30, 31, 34],
        ink: [230, 232, 235],
        guide: [48, 51, 57],
        reference: [96, 102, 112],
    },
];

/// An opaque RGB canvas.
struct Canvas {
    w: u32,
    h: u32,
    pixels: Vec<[u8; 3]>,
}

impl Canvas {
    fn new(w: u32, h: u32, paper: [u8; 3]) -> Canvas {
        Canvas {
            w,
            h,
            pixels: vec![paper; (w * h) as usize],
        }
    }

    fn blend(&mut self, x: u32, y: u32, color: [u8; 3], alpha: f32) {
        if x >= self.w || y >= self.h {
            return;
        }
        let Some(pixel) = self.pixels.get_mut((y * self.w + x) as usize) else {
            return;
        };
        for (channel, value) in pixel.iter_mut().zip(color) {
            *channel =
                (f32::from(*channel) * (1.0 - alpha) + f32::from(value) * alpha).round() as u8;
        }
    }

    fn rule(&mut self, x: u32, y: u32, w: u32, color: [u8; 3]) {
        for i in 0..w {
            self.blend(x + i, y, color, 1.0);
        }
    }

    /// Paints `coverage` in `color` with its top left corner at `x`, `y`.
    fn stamp(&mut self, coverage: &tiny_skia::Pixmap, x: u32, y: u32, color: [u8; 3]) {
        let w = coverage.width();
        for (i, pixel) in coverage.pixels().iter().enumerate() {
            let alpha = f32::from(pixel.alpha()) / 255.0;
            if alpha > 0.0 {
                self.blend(x + i as u32 % w, y + i as u32 / w, color, alpha);
            }
        }
    }

    fn save(&self, path: &Path) {
        let mut pixmap = tiny_skia::Pixmap::new(self.w * ZOOM, self.h * ZOOM).unwrap();
        let w = self.w * ZOOM;
        for (i, out) in pixmap.pixels_mut().iter_mut().enumerate() {
            let (x, y) = (i as u32 % w / ZOOM, i as u32 / w / ZOOM);
            let [r, g, b] = self.pixels[(y * self.w + x) as usize];
            *out = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, 255).unwrap();
        }
        pixmap.save_png(path).unwrap();
    }
}

/// A 1.5 pixel square outline `side` pixels wide, centred in a slot, the size every icon should look.
fn reference_square(slot: u32, side: f32) -> tiny_skia::Pixmap {
    let mut pixmap = tiny_skia::Pixmap::new(slot, slot).unwrap();
    let inset = (slot as f32 - side) / 2.0 + 0.75;
    let rect = tiny_skia::Rect::from_xywh(inset, inset, side - 1.5, side - 1.5).unwrap();
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(0, 0, 0, 255);
    let stroke = tiny_skia::Stroke {
        width: 1.5,
        ..tiny_skia::Stroke::default()
    };
    let path = tiny_skia::PathBuilder::from_rect(rect);
    pixmap.stroke_path(
        &path,
        &paint,
        &stroke,
        tiny_skia::Transform::identity(),
        None,
    );
    pixmap
}

/// The median ink extent of the Kubai band as served, in pixels of a `slot`.
fn keyline(band: &[Entry], slot: u32) -> f32 {
    let mut extents: Vec<f32> = band
        .iter()
        .filter_map(|entry| ink(&entry.coverage(96, true)?))
        .map(|ink| ink.extent)
        .collect();
    extents.sort_by(f32::total_cmp);
    extents.get(extents.len() / 2).copied().unwrap_or(0.75) * slot as f32
}

fn sheet(bands: &[Vec<Entry>], slot: u32, theme: &Theme) -> Canvas {
    let pitch = slot + GAP;
    let rows: u32 = bands
        .iter()
        .map(|band| band.len().div_ceil(COLUMNS) as u32)
        .sum::<u32>()
        + bands.len() as u32
        - 1;
    let half = (COLUMNS as u32 + 1) * pitch;
    let mut canvas = Canvas::new(
        2 * half + 3 * MARGIN,
        rows * pitch + 2 * MARGIN,
        theme.paper,
    );
    let side = keyline(bands.first().map_or(&[], Vec::as_slice), slot).round();
    let square = reference_square(slot, side);
    let mut row = 0;
    for band in bands {
        for chunk in band.chunks(COLUMNS) {
            let top = MARGIN + row * pitch + GAP / 2;
            for (h, served) in [(0, false), (1, true)] {
                let left = MARGIN + h * (half + MARGIN);
                let inset = ((slot as f32 - side) / 2.0) as u32;
                canvas.rule(left, top + inset, half, theme.guide);
                canvas.rule(left, top + slot - inset - 1, half, theme.guide);
                canvas.stamp(&square, left + GAP / 2, top, theme.reference);
                for (i, entry) in chunk.iter().enumerate() {
                    let Some(coverage) = entry.coverage(slot, served) else {
                        continue;
                    };
                    let x = left + (i as u32 + 1) * pitch + GAP / 2;
                    canvas.stamp(&coverage, x, top, theme.ink);
                }
            }
            row += 1;
        }
        row += 1;
    }
    canvas
}

/// The icons of a busy toolbar, of every shape: circles, squares, thin arrows, filled marks, letters.
const TOOLBAR: [&str; 18] = [
    "icons/plus.svg",
    "icons/search.svg",
    "icons/settings.svg",
    "icons/circle-alert.svg",
    "icons/trash.svg",
    "icons/chevron-down.svg",
    "icons/x.svg",
    "icons/database.svg",
    "icons/star-fill.svg",
    "icons/folder.svg",
    "icons/play.svg",
    "icons/ellipsis.svg",
    "icons/arrow-right.svg",
    "icons/square.svg",
    "icons/bold.svg",
    "icons/undo.svg",
    "icons/zoom-in.svg",
    "brands/postgresql.svg",
];

fn toolbar(bands: &[Vec<Entry>], theme: &Theme) -> Canvas {
    let entries: Vec<&Entry> = TOOLBAR
        .iter()
        .filter_map(|key| bands.iter().flatten().find(|entry| entry.key == *key))
        .chain(
            [
                "tools/select",
                "tools/entity",
                "tools/relationship",
                "tools/pen",
            ]
            .iter()
            .filter_map(|key| bands.iter().flatten().find(|entry| entry.key == *key)),
        )
        .collect();
    let (small, large) = (16, 20);
    let pitch = large + GAP;
    let w = (entries.len() as u32 + 1) * pitch + 2 * MARGIN;
    let mut canvas = Canvas::new(w, 4 * pitch + 3 * MARGIN, theme.paper);
    let mut top = MARGIN;
    for served in [false, true] {
        for slot in [small, large] {
            let side = keyline(bands.first().map_or(&[], Vec::as_slice), slot).round();
            let y = top + (large - slot) / 2;
            let inset = ((slot as f32 - side) / 2.0) as u32;
            canvas.rule(MARGIN, y + inset, w - 2 * MARGIN, theme.guide);
            canvas.rule(MARGIN, y + slot - inset - 1, w - 2 * MARGIN, theme.guide);
            canvas.stamp(&reference_square(slot, side), MARGIN, y, theme.reference);
            for (i, entry) in entries.iter().enumerate() {
                if let Some(coverage) = entry.coverage(slot, served) {
                    let x = MARGIN + (i as u32 + 1) * pitch + (large - slot) / 2;
                    canvas.stamp(&coverage, x, y, theme.ink);
                }
            }
            top += pitch;
        }
        top += MARGIN;
    }
    canvas
}

#[test]
fn icon_contact_sheets_are_written_on_request() {
    let Some(dir) = std::env::var_os("CARDINAL_ICON_SHEET") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let bands = bands();
    for theme in &THEMES {
        for slot in [16, 20] {
            sheet(&bands, slot, theme).save(&dir.join(format!("sheet-{slot}-{}.png", theme.name)));
        }
        toolbar(&bands, theme).save(&dir.join(format!("row-{}.png", theme.name)));
    }
    let mut index = String::new();
    for (b, band) in bands.iter().enumerate() {
        for (i, entry) in band.iter().enumerate() {
            let ink_at = |served| {
                entry
                    .coverage(96, served)
                    .and_then(|pixmap| ink(&pixmap))
                    .map_or((0.0, 0.0), |ink| (ink.extent, ink.hull.sqrt()))
            };
            let (before, after) = (ink_at(false), ink_at(true));
            writeln!(
                index,
                "{b} {:>2},{:>2} {:<44} extent {:.3} -> {:.3}  sqrt(hull) {:.3} -> {:.3}",
                i / COLUMNS,
                i % COLUMNS,
                entry.key,
                before.0,
                after.0,
                before.1,
                after.1
            )
            .unwrap();
        }
    }
    std::fs::write(dir.join("index.txt"), index).unwrap();
}
