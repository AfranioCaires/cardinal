//! Native cursor control for the canvas.
//!
//! Windows sends `WM_SETCURSOR` only while no mouse button is held, so a cursor
//! chosen at drag start never shows; the canvas sets the system cursor itself
//! through these functions. Other platforms ignore them and rely on GPUI's own
//! cursor style.

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod imp {
    use windows_sys::core::PCWSTR;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        LoadCursorW, SetCursor, IDC_ARROW, IDC_SIZEALL,
    };

    fn show(id: PCWSTR) {
        // SAFETY: `id` is one of the system cursor ids, which LoadCursorW reads with no module handle; the
        // returned shared cursor is never freed, and SetCursor accepts any cursor handle, null included.
        unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), id)) };
    }

    pub fn hand() {
        show(IDC_SIZEALL)
    }

    pub fn arrow() {
        show(IDC_ARROW)
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn hand() {}
    pub fn arrow() {}
}

/// Shows the pan cursor (a four-way arrow on Windows) while hovering draggable space. No-op off Windows.
pub fn open_hand() {
    imp::hand()
}

/// Shows the pan cursor while a drag is in progress. Identical to [`open_hand`] because Windows has no separate closed-hand cursor.
pub fn closed_hand() {
    imp::hand()
}

/// Restores the standard arrow cursor. No-op off Windows.
pub fn arrow() {
    imp::arrow()
}
