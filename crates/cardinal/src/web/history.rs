//! One entry of the browser's history that stands for "not on the first screen": the back gesture and the back button
//! take it away and tell the page, which goes back a screen instead of being left.

use std::cell::Cell;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

thread_local! {
    /// Whether the page's own entry is the current one.
    static HELD: Cell<bool> = const { Cell::new(false) };
    /// How many entries the page itself is going back over, which are not the user's.
    static RELEASED: Cell<u32> = const { Cell::new(0) };
}

/// Calls `on_back` every time the user goes back from the entry [`hold`] made.
pub fn on_back(mut on_back: impl FnMut() + 'static) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let listener = Closure::<dyn FnMut()>::new(move || {
        if RELEASED.get() > 0 {
            RELEASED.set(RELEASED.get() - 1);
            // A screen opened while the browser was still going back put its entry on the one that just went.
            if HELD.replace(false) {
                hold(true);
            }
            return;
        }
        if HELD.replace(false) {
            on_back();
        }
    });
    // A browser that refuses the listener keeps its own back, which leaves the page as any other page.
    window
        .add_event_listener_with_callback("popstate", listener.as_ref().unchecked_ref())
        .ok();
    // Lives as long as the page.
    listener.forget();
}

/// Makes the page's entry the current one while `inner`, and goes back over it once the page is on its first screen
/// again. Calling it again with the same value does nothing.
pub fn hold(inner: bool) {
    if HELD.get() == inner {
        return;
    }
    let Some(history) = web_sys::window().and_then(|window| window.history().ok()) else {
        return;
    };
    if inner {
        HELD.set(history.push_state(&JsValue::NULL, "").is_ok());
    } else if history.back().is_ok() {
        HELD.set(false);
        RELEASED.set(RELEASED.get() + 1);
    }
}
