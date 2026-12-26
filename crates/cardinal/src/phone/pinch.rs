//! Two-finger pinches on the web.
//!
//! The engine's gesture recognizer follows one touch at a time and turns it into taps and pans; a second finger is
//! ignored and no pinch is ever reported. So the phone app listens to the browser's touch pointers itself, on the
//! window before the engine sees them, and the canvas reads the pinch on each frame while one is in progress.

use std::cell::RefCell;
use std::collections::BTreeMap;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::PointerEvent;

/// A pinch in progress, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pinch {
    /// The distance between the two fingers now over the distance when the second one landed.
    pub scale: f32,
    /// The point halfway between the fingers when the second one landed.
    pub from: (f32, f32),
    /// The point halfway between them now.
    pub center: (f32, f32),
}

#[derive(Default)]
struct Fingers {
    /// The touch pointers down, by pointer id, in the order they landed.
    down: BTreeMap<i32, (f32, f32)>,
    /// The distance and center of the first two fingers when the second one landed.
    start: Option<(f32, (f32, f32))>,
    installed: bool,
}

thread_local! {
    static FINGERS: RefCell<Fingers> = RefCell::new(Fingers::default());
}

/// The first two fingers down: their distance and the point halfway between them.
fn span(down: &BTreeMap<i32, (f32, f32)>) -> Option<(f32, (f32, f32))> {
    let mut fingers = down.values();
    let (ax, ay) = *fingers.next()?;
    let (bx, by) = *fingers.next()?;
    let distance = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
    Some((distance, ((ax + bx) / 2.0, (ay + by) / 2.0)))
}

fn on_pointer(event: PointerEvent) {
    if event.pointer_type() != "touch" {
        return;
    }
    let at = (event.client_x() as f32, event.client_y() as f32);
    let id = event.pointer_id();
    FINGERS.with(|fingers| {
        let mut fingers = fingers.borrow_mut();
        match event.type_().as_str() {
            "pointerdown" => {
                fingers.down.insert(id, at);
                if fingers.down.len() == 2 {
                    fingers.start = span(&fingers.down);
                }
            }
            "pointermove" => {
                if let Some(finger) = fingers.down.get_mut(&id) {
                    *finger = at;
                }
            }
            _ => {
                fingers.down.remove(&id);
                if fingers.down.len() < 2 {
                    fingers.start = None;
                }
            }
        }
    });
}

/// Starts following the touch pointers of the page. Calling it again does nothing.
pub(crate) fn install() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let first =
        FINGERS.with(|fingers| !std::mem::replace(&mut fingers.borrow_mut().installed, true));
    if !first {
        return;
    }
    let listener = Closure::<dyn FnMut(PointerEvent)>::new(on_pointer);
    let options = web_sys::AddEventListenerOptions::new();
    options.set_capture(true);
    options.set_passive(true);
    for kind in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
        // A browser that refuses the listener leaves the canvas with one-finger pans only; there is nothing to tell
        // the user that they could act on.
        window
            .add_event_listener_with_callback_and_add_event_listener_options(
                kind,
                listener.as_ref().unchecked_ref(),
                &options,
            )
            .ok();
    }
    // Lives as long as the page.
    listener.forget();
}

/// The pinch in progress, while two fingers are down.
pub(crate) fn current() -> Option<Pinch> {
    FINGERS.with(|fingers| {
        let fingers = fingers.borrow();
        let (start, from) = fingers.start?;
        let (now, center) = span(&fingers.down)?;
        Some(Pinch {
            scale: if start > 1.0 { now / start } else { 1.0 },
            from,
            center,
        })
    })
}
