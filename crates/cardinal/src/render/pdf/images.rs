use crate::render::services;

/// Side in pixels of the pictures icons are embedded as: sharp at twice the size they usually take on paper.
const SIDE: u32 = 128;

/// Something drawn as a picture on a PDF page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    /// A bundled service icon.
    Icon(&'static str),
    /// An image embedded in the diagram.
    Picture(cardinal_core::Picture),
}

/// Longest side in pixels of the images embedded in a PDF.
const PICTURE_MAX: u32 = 1600;

/// The pixels of `source` as straight-alpha RGBA rows, with their width and height; a transparent square when it
/// fails to draw.
fn pixels(source: &Source) -> (u32, u32, Vec<u8>) {
    let drawn = match source {
        Source::Icon(id) => services::find(id)
            .and_then(|icon| icon.raster(SIDE, SIDE))
            .map(|p| {
                let data = p
                    .pixels()
                    .iter()
                    .flat_map(|px| {
                        let color_u8 = px.demultiply();
                        [
                            color_u8.red(),
                            color_u8.green(),
                            color_u8.blue(),
                            color_u8.alpha(),
                        ]
                    })
                    .collect();
                (SIDE, SIDE, data)
            }),
        Source::Picture(pic) => crate::render::picture::rgba(pic, PICTURE_MAX).map(|img| {
            let (w, h) = img.dimensions();
            (w, h, img.into_raw())
        }),
    };
    drawn.unwrap_or_else(|| (SIDE, SIDE, vec![0; (SIDE * SIDE * 4) as usize]))
}

/// The PDF objects of `sources`, numbered from `first`, and the page's `/XObject` entries naming them `/Im0`,
/// `/Im1` and so on.
///
/// Each is an RGB picture with its alpha as a soft mask, both deflated.
pub(super) fn xobjects(sources: &[Source], first: usize) -> (String, Vec<Vec<u8>>) {
    let mut names = String::new();
    let mut objs = Vec::new();
    for (i, source) in sources.iter().enumerate() {
        let (w, h, data) = pixels(source);
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        let mut alpha = Vec::with_capacity((w * h) as usize);
        for px in data.as_chunks::<4>().0 {
            rgb.extend_from_slice(&px[..3]);
            alpha.push(px[3]);
        }
        let image = first + objs.len();
        names.push_str(&format!("/Im{i} {} 0 R ", image + 1));
        objs.push(stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB \
                 /BitsPerComponent 8 /SMask {} 0 R",
                image + 2
            ),
            &rgb,
        ));
        objs.push(stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray \
                 /BitsPerComponent 8"
            ),
            &alpha,
        ));
    }
    (names, objs)
}

/// A deflated stream object with the dictionary entries `dict`.
fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
    let mut out = format!(
        "<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n",
        packed.len()
    )
    .into_bytes();
    out.extend_from_slice(&packed);
    out.extend_from_slice(b"\nendstream");
    out
}
