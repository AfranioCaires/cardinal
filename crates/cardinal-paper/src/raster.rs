//! The pictures of a paper as Office files take them: PNG or JPEG, an SVG drawing keeping its source beside the PNG.

use std::io::Cursor;
use std::sync::{Arc, OnceLock};

use cardinal_core::model::Picture;
use cardinal_office::docx::Image;
use resvg::{tiny_skia, usvg};

/// The longest side a drawing is rasterized to, in pixels.
const LONGEST_SIDE: f32 = 2048.0;
/// The most an icon-sized drawing is enlarged.
const LARGEST_SCALE: f32 = 8.0;

pub(crate) struct Raster {
    pub image: Image,
    /// The source of an SVG picture.
    pub svg: Option<Vec<u8>>,
}

/// `picture` as a PNG or JPEG, of an animation its first frame; `None` when it cannot be decoded.
pub(crate) fn raster(picture: &Picture) -> Option<Raster> {
    let bytes = picture.bytes()?;
    if picture.mime() == "image/svg+xml" {
        return Some(Raster {
            image: Image::from_bytes(draw(&bytes)?)?,
            svg: Some(bytes),
        });
    }
    let image = Image::from_bytes(bytes.clone()).or_else(|| Image::from_bytes(to_png(&bytes)?))?;
    Some(Raster { image, svg: None })
}

fn to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let mut png = Cursor::new(Vec::new());
    decoded.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// Draws the SVG `bytes` as a PNG, its text in the fonts documents bundle.
fn draw(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut options = usvg::Options {
        fontdb: fonts(),
        font_family: "Inter".into(),
        ..Default::default()
    };
    // A drawing from someone else's file must not pull files of this machine into the export.
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = usvg::Tree::from_data(bytes, &options).ok()?;
    let size = tree.size();
    let scale = (LONGEST_SIDE / size.width().max(size.height())).min(LARGEST_SCALE);
    let side = |length: f32| (length * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(side(size.width()), side(size.height()))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().ok()
}

fn fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut database = usvg::fontdb::Database::new();
            for data in crate::FONTS {
                database.load_font_data(data.to_vec());
            }
            database.set_sans_serif_family("Inter");
            database.set_serif_family("Source Serif 4");
            database.set_monospace_family("Fragment Mono");
            Arc::new(database)
        })
        .clone()
}
