//! The paper's text on the clipboard with its styles: as HTML that word processors and browsers read, and that they
//! put there for Cardinal to read back. On Windows the HTML goes in the system's "HTML Format"; everywhere it also
//! rides along with the plain text as Cardinal's own metadata, so a copy inside the app keeps its styles.

use gpui::ClipboardItem;

/// What starts the metadata of a clipboard item that holds the HTML of a paper's selection.
const METADATA: &str = "cardinal-html:";

/// A clipboard item of `text` that also carries `html`.
pub(crate) fn item(text: String, html: &str) -> ClipboardItem {
    ClipboardItem::new_string_with_metadata(text, format!("{METADATA}{html}"))
}

/// The HTML Cardinal put in `item`, if it did.
pub(crate) fn html_of(item: &ClipboardItem) -> Option<String> {
    item.metadata()?.strip_prefix(METADATA).map(str::to_string)
}

/// `fragment` wrapped in the header of the Windows "HTML Format", whose byte offsets say where the document and the
/// fragment start and end.
// https://learn.microsoft.com/windows/win32/dataxchg/html-clipboard-format
#[cfg(any(windows, test))]
pub(crate) fn cf_html(fragment: &str) -> String {
    const BEFORE: &str = "<html><body>\r\n<!--StartFragment-->";
    const AFTER: &str = "<!--EndFragment-->\r\n</body></html>";
    let header =
        |start_html: usize, end_html: usize, start_fragment: usize, end_fragment: usize| {
            format!(
                "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\n\
             StartFragment:{start_fragment:010}\r\nEndFragment:{end_fragment:010}\r\n"
            )
        };
    let start_html = header(0, 0, 0, 0).len();
    let start_fragment = start_html + BEFORE.len();
    let end_fragment = start_fragment + fragment.len();
    let end_html = end_fragment + AFTER.len();
    let header = header(start_html, end_html, start_fragment, end_fragment);
    format!("{header}{BEFORE}{fragment}{AFTER}")
}

/// The HTML of a Windows "HTML Format" text: what follows its header.
#[cfg(any(windows, test))]
pub(crate) fn html_of_cf(text: &str) -> &str {
    text.find('<')
        .and_then(|at| text.get(at..))
        .unwrap_or_default()
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn html_format() -> u32 {
    use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
    let name: Vec<u16> = "HTML Format\0".encode_utf16().collect();
    // SAFETY: `name` is a NUL-terminated UTF-16 string that lives across the call.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

/// Adds `fragment` as HTML to what is already on the clipboard. Returns whether it worked.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn add_html(fragment: &str) -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    let format = html_format();
    if format == 0 {
        return false;
    }
    let mut bytes = cf_html(fragment).into_bytes();
    bytes.push(0);
    // SAFETY: the clipboard is opened and closed on every path, the memory is written only while locked, and it is
    // freed here unless SetClipboardData succeeded and the system took it over.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        let target = if memory.is_null() {
            std::ptr::null_mut()
        } else {
            GlobalLock(memory) as *mut u8
        };
        let done = !target.is_null() && {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len());
            GlobalUnlock(memory);
            !SetClipboardData(format, memory).is_null()
        };
        if !done && !memory.is_null() {
            GlobalFree(memory);
        }
        CloseClipboard();
        done
    }
}

#[cfg(not(windows))]
pub(crate) fn add_html(_fragment: &str) -> bool {
    false
}

/// The HTML another program put on the clipboard, if any.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn read_html() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    let format = html_format();
    // SAFETY: the clipboard is opened and closed on every path, and the data is read only while its memory is locked,
    // within the size the system reports for it.
    unsafe {
        if format == 0 || IsClipboardFormatAvailable(format) == 0 {
            return None;
        }
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let memory = GetClipboardData(format);
        let mut bytes = Vec::new();
        if !memory.is_null() {
            let size = GlobalSize(memory);
            let source = GlobalLock(memory) as *const u8;
            if !source.is_null() {
                bytes.extend_from_slice(std::slice::from_raw_parts(source, size));
                GlobalUnlock(memory);
            }
        }
        CloseClipboard();
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        bytes.truncate(end);
        let text = String::from_utf8_lossy(&bytes);
        Some(html_of_cf(&text).to_string()).filter(|html| !html.is_empty())
    }
}

#[cfg(not(windows))]
pub(crate) fn read_html() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::{cf_html, html_of_cf};

    #[test]
    fn the_html_format_header_points_at_the_fragment() {
        let text = cf_html("<p>é</p>");
        let offset = |key: &str| -> usize {
            let at = text.find(key).unwrap() + key.len();
            text[at..at + 10].parse().unwrap()
        };
        let fragment = &text.as_bytes()[offset("StartFragment:")..offset("EndFragment:")];
        assert_eq!(fragment, "<p>é</p>".as_bytes());
        assert_eq!(offset("EndHTML:"), text.len());
        assert!(text[offset("StartHTML:")..].starts_with("<html>"));
        assert!(html_of_cf(&text).starts_with("<html><body>"));
    }
}
