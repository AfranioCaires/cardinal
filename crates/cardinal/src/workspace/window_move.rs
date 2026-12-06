use gpui::Window;

/// Hands `window` to the system's window drag, so it follows the pointer until the mouse button is released.
///
/// This is how a torn-off tab keeps moving with the pointer, as in browsers. Returns whether the move started.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn follow_pointer(window: &Window) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        PostMessageW, SetForegroundWindow, SC_MOVE, WM_SYSCOMMAND,
    };
    /// The `HTCAPTION` hit-test code added to `SC_MOVE`: a move driven by the mouse, not the keyboard.
    const DRAG_MOVE: usize = SC_MOVE as usize + 2;
    let Some(hwnd) = hwnd(window) else {
        return false;
    };
    // SAFETY: `hwnd` is the live window GPUI created; the calls only release the mouse capture of this thread and
    // post a message to that window.
    unsafe {
        ReleaseCapture();
        SetForegroundWindow(hwnd);
        PostMessageW(hwnd, WM_SYSCOMMAND, DRAG_MOVE, 0) != 0
    }
}

/// The system handle of `window`.
#[cfg(windows)]
fn hwnd(window: &Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return None;
    };
    Some(h.hwnd.get() as windows_sys::Win32::Foundation::HWND)
}

/// Maximizes `window`, or restores it when it is maximized, with the system command a caption double-click sends.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn toggle_maximized(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        PostMessageW, SC_MAXIMIZE, SC_RESTORE, WM_SYSCOMMAND,
    };
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let command = if window.is_maximized() {
        SC_RESTORE
    } else {
        SC_MAXIMIZE
    };
    // SAFETY: `hwnd` is the live window GPUI created; the call only posts a message to it. A failed post leaves the
    // window as it is, which is all the user could be told.
    unsafe {
        PostMessageW(hwnd, WM_SYSCOMMAND, command as usize, 0);
    }
}

/// Hands `window` to the system's window drag where the platform supports it.
#[cfg(not(windows))]
pub(crate) fn follow_pointer(window: &Window) -> bool {
    window.start_window_move();
    true
}

/// Whether the left mouse button is held, read from the system so it works while another window has the pointer.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    // SAFETY: reads the global key state; no pointers are involved.
    let state = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) };
    state as u16 & 0x8000 != 0
}

/// Whether the left mouse button is held; unknown here, so a window move counts as over once it starts.
#[cfg(not(windows))]
pub(crate) fn button_down() -> bool {
    false
}
