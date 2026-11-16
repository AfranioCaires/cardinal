use resvg::tiny_skia::Pixmap;

/// `pix` as a packed device-independent bitmap: a `BITMAPINFOHEADER` followed by 32-bit BGRA rows, bottom row first.
///
/// Programs that read this format mostly ignore alpha, so the picture is laid on white first.
pub fn encode(pix: &Pixmap) -> Vec<u8> {
    let (w, h) = (pix.width(), pix.height());
    let mut out = Vec::with_capacity(40 + (w * h * 4) as usize);
    for v in [40u32, w, h] {
        out.extend(v.to_le_bytes());
    }
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    for v in [0u32, w * h * 4, 2835, 2835, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    let data = pix.data();
    for row in (0..h as usize).rev() {
        let line = &data[row * w as usize * 4..(row + 1) * w as usize * 4];
        for px in line.as_chunks::<4>().0 {
            // tiny-skia stores premultiplied RGBA, so laying it on white is `color + (255 - alpha)`.
            let on_white = |c: u8| c.saturating_add(255 - px[3]);
            out.extend([on_white(px[2]), on_white(px[1]), on_white(px[0]), 255]);
        }
    }
    out
}

/// Adds `dib` to what is already on the clipboard, so programs that only read bitmaps can paste the image too. Returns whether it worked.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn add_to_clipboard(dib: &[u8]) -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    // Standard clipboard format number of `CF_DIB` in the Windows SDK.
    const CF_DIB: u32 = 8;
    // SAFETY: the clipboard is opened and closed on every path, the memory is written only while
    // locked, and it is freed here unless SetClipboardData succeeded and the system took it over.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let mem = GlobalAlloc(GMEM_MOVEABLE, dib.len());
        let dst = if mem.is_null() {
            std::ptr::null_mut()
        } else {
            GlobalLock(mem) as *mut u8
        };
        let ok = !dst.is_null() && {
            std::ptr::copy_nonoverlapping(dib.as_ptr(), dst, dib.len());
            GlobalUnlock(mem);
            !SetClipboardData(CF_DIB, mem).is_null()
        };
        if !ok && !mem.is_null() {
            GlobalFree(mem);
        }
        CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::{Color, PremultipliedColorU8};

    #[test]
    fn rows_go_bottom_up_in_bgr_order_laid_on_white() {
        let mut pix = Pixmap::new(1, 2).unwrap();
        pix.fill(Color::TRANSPARENT);
        pix.pixels_mut()[0] = PremultipliedColorU8::from_rgba(200, 10, 20, 255).unwrap();
        let dib = encode(&pix);
        assert_eq!(dib.len(), 40 + 8);
        assert_eq!(u32::from_le_bytes(dib[8..12].try_into().unwrap()), 2);
        assert_eq!(&dib[40..44], &[255, 255, 255, 255]);
        assert_eq!(&dib[44..48], &[20, 10, 200, 255]);
    }
}
