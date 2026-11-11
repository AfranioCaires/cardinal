use crate::render::services;

/// Side in pixels of the pictures icons are embedded as: sharp at twice the size they usually take on paper.
const SIDE: u32 = 128;

/// The PDF objects of the service icons `icons`, numbered from `first`, and the page's `/XObject` entries naming
/// them `/Im0`, `/Im1` and so on.
///
/// Each icon is an RGB picture with its alpha as a soft mask, both deflated. An icon that fails to draw is left
/// fully transparent.
pub(super) fn xobjects(icons: &[&'static str], first: usize) -> (String, Vec<Vec<u8>>) {
    let mut names = String::new();
    let mut objs = Vec::new();
    for (i, id) in icons.iter().enumerate() {
        let pix = services::find(id).and_then(|icon| icon.raster(SIDE, SIDE));
        let mut rgb = Vec::with_capacity((SIDE * SIDE * 3) as usize);
        let mut alpha = Vec::with_capacity((SIDE * SIDE) as usize);
        match &pix {
            Some(p) => {
                for px in p.pixels() {
                    let c = px.demultiply();
                    rgb.extend([c.red(), c.green(), c.blue()]);
                    alpha.push(c.alpha());
                }
            }
            None => {
                rgb.resize((SIDE * SIDE * 3) as usize, 255);
                alpha.resize((SIDE * SIDE) as usize, 0);
            }
        }
        let image = first + objs.len();
        names.push_str(&format!("/Im{i} {} 0 R ", image + 1));
        objs.push(stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {SIDE} /Height {SIDE} /ColorSpace /DeviceRGB \
                 /BitsPerComponent 8 /SMask {} 0 R",
                image + 2
            ),
            &rgb,
        ));
        objs.push(stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {SIDE} /Height {SIDE} /ColorSpace /DeviceGray \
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
