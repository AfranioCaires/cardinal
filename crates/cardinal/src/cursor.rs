//! Native cursor control for the canvas.
//!
//! Windows sends `WM_SETCURSOR` only while no mouse button is held, so a cursor
//! chosen at drag start never shows; the canvas sets the system cursor itself
//! through these functions. Other platforms ignore them and rely on GPUI's own
//! cursor style.

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetCursor(cursor: *mut c_void) -> *mut c_void;
        fn LoadCursorW(inst: *mut c_void, name: *const u16) -> *mut c_void;
    }

    const IDC_ARROW: usize = 32512;
    const IDC_SIZEALL: usize = 32646;

    fn show(id: usize) {
        unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), id as *const u16)) };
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
