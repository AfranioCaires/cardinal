//! Measures the ink of every icon the interface draws and derives its [`Optics`], the table in `cardinal-editor's optics/table.rs`.
//!
//! Each icon is rasterized at [`SIDE`] pixels. Its ink is the pixels at least a quarter opaque. Two lengths say how
//! large it looks: its extent, the longer side of the ink's box, and the square root of the area of the ink's convex
//! hull, its silhouette. An icon as large as its set's medians looks as large as the rest; a smaller one is scaled
//! up, a larger one down:
//!
//! `scale = (median extent / extent)^0.5 · (median √hull / √hull)^0.5`, clamped to [`CLAMP`] ([`CLAMP_MARK`] for a database mark).
//!
//! This is the keyline rule of icon grids done by measure: equal silhouettes read as equal sizes, so a circle gets
//! about 6% more extent than a square and a diamond about 19% more, while a chevron, an arrow or an ellipsis, whose
//! silhouettes are thin, grow. The extent keeps a long thin icon from growing out of its slot. The hull, not the ink,
//! makes a filled icon and its outline the same size. Both are lengths, so an icon that is the reference shrunk by
//! `k` gets `1 / k`.
//! The shift puts on the slot's centre the point halfway between the centre of the ink's box and the centre of its
//! ink: the box alone undoes the shift designers give a play triangle, the ink alone overshoots it.
//!
//! The interface icons, the database marks and the rail glyphs share the interface icons' medians, so they match
//! each other; the service icons, a grid of their own, use theirs.
//!
//! `CARDINAL_BLESS_OPTICS=1 cargo test -p cardinal --bin cardinal optics_table` rewrites the table.

use resvg::{tiny_skia, usvg};

use gpui::AssetSource as _;

use super::{optics, source, Lucide, Optics, BRANDS, ICONS};
use crate::tools::{glyph_marks, Paint, Tool};

mod sheet;

/// The side, in pixels, icons are measured at.
const SIDE: u32 = 96;
/// The smallest coverage, out of 255, that counts as ink for the bounding box.
const INK: u8 = 64;
/// The range of a scale: wider and the stroke widths of the set drift visibly apart.
const CLAMP: (f32, f32) = (0.85, 1.15);
/// The range of a database mark's scale: a filled logo has no stroke to drift, but below this its detail is lost.
const CLAMP_MARK: (f32, f32) = (0.8, 1.15);
/// How much the extent weighs against the silhouette.
const EXTENT_WEIGHT: f32 = 0.5;
/// The prefix of the window's caption buttons (minimize, maximize, restore, close). They stay as drawn: they stand
/// in for the system's own glyphs, which no other icon is balanced against.
const CAPTION: &str = "icons/window-";
/// The pixel size of the rail's glyphs, whose 1.5 pixel strokes do not scale with them.
const GLYPH_SLOT: f32 = 20.0;

/// The range of the scale of the icon at `key`.
fn clamp(key: &str) -> (f32, f32) {
    if key.starts_with("brands/") {
        CLAMP_MARK
    } else {
        CLAMP
    }
}

/// The ink of one icon, in fractions of its side.
#[derive(Clone, Copy, Debug)]
struct Ink {
    extent: f32,
    hull: f32,
    centre: (f32, f32),
}

/// The area, in pixels, of the convex hull of `rows`: each a row's index and the first and last pixel of its ink.
fn hull_area(rows: &[(u32, u32, u32)]) -> f32 {
    let mut points: Vec<(f32, f32)> = rows
        .iter()
        .flat_map(|&(y, left, right)| {
            let (y, left, right) = (y as f32, left as f32, right as f32 + 1.0);
            [(left, y), (left, y + 1.0), (right, y), (right, y + 1.0)]
        })
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup();
    let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    // Andrew's monotone chain: the lower hull left to right, then the upper one back.
    let mut hull: Vec<(f32, f32)> = Vec::new();
    for upper in [false, true] {
        let start = hull.len();
        let mut chain = |point: (f32, f32)| {
            while hull.len() >= start + 2 {
                let (Some(&a), Some(&b)) = (hull.get(hull.len() - 2), hull.last()) else {
                    break;
                };
                if cross(a, b, point) > 0.0 {
                    break;
                }
                hull.pop();
            }
            hull.push(point);
        };
        if upper {
            points.iter().rev().for_each(|&point| chain(point));
        } else {
            points.iter().for_each(|&point| chain(point));
        }
        hull.pop();
    }
    let twice: f32 = hull
        .iter()
        .zip(hull.iter().cycle().skip(1))
        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
        .sum();
    twice.abs() / 2.0
}

fn ink(pixmap: &tiny_skia::Pixmap) -> Option<Ink> {
    let side = pixmap.width();
    let n = side as f32;
    let (mut left, mut top, mut right, mut bottom) = (side, side, 0, 0);
    let (mut mass, mut mx, mut my) = (0.0f32, 0.0f32, 0.0f32);
    let mut rows: Vec<(u32, u32, u32)> = Vec::new();
    for (i, pixel) in pixmap.pixels().iter().enumerate() {
        let (x, y) = (i as u32 % side, i as u32 / side);
        let coverage = f32::from(pixel.alpha()) / 255.0;
        mass += coverage;
        mx += coverage * (x as f32 + 0.5);
        my += coverage * (y as f32 + 0.5);
        if pixel.alpha() >= INK {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
            match rows.last_mut() {
                Some(row) if row.0 == y => row.2 = x,
                _ => rows.push((y, x, x)),
            }
        }
    }
    if right < left || mass <= 0.0 {
        return None;
    }
    let (w, h) = ((right - left + 1) as f32 / n, (bottom - top + 1) as f32 / n);
    let box_centre = (
        (left + right + 1) as f32 / 2.0 / n,
        (top + bottom + 1) as f32 / 2.0 / n,
    );
    let mass_centre = (mx / mass / n, my / mass / n);
    Some(Ink {
        extent: w.max(h),
        hull: hull_area(&rows) / (n * n),
        centre: (
            (box_centre.0 + mass_centre.0) / 2.0,
            (box_centre.1 + mass_centre.1) / 2.0,
        ),
    })
}

/// `svg` fitted and centred in the measuring square, as `render::services` draws a service icon.
fn rasterize_svg(svg: &[u8]) -> Option<tiny_skia::Pixmap> {
    rasterize_svg_at(svg, SIDE)
}

/// `svg` fitted and centred in a square of `side` pixels.
fn rasterize_svg_at(svg: &[u8], side: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    let size = tree.size();
    let n = side as f32;
    let k = (n / size.width()).min(n / size.height());
    let transform = tiny_skia::Transform::from_row(
        k,
        0.0,
        0.0,
        k,
        (n - size.width() * k) / 2.0,
        (n - size.height() * k) / 2.0,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// The tool's glyph as `tools::paint_glyph` paints it in a rail slot.
fn rasterize_glyph(tool: Tool) -> Option<tiny_skia::Pixmap> {
    paint_glyph(
        tool,
        SIDE,
        Optics::NONE.fit(SIDE as f32),
        1.5 * SIDE as f32 / GLYPH_SLOT,
    )
}

/// The tool's glyph painted as `tools::paint_glyph` does in a square of `slot` pixels, at `fitted`, with lines
/// `stroke` pixels wide.
fn paint_glyph(
    tool: Tool,
    slot: u32,
    fitted: cardinal_editor::optics::Fitted,
    stroke: f32,
) -> Option<tiny_skia::Pixmap> {
    let mut pixmap = tiny_skia::Pixmap::new(slot, slot)?;
    let n = slot as f32;
    let k = fitted.side / 18.0;
    let (x0, y0) = (
        (n - fitted.side) / 2.0 + fitted.dx,
        (n - fitted.side) / 2.0 + fitted.dy,
    );
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(0, 0, 0, 255);
    paint.anti_alias = true;
    // A sticky note's paper is a pale fill behind its outline: faint enough here not to count as ink.
    let stroke = tiny_skia::Stroke {
        width: stroke,
        ..tiny_skia::Stroke::default()
    };
    for mark in glyph_marks(tool) {
        let mut builder = tiny_skia::PathBuilder::new();
        let mut points = mark.pts.iter();
        let Some(&(x, y)) = points.next() else {
            continue;
        };
        builder.move_to(x0 + x * k, y0 + y * k);
        for &(x, y) in points {
            builder.line_to(x0 + x * k, y0 + y * k);
        }
        if mark.closed {
            builder.close();
        }
        let Some(path) = builder.finish() else {
            continue;
        };
        match mark.paint {
            Paint::Stroke => pixmap.stroke_path(
                &path,
                &paint,
                &stroke,
                tiny_skia::Transform::identity(),
                None,
            ),
            Paint::Fill => pixmap.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                tiny_skia::Transform::identity(),
                None,
            ),
        }
    }
    Some(pixmap)
}

/// Every tool with a glyph of its own, and every shape's.
fn tools() -> Vec<Tool> {
    let fixed = [
        Tool::Select,
        Tool::Hand,
        Tool::Entity,
        Tool::Relationship,
        Tool::Attribute,
        Tool::Identifier,
        Tool::Associative,
        Tool::Specialization,
        Tool::Union,
        Tool::Link,
        Tool::Text,
        Tool::FreeText,
        Tool::Table,
        Tool::Collection,
        Tool::Field,
        Tool::KeyField,
        Tool::Comment,
        Tool::Pen,
        Tool::Eraser,
        Tool::Lasso,
        Tool::Arrow,
        Tool::Line,
    ];
    let shapes = (0..cardinal_core::shapes::SHAPES.len()).map(|i| Tool::Shape(i as u8));
    fixed.into_iter().chain(shapes).collect()
}

/// Icons drawn here from others of the set (see `assets/ui-icons/README.md`). Counting them would weigh their
/// sources again in the medians and resize the whole set.
const DERIVED: [&str; 5] = [
    "icons/arrow-up-left.svg",
    "icons/arrow-up-right.svg",
    "icons/arrow-down-left.svg",
    "icons/arrow-down-right.svg",
    "icons/text-wrap.svg",
];

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(1.0)
}

/// The medians an icon is compared with.
struct Reference {
    extent: f32,
    silhouette: f32,
}

impl Reference {
    fn of<'a>(inks: impl Iterator<Item = &'a Ink>) -> Reference {
        let inks: Vec<&Ink> = inks.collect();
        Reference {
            extent: median(inks.iter().map(|ink| ink.extent).collect()),
            silhouette: median(inks.iter().map(|ink| ink.hull.sqrt()).collect()),
        }
    }

    fn optics(&self, key: &str, ink: &Ink) -> Optics {
        let raw = (self.extent / ink.extent).powf(EXTENT_WEIGHT)
            * (self.silhouette / ink.hull.sqrt()).powf(1.0 - EXTENT_WEIGHT);
        // A spinner turns about the centre of its box; shifting its ink would make it wobble.
        let still = !key.contains("loader");
        let shift = |centre: f32| if still { 0.5 - centre } else { 0.0 };
        Optics {
            scale: raw.clamp(clamp(key).0, clamp(key).1),
            dx: shift(ink.centre.0),
            dy: shift(ink.centre.1),
        }
    }
}

/// The optics of every measured icon, sorted by key.
fn measure() -> Vec<(String, Optics)> {
    let measured = |items: Vec<(String, Option<tiny_skia::Pixmap>)>| -> Vec<(String, Ink)> {
        items
            .into_iter()
            .filter_map(|(key, pixmap)| Some((key, ink(&pixmap?)?)))
            .collect()
    };
    let icons = measured(
        ICONS
            .iter()
            .map(|(path, svg)| (path.to_string(), rasterize_svg(svg)))
            .collect(),
    );
    let mut files: Vec<(&[u8], &Ink)> = Vec::new();
    for ((path, svg), (_, ink)) in ICONS.iter().zip(&icons) {
        if !DERIVED.contains(path) && !files.iter().any(|(seen, _)| seen == svg) {
            files.push((svg, ink));
        }
    }
    let line = Reference::of(files.iter().map(|(_, ink)| *ink));
    let marks = measured(
        BRANDS
            .iter()
            .map(|(path, _)| path.to_string())
            .chain(lucide())
            .map(|path| {
                let pixmap = source(&path).and_then(|svg| rasterize_svg(&svg));
                (path, pixmap)
            })
            .chain(
                tools()
                    .into_iter()
                    .map(|tool| (tool.optics_key(), rasterize_glyph(tool))),
            )
            .collect(),
    );
    let services = measured(
        crate::render::services::ICONS
            .iter()
            .map(|icon| {
                (
                    format!("services/{}", icon.id),
                    crate::render::services::Icon::from(icon).raster(SIDE, SIDE),
                )
            })
            .collect(),
    );
    let grid = Reference::of(services.iter().map(|(_, ink)| ink));
    let mut table: Vec<(String, Optics)> = icons
        .iter()
        .chain(&marks)
        .map(|(key, ink)| (key.clone(), line.optics(key, ink)))
        .chain(
            services
                .iter()
                .map(|(key, ink)| (key.clone(), grid.optics(key, ink))),
        )
        .collect();
    table.retain(|(key, _)| !key.starts_with(CAPTION));
    table.sort_by(|a, b| a.0.cmp(&b.0));
    table.dedup_by(|a, b| a.0 == b.0);
    table
}

/// Rounds to three decimals, without a negative zero.
fn decimals(value: f32) -> String {
    let text = format!("{value:.3}");
    if text == "-0.000" {
        "0.000".to_string()
    } else {
        text
    }
}

/// The paths of the Lucide icons served in Kubai's place.
fn lucide() -> Vec<String> {
    Lucide
        .list("")
        .unwrap_or_default()
        .into_iter()
        .map(|path| path.to_string())
        .collect()
}

/// The source of `cardinal-editor's optics/table.rs` for `table`.
fn table_source(table: &[(String, Optics)]) -> String {
    let mut out = String::from(
        "//! Generated by `assets::measure`; regenerate with\n\
         //! `CARDINAL_BLESS_OPTICS=1 cargo test -p cardinal --bin cardinal optics_table`.\n\
         //! Each row is an icon's key, its scale and the shift of its ink in fractions of its drawn side.\n\n\
         pub const TABLE: &[(&str, f32, f32, f32)] = &[\n",
    );
    for (key, optics) in table {
        out.push_str(&format!(
            "    ({key:?}, {}, {}, {}),\n",
            decimals(optics.scale),
            decimals(optics.dx),
            decimals(optics.dy)
        ));
    }
    out.push_str("];\n");
    out
}

#[test]
fn the_optics_table_matches_the_icons() {
    let table = measure();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-editor/src/optics/table.rs");
    if std::env::var_os("CARDINAL_BLESS_OPTICS").is_some() {
        std::fs::write(&path, table_source(&table)).unwrap();
    }
    let stored = cardinal_editor::optics::TABLE;
    let keys: Vec<&str> = table.iter().map(|(key, _)| key.as_str()).collect();
    let stored_keys: Vec<&str> = stored.iter().map(|(key, ..)| *key).collect();
    let added: Vec<&&str> = keys.iter().filter(|k| !stored_keys.contains(k)).collect();
    let removed: Vec<&&str> = stored_keys.iter().filter(|k| !keys.contains(k)).collect();
    assert!(
        added.is_empty() && removed.is_empty(),
        "the icons changed (new {added:?}, gone {removed:?}): regenerate cardinal-editor's optics/table.rs (see assets::measure)"
    );
    for (key, measured) in &table {
        let kept = optics(key);
        for (now, then) in [
            (measured.scale, kept.scale),
            (measured.dx, kept.dx),
            (measured.dy, kept.dy),
        ] {
            assert!(
                (now - then).abs() < 0.01,
                "{key}: measured {measured:?}, table {kept:?}; regenerate cardinal-editor's optics/table.rs"
            );
        }
    }
}

#[test]
fn every_scale_in_the_optics_table_stays_within_the_clamp() {
    for &(key, scale, dx, dy) in cardinal_editor::optics::TABLE {
        let (low, high) = clamp(key);
        assert!((low..=high).contains(&scale), "{key}: {scale}");
        assert!(dx.abs() < 0.2 && dy.abs() < 0.2, "{key}: {dx}, {dy}");
    }
}

#[test]
fn a_circle_icon_draws_smaller_than_a_thin_vertical_one() {
    let circle = optics("icons/circle-alert.svg");
    let thin = optics("icons/ellipsis-vertical.svg");
    assert!(circle.scale < 1.0, "{circle:?}");
    assert!(circle.scale < thin.scale, "{circle:?} {thin:?}");
}

#[test]
fn a_filled_icon_draws_as_large_as_its_outline() {
    let filled = optics("icons/star-fill.svg");
    let outline = optics("icons/star.svg");
    assert!(
        (filled.scale - outline.scale).abs() < 0.02,
        "{filled:?} {outline:?}"
    );
}

#[test]
fn a_circle_draws_larger_than_a_box() {
    let circle = optics("tools/shape/bpmn_start");
    let square = optics("tools/shape/bpmn_task");
    assert!(circle.scale > square.scale * 1.03, "{circle:?} {square:?}");
}

#[test]
fn every_icon_and_rail_glyph_has_optics() {
    let served = ICONS.iter().chain(BRANDS).map(|(path, _)| path.to_string());
    for path in served.chain(lucide()) {
        if path.starts_with(CAPTION) {
            assert_eq!(optics(&path), Optics::NONE, "{path}");
            continue;
        }
        assert_ne!(optics(&path), Optics::NONE, "{path}");
    }
    for tool in tools() {
        assert!(
            cardinal_editor::optics::TABLE
                .iter()
                .any(|(key, ..)| *key == tool.optics_key()),
            "{tool:?}"
        );
    }
}

#[test]
fn a_fitted_icon_keeps_the_parity_of_its_slot() {
    for &(_, scale, dx, dy) in cardinal_editor::optics::TABLE {
        for slot in crate::theme::tokens::IconSize::ALL.map(crate::theme::tokens::IconSize::px) {
            let fitted = Optics { scale, dx, dy }.fit(slot);
            assert_eq!((slot - fitted.side) % 2.0, 0.0, "{slot} {fitted:?}");
            assert_eq!(fitted.dx.fract(), 0.0);
            assert_eq!(fitted.dy.fract(), 0.0);
        }
    }
}

#[test]
fn an_optical_icon_keeps_its_view_box_and_wraps_its_content() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M6 6L18 18"/></svg>"#;
    let out = super::optical_svg(
        svg,
        Optics {
            scale: 1.1,
            dx: 0.0,
            dy: 0.0,
        },
    )
    .unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g transform="translate(12 12) scale(1.1) translate(-12 -12)">"#), "{text}");
    assert!(text.ends_with("</g></svg>"));
    assert!(rasterize_svg(text.as_bytes()).is_some());
}

/// Every icon name written in the crate's sources as a path of `IconName`.
fn icon_names_in_code() -> Vec<String> {
    let mut names = Vec::new();
    let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for part in text.split("IconName::").skip(1) {
                let name: String = part
                    .chars()
                    .take_while(char::is_ascii_alphanumeric)
                    .collect();
                if name.starts_with(|c: char| c.is_ascii_uppercase()) && name != "ALL" {
                    names.push(name);
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

#[test]
fn every_icon_named_in_code_is_served() {
    let names = icon_names_in_code();
    assert!(names.len() > 40, "{names:?}");
    let mut missing = Vec::new();
    for name in names {
        let icon = gpui_kit_assets::IconName::ALL
            .iter()
            .find(|icon| format!("{icon:?}") == name)
            .unwrap_or_else(|| panic!("IconName::{name} does not exist"));
        let path = icon.path();
        let served = super::AppAssets.load(&path).unwrap().is_some()
            && super::AppAssets
                .load(&super::raw_path(&path))
                .unwrap()
                .is_some();
        if !served {
            missing.push(format!("IconName::{name} ({path})"));
        }
    }
    assert!(missing.is_empty(), "not served: {missing:?}");
}

#[test]
fn every_icon_the_kit_draws_itself_is_served_balanced() {
    let defaults = gpui_kit_assets::Assets.list("icons/").unwrap();
    assert!(defaults.len() > 50, "{defaults:?}");
    for path in defaults.iter().filter(|path| !path.starts_with(CAPTION)) {
        let served = super::AppAssets.load(path).unwrap();
        let raw = super::AppAssets.load(&super::raw_path(path)).unwrap();
        assert!(served.is_some(), "{path} is not served");
        assert_ne!(optics(path), Optics::NONE, "{path} has no optics");
        assert_ne!(served, raw, "{path} is served as drawn");
    }
}
