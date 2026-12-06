use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use cardinal_core::Picture;
use gpui::RenderImage;
use image::RgbaImage;

/// Longest side in pixels a picture is kept at on screen; larger images are shrunk once when first drawn.
const SCREEN_MAX: u32 = 2048;

/// The width and height in pixels of image `bytes`; `None` when they are not an image this app reads.
pub fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
    if cardinal_core::model::picture::sniff(bytes) == Some("image/svg+xml") {
        let tree = svg_tree(bytes)?;
        let size = tree.size();
        return Some((size.width().round() as u32, size.height().round() as u32));
    }
    image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

fn svg_tree(bytes: &[u8]) -> Option<resvg::usvg::Tree> {
    resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default()).ok()
}

/// Picture `pic` as straight-alpha RGBA, shrunk so neither side passes `max`; `None` when it does not decode.
pub fn rgba(pic: &Picture, max: u32) -> Option<RgbaImage> {
    let bytes = pic.bytes()?;
    if cardinal_core::model::picture::sniff(&bytes) == Some("image/svg+xml") {
        return svg_rgba(&bytes, max);
    }
    let img = image::load_from_memory(&bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let k = (max as f32 / w.max(h) as f32).min(1.0);
    if k >= 1.0 {
        return Some(img);
    }
    let (nw, nh) = (
        ((w as f32 * k).round() as u32).max(1),
        ((h as f32 * k).round() as u32).max(1),
    );
    Some(image::imageops::resize(
        &img,
        nw,
        nh,
        image::imageops::FilterType::Triangle,
    ))
}

/// An SVG drawn so its longer side is `max` pixels.
fn svg_rgba(bytes: &[u8], max: u32) -> Option<RgbaImage> {
    let tree = svg_tree(bytes)?;
    let size = tree.size();
    let k = max as f32 / size.width().max(size.height()).max(1.0);
    let (w, h) = (
        ((size.width() * k).round() as u32).max(1),
        ((size.height() * k).round() as u32).max(1),
    );
    let mut pix = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(k, k),
        &mut pix.as_mut(),
    );
    let data = pix
        .pixels()
        .iter()
        .flat_map(|p| {
            let color_u8 = p.demultiply();
            [
                color_u8.red(),
                color_u8.green(),
                color_u8.blue(),
                color_u8.alpha(),
            ]
        })
        .collect();
    RgbaImage::from_raw(w, h, data)
}

thread_local! {
    static SCREEN: RefCell<HashMap<u64, Option<Arc<RenderImage>>>> = RefCell::default();
}

/// Picture `pic` ready for GPUI to paint, decoded once and kept for later frames; `None` when it does not decode.
pub(crate) fn render_image(pic: &Picture) -> Option<Arc<RenderImage>> {
    SCREEN.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(found) = cache.get(&pic.id()) {
            return found.clone();
        }
        if cache.len() > 256 {
            cache.clear();
        }
        let made = rgba(pic, SCREEN_MAX).map(gpui_image);
        cache.insert(pic.id(), made.clone());
        made
    })
}

/// Bytes of the pictures [`render_image`] keeps.
#[cfg(feature = "perf")]
pub(crate) fn held_bytes() -> u64 {
    SCREEN.with(|cache| {
        cache
            .borrow()
            .values()
            .flatten()
            .map(|image| bytes_of(image))
            .sum()
    })
}

/// Bytes of the first frame of `image`.
#[cfg(feature = "perf")]
pub(crate) fn bytes_of(image: &RenderImage) -> u64 {
    image.as_bytes(0).map_or(0, |bytes| bytes.len() as u64)
}

/// `img` as a GPUI image, swapped to the BGRA order GPUI uploads.
pub(crate) fn gpui_image(mut img: image::RgbaImage) -> Arc<RenderImage> {
    for px in img.pixels_mut() {
        px.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(img)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3 by 2 PNG, red on the left.
    fn tiny_png() -> Vec<u8> {
        let img = RgbaImage::from_fn(3, 2, |x, _| image::Rgba([255 * (x == 0) as u8, 0, 0, 255]));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn raster_and_svg_pictures_decode() {
        let png = tiny_png();
        assert_eq!(size_of(&png), Some((3, 2)));
        let pic = Picture::from_bytes("image/png", &png);
        let img = rgba(&pic, 64).unwrap();
        assert_eq!(img.dimensions(), (3, 2));
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="blue"/></svg>"#;
        assert_eq!(size_of(svg), Some((40, 20)));
        let img = rgba(&Picture::from_bytes("image/svg+xml", svg), 80).unwrap();
        assert_eq!(img.dimensions(), (80, 40));
        assert!(rgba(&Picture::from_bytes("image/png", b"nope"), 64).is_none());
    }

    #[test]
    fn exports_carry_the_image() {
        let mut diagram = cardinal_core::Diagram::new(cardinal_core::DiagramKind::Free, "x");
        let pic = Picture::from_bytes("image/png", &tiny_png());
        cardinal_core::edit::create_picture(
            &mut diagram,
            pic.clone(),
            cardinal_core::Point::new(60.0, 40.0),
            (90.0, 60.0),
        );
        let svg = crate::render::export::svg_with(&diagram, &Default::default());
        assert!(svg.contains(pic.url()), "{svg}");
        let png = crate::render::export::pixmap_with(&diagram, &Default::default(), 1.0).unwrap();
        let red = png
            .pixels()
            .iter()
            .filter(|p| p.red() > 200 && p.green() < 60 && p.alpha() > 200)
            .count();
        assert!(
            red > 100,
            "the PNG shows the image's red third, found {red} red pixels"
        );
        let pdf = crate::render::pdf::pdf(&diagram);
        assert!(String::from_utf8_lossy(&pdf).contains("/Width 3 /Height 2"));
    }
}
