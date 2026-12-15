//! Reading the pixels of one of the process's own windows, for the screenshots of the QA.
//!
//! Only pixels are read: no input is sent to the window or to the system.

/// A captured image: its size in pixels and its RGBA bytes, row after row from the top.
pub struct Capture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The client area of window `hwnd` as the compositor shows it, including content drawn with DirectX.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn window(hwnd: isize) -> Option<Capture> {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, PW_RENDERFULLCONTENT};

    let hwnd = hwnd as HWND;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is a window of this process and `rect` is a valid out pointer.
    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // A negative height asks for the rows from the top down.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [Default::default()],
    };
    let mut bgra = vec![0u8; width as usize * height as usize * 4];
    // SAFETY: every handle is created here, checked before use and released before returning; `bgra` holds exactly
    // `width * height` 32-bit pixels, which is what `info` asks `GetDIBits` to write.
    let rows = unsafe {
        let screen = GetDC(hwnd);
        if screen.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let rows = if memory.is_null() || bitmap.is_null() {
            0
        } else {
            let previous = SelectObject(memory, bitmap);
            let printed = PrintWindow(hwnd, memory, PW_RENDERFULLCONTENT);
            SelectObject(memory, previous);
            if printed == 0 {
                0
            } else {
                GetDIBits(
                    memory,
                    bitmap,
                    0,
                    height as u32,
                    bgra.as_mut_ptr().cast(),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            }
        };
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !memory.is_null() {
            DeleteDC(memory);
        }
        ReleaseDC(hwnd, screen);
        rows
    };
    if rows != height {
        return None;
    }
    Some(Capture {
        width: width as u32,
        height: height as u32,
        rgba: to_rgba(bgra),
    })
}

/// Screenshots are only taken on Windows.
#[cfg(not(windows))]
pub fn window(_hwnd: isize) -> Option<Capture> {
    None
}

/// Swaps blue and red and makes every pixel opaque, since GDI leaves the alpha byte undefined.
#[cfg(any(windows, test))]
fn to_rgba(mut bgra: Vec<u8>) -> Vec<u8> {
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    bgra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gdi_pixels_become_opaque_rgba() {
        assert_eq!(
            to_rgba(vec![1, 2, 3, 0, 4, 5, 6, 7]),
            vec![3, 2, 1, 255, 6, 5, 4, 255]
        );
    }
}
