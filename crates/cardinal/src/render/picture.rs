use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::sync::Arc;

use cardinal_core::Picture;
use gpui::{App, RenderImage, Rgba};
use image::RgbaImage;

use crate::workspace::tabs::Windows;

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

/// Decoded pictures past this many bytes are kept only for the documents on screen.
const KEPT_BYTES: u64 = 256 * 1024 * 1024;

/// How many times a picture is halved for [`image_for`]: down to 1/64 of its decoded size.
const LEVELS: usize = 6;

thread_local! {
    static SCREEN: RefCell<HashMap<u64, Option<Arc<RenderImage>>>> = RefCell::default();
    /// The halvings of the pictures in `SCREEN`, by picture and level, 1 for half; with all its levels a picture
    /// takes a third more memory, and they are dropped with it.
    static HALVES: RefCell<HashMap<(u64, usize), Arc<RenderImage>>> = RefCell::default();
    /// The color of each picture in `HALVES`, the average of its pixels.
    static COLOR: RefCell<HashMap<u64, Rgba>> = RefCell::default();
    /// Pictures whose halvings are being made.
    static PENDING: RefCell<HashSet<u64>> = RefCell::default();
    /// Pictures being decoded for `SCREEN`.
    #[cfg(not(target_family = "wasm"))]
    static DECODING: RefCell<HashSet<u64>> = RefCell::default();
    /// Counts the pictures decoded and the halvings made, so the canvas knows to paint its cached layers again.
    static GENERATION: Cell<u64> = const { Cell::new(0) };
}

/// What [`decoded`] has of a picture.
pub(crate) enum Decoded {
    Ready(Arc<RenderImage>),
    /// Being decoded off the main thread; a placeholder of its frame stands in for it until it is ready.
    // The web build decodes in place, so it is never waiting.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    Pending,
    /// Not an image this app reads.
    Unreadable,
}

impl From<Option<Arc<RenderImage>>> for Decoded {
    fn from(image: Option<Arc<RenderImage>>) -> Self {
        image.map_or(Decoded::Unreadable, Decoded::Ready)
    }
}

/// Picture `pic` ready for GPUI to paint, decoded once and kept for later frames; with `smaller`, its halvings for
/// [`image_for`] are made along with it.
///
/// Decoding the 150 pictures of a fitted whiteboard took 114 ms of one frame on the main thread, so outside the web
/// a picture first shown is decoded in the background, and the windows are painted again when it is ready.
pub(crate) fn decoded(pic: &Picture, smaller: bool, cx: &mut App) -> Decoded {
    if let Some(found) = SCREEN.with_borrow(|cache| cache.get(&pic.id()).cloned()) {
        return found.into();
    }
    decode(pic, smaller, cx)
}

/// Whether [`decoded`] would paint `pic` rather than a placeholder of it.
pub(crate) fn shown(pic: &Picture) -> bool {
    cfg!(target_family = "wasm") || SCREEN.with_borrow(|cache| cache.contains_key(&pic.id()))
}

/// The single-threaded web build has no thread to decode on, so it decodes in place.
#[cfg(target_family = "wasm")]
fn decode(pic: &Picture, _smaller: bool, _cx: &mut App) -> Decoded {
    let made = rgba(pic, SCREEN_MAX).map(gpui_image);
    SCREEN.with_borrow_mut(|cache| cache.insert(pic.id(), made.clone()));
    made.into()
}

#[cfg(not(target_family = "wasm"))]
fn decode(pic: &Picture, smaller: bool, cx: &mut App) -> Decoded {
    let id = pic.id();
    if !DECODING.with_borrow_mut(|decoding| decoding.insert(id)) {
        return Decoded::Pending;
    }
    let made = cx.background_executor().spawn({
        let pic = pic.clone();
        async move {
            let img = rgba(&pic, SCREEN_MAX).map(bgra)?;
            let levels = if smaller {
                halvings(img.as_raw(), img.width(), img.height(), LEVELS)
            } else {
                Vec::new()
            };
            Some((img, levels))
        }
    });
    cx.spawn(async move |cx| {
        let made = made.await;
        DECODING.with_borrow_mut(|decoding| decoding.remove(&id));
        let image = made.map(|(img, levels)| {
            keep_halvings(id, levels);
            Arc::new(RenderImage::new(vec![image::Frame::new(img)]))
        });
        SCREEN.with_borrow_mut(|cache| cache.insert(id, image));
        GENERATION.set(GENERATION.get() + 1);
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
    Decoded::Pending
}

/// Frees the decoded pictures that no document open in any window holds or, while they pass [`KEPT_BYTES`], that no
/// document on screen holds.
pub(crate) fn release_unused(cx: &mut App) {
    if SCREEN.with_borrow(HashMap::is_empty) {
        return;
    }
    let mut open = HashSet::new();
    let mut on_screen = HashSet::new();
    for (_, workspace) in &cx.default_global::<Windows>().0.clone() {
        let Some(workspace) = workspace.upgrade() else {
            continue;
        };
        let workspace = workspace.read(cx);
        for (i, doc) in workspace.docs.iter().enumerate() {
            let models = doc.project_ref().models.iter().map(|m| &m.diagram);
            let pictures = models
                .chain([&doc.diagram])
                .flat_map(|diagram| &diagram.elements)
                .filter_map(|element| element.picture.as_ref())
                .map(Picture::id);
            let held: HashSet<u64> = pictures.collect();
            if workspace.active == Some(i) {
                on_screen.extend(&held);
            }
            open.extend(held);
        }
    }
    release_except(&open, cx);
    if held_bytes() > KEPT_BYTES {
        release_except(&on_screen, cx);
    }
}

fn release_except(used: &HashSet<u64>, cx: &mut App) {
    let mut freed: Vec<Arc<RenderImage>> = Vec::new();
    SCREEN.with_borrow_mut(|cache| {
        let gone = cache.extract_if(|id, _| !used.contains(id));
        freed.extend(gone.filter_map(|(_, image)| image));
    });
    HALVES.with_borrow_mut(|halves| {
        let gone = halves.extract_if(|(id, _), _| !used.contains(id));
        freed.extend(gone.map(|(_, image)| image));
    });
    COLOR.with_borrow_mut(|colors| colors.retain(|id, _| used.contains(id)));
    drop_images(freed, cx);
}

/// Frees pictures of the canvas with [`free_textures`], and has it paint its cached layers again without them.
pub(crate) fn drop_images(images: Vec<Arc<RenderImage>>, cx: &mut App) {
    if images.is_empty() {
        return;
    }
    GENERATION.set(GENERATION.get() + 1);
    free_textures(images, cx);
    cx.defer(App::refresh_windows);
}

/// Takes `images` off the graphics card, where each stays from its first paint until it is dropped.
pub(crate) fn free_textures(images: impl IntoIterator<Item = Arc<RenderImage>>, cx: &mut App) {
    let images: Vec<_> = images.into_iter().collect();
    // Deferred because `drop_image` misses the window being updated, which is out of the app's windows meanwhile:
    // switching between documents kept a page of about 9 MB on every switch.
    cx.defer(move |cx| {
        for image in images {
            cx.drop_image(image, None);
        }
    });
}

/// Bytes of the pictures [`decoded`] and [`image_for`] keep.
pub(crate) fn held_bytes() -> u64 {
    let screen: u64 = SCREEN.with(|cache| {
        cache
            .borrow()
            .values()
            .flatten()
            .map(|image| bytes_of(image))
            .sum()
    });
    let halves: u64 =
        HALVES.with_borrow(|halves| halves.values().map(|image| bytes_of(image)).sum());
    screen + halves
}

/// Changes each time pictures are decoded or their halvings are ready, which the canvas then paints instead of
/// what it painted before.
pub(crate) fn generation() -> u64 {
    GENERATION.get()
}

/// The color of picture `pic` once [`image_for`] has made its halvings.
pub(crate) fn color(pic: &Picture) -> Option<Rgba> {
    COLOR.with_borrow(|colors| colors.get(&pic.id()).copied())
}

/// Picture `pic`, decoded as `image`, to paint `side` device pixels long on its longer side: the smallest halving of
/// `image` that still covers `side`. Halvings are made off the main thread the first time one is wanted; until they
/// are ready `image` is painted.
pub(crate) fn image_for(
    pic: &Picture,
    image: Arc<RenderImage>,
    side: f32,
    cx: &mut App,
) -> Arc<RenderImage> {
    let size = image.size(0);
    let longer = u32::try_from(size.width.0.max(size.height.0)).unwrap_or(0);
    let wanted = level_for(longer, side);
    if wanted == 0 {
        return image;
    }
    let id = pic.id();
    let ready = HALVES.with_borrow(|halves| {
        (1..=wanted)
            .rev()
            .find_map(|level| halves.get(&(id, level)).cloned())
    });
    if let Some(ready) = ready {
        return ready;
    }
    let started = PENDING.with_borrow_mut(|pending| pending.insert(id));
    let source = image.as_bytes(0).map(<[u8]>::to_vec);
    if let (true, Some(bytes)) = (started, source) {
        let (w, h) = (size.width.0.max(0) as u32, size.height.0.max(0) as u32);
        let made = cx
            .background_executor()
            .spawn(async move { halvings(&bytes, w, h, LEVELS) });
        cx.spawn(async move |cx| {
            let levels = made.await;
            PENDING.with_borrow_mut(|pending| pending.remove(&id));
            keep_halvings(id, levels);
            GENERATION.set(GENERATION.get() + 1);
            cx.update(|cx| cx.refresh_windows());
        })
        .detach();
    }
    image
}

/// Keeps `levels`, the [`halvings`] of picture `id`, and its color from the last.
fn keep_halvings(id: u64, levels: Vec<(u32, u32, Vec<u8>)>) {
    let average = levels.last().map(|(_, _, bytes)| average_bgra(bytes));
    HALVES.with_borrow_mut(|halves| {
        for (level, (w, h, bytes)) in levels.into_iter().enumerate() {
            if let Some(frame) = RgbaImage::from_raw(w, h, bytes) {
                let image = RenderImage::new(vec![image::Frame::new(frame)]);
                halves.insert((id, level + 1), Arc::new(image));
            }
        }
    });
    if let Some(average) = average {
        COLOR.with_borrow_mut(|colors| colors.insert(id, average));
    }
}

/// The level, in halvings of a picture `longer` pixels on its longer side, to paint it `side` pixels long: the
/// most halvings that still leave at least `side` pixels, at most [`LEVELS`].
pub(crate) fn level_for(longer: u32, side: f32) -> usize {
    (1..=LEVELS)
        .take_while(|level| (longer >> level) as f32 >= side.max(1.0))
        .last()
        .unwrap_or(0)
}

/// `levels` halvings of a `w` by `h` picture of four bytes a pixel, each the average of two by two pixels of the
/// one before, with their sizes; a side never goes under one pixel.
pub(crate) fn halvings(bytes: &[u8], w: u32, h: u32, levels: usize) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out: Vec<(u32, u32, Vec<u8>)> = Vec::with_capacity(levels);
    let (mut from_w, mut from_h, mut from) = (w, h, bytes.to_vec());
    for _ in 0..levels {
        let (to_w, to_h) = ((from_w / 2).max(1), (from_h / 2).max(1));
        let mut to = vec![0u8; (to_w * to_h * 4) as usize];
        for y in 0..to_h {
            for x in 0..to_w {
                let mut sum = [0u32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(from_w - 1), (2 * y + dy).min(from_h - 1));
                    let at = ((sy * from_w + sx) * 4) as usize;
                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += u32::from(from.get(at + channel).copied().unwrap_or(0));
                    }
                }
                let at = ((y * to_w + x) * 4) as usize;
                for (channel, total) in sum.iter().enumerate() {
                    if let Some(byte) = to.get_mut(at + channel) {
                        *byte = ((total + 2) / 4) as u8;
                    }
                }
            }
        }
        out.push((to_w, to_h, to.clone()));
        (from_w, from_h, from) = (to_w, to_h, to);
    }
    out
}

/// The average color of a picture of four bytes a pixel in GPUI's blue, green, red, alpha order, its channels
/// weighted by alpha.
fn average_bgra(bytes: &[u8]) -> Rgba {
    let mut sum = [0.0f32; 4];
    for pixel in bytes.as_chunks::<4>().0 {
        let alpha = f32::from(pixel[3]) / 255.0;
        sum[0] += f32::from(pixel[2]) * alpha;
        sum[1] += f32::from(pixel[1]) * alpha;
        sum[2] += f32::from(pixel[0]) * alpha;
        sum[3] += alpha;
    }
    let count = (bytes.len() / 4).max(1) as f32;
    let weight = sum[3].max(f32::MIN_POSITIVE) * 255.0;
    Rgba {
        r: sum[0] / weight,
        g: sum[1] / weight,
        b: sum[2] / weight,
        a: sum[3] / count,
    }
}

/// Bytes of the first frame of `image`.
pub(crate) fn bytes_of(image: &RenderImage) -> u64 {
    image.as_bytes(0).map_or(0, |bytes| bytes.len() as u64)
}

/// `img` as a GPUI image, swapped to the BGRA order GPUI uploads.
pub(crate) fn gpui_image(img: image::RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![image::Frame::new(bgra(img))]))
}

/// The first frame of GPUI image `image` as PNG bytes.
pub(crate) fn png_of(image: &RenderImage) -> Option<Vec<u8>> {
    let size = image.size(0);
    let (w, h) = (
        u32::try_from(size.width.0).ok()?,
        u32::try_from(size.height.0).ok()?,
    );
    let rgba = bgra(RgbaImage::from_raw(w, h, image.as_bytes(0)?.to_vec())?);
    let mut png = Vec::new();
    rgba.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

/// `img` with red and blue swapped: from RGBA to the BGRA order GPUI uploads, or back.
fn bgra(mut img: image::RgbaImage) -> image::RgbaImage {
    for px in img.pixels_mut() {
        px.0.swap(0, 2);
    }
    img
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

    #[gpui::test]
    fn a_picture_is_decoded_in_the_background_once_and_then_kept(cx: &mut gpui::TestAppContext) {
        let pic = Picture::from_bytes("image/png", &tiny_png());
        let before = generation();
        assert!(!shown(&pic));
        assert!(matches!(
            cx.update(|cx| decoded(&pic, false, cx)),
            Decoded::Pending
        ));
        assert!(
            matches!(cx.update(|cx| decoded(&pic, false, cx)), Decoded::Pending),
            "asked again before it is ready, it is not decoded twice"
        );
        cx.run_until_parked();
        assert!(shown(&pic));
        assert!(generation() > before, "the canvas paints it once ready");
        let Decoded::Ready(image) = cx.update(|cx| decoded(&pic, false, cx)) else {
            panic!("decoded");
        };
        assert_eq!((image.size(0).width.0, image.size(0).height.0), (3, 2));
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255], "BGRA");
        let broken = Picture::from_bytes("image/png", b"nope");
        cx.update(|cx| decoded(&broken, false, cx));
        cx.run_until_parked();
        assert!(matches!(
            cx.update(|cx| decoded(&broken, false, cx)),
            Decoded::Unreadable
        ));
    }

    #[gpui::test]
    fn pictures_no_open_document_holds_are_freed(cx: &mut gpui::TestAppContext) {
        let kept = Picture::from_bytes("image/png", &tiny_png());
        let closed = Picture::from_url(&format!("{}#closed", kept.url())).unwrap();
        for pic in [&kept, &closed] {
            SCREEN.with_borrow_mut(|cache| {
                cache.insert(pic.id(), Some(gpui_image(RgbaImage::new(4, 4))));
            });
            keep_halvings(pic.id(), halvings(&[0; 64], 4, 4, 2));
        }
        let (before, painted) = (held_bytes(), generation());
        cx.update(|cx| release_except(&HashSet::from([kept.id()]), cx));
        assert!(shown(&kept) && color(&kept).is_some());
        assert!(!shown(&closed) && color(&closed).is_none());
        assert_eq!(held_bytes(), before / 2);
        assert!(generation() > painted, "a cached layer is painted again");
    }

    #[gpui::test]
    fn a_picture_first_shown_zoomed_out_is_decoded_with_its_halvings(
        cx: &mut gpui::TestAppContext,
    ) {
        let pic = Picture::from_bytes("image/png", &tiny_png());
        cx.update(|cx| decoded(&pic, true, cx));
        cx.run_until_parked();
        assert!(color(&pic).is_some());
        let Decoded::Ready(image) = cx.update(|cx| decoded(&pic, true, cx)) else {
            panic!("decoded");
        };
        let half = cx.update(|cx| image_for(&pic, image, 1.0, cx));
        assert_eq!((half.size(0).width.0, half.size(0).height.0), (1, 1));
    }

    #[test]
    fn a_picture_is_painted_from_the_smallest_halving_that_covers_it() {
        assert_eq!(level_for(1024, 2000.0), 0);
        assert_eq!(level_for(1024, 1024.0), 0);
        assert_eq!(level_for(1024, 512.0), 1);
        assert_eq!(level_for(1024, 300.0), 1);
        assert_eq!(level_for(1024, 100.0), 3);
        assert_eq!(level_for(1024, 1.0), LEVELS);
        assert_eq!(level_for(0, 10.0), 0);
    }

    #[test]
    fn halving_averages_two_by_two_pixels_down_to_one() {
        let bytes: Vec<u8> = [
            [0, 0, 0, 255],
            [200, 100, 40, 255],
            [0, 0, 0, 255],
            [200, 100, 40, 255],
        ]
        .concat();
        let levels = halvings(&bytes, 2, 2, 3);
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[0], (1, 1, vec![100, 50, 20, 255]));
        assert_eq!(levels[2], (1, 1, vec![100, 50, 20, 255]));
        let odd = halvings(&[255; 5 * 3 * 4], 5, 3, 1);
        assert_eq!((odd[0].0, odd[0].1), (2, 1));
        let color = average_bgra(&levels[0].2);
        assert!((color.r - 20.0 / 255.0).abs() < 1e-6 && (color.b - 100.0 / 255.0).abs() < 1e-6);
        assert!((color.a - 1.0).abs() < 1e-6);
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
