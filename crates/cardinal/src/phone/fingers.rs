//! The fingers on the page, read from the browser's touch pointers.
//!
//! The engine's gesture recognizer follows one touch at a time: a second finger is ignored, so no pinch is ever
//! reported, and a pan is locked to the axis it started along, so the canvas could not be dragged on a diagonal. So
//! the phone app listens to the touch pointers itself, on the window before the engine sees them. The canvas still
//! takes the engine's pan events to know when a pan happens on it, but moves by the finger's real travel read here.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::PointerEvent;

/// How far back, in milliseconds, the finger's last positions count toward its speed when it lifts.
const SPEED_WINDOW_MS: f64 = 100.0;

/// A finger that rested this long, in milliseconds, before lifting had stopped: it throws nothing.
const STOPPED_MS: f64 = 60.0;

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
    /// How far the only finger down travelled since the canvas last took it.
    pan: (f32, f32),
    /// The only finger's last positions, with their time in milliseconds.
    samples: VecDeque<(f64, f32, f32)>,
    /// The speed, in pixels per millisecond, of the last finger that lifted alone, until the canvas takes it.
    thrown: Option<(f32, f32)>,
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

/// The speed of a finger over its last `samples`, lifting at `now`.
fn speed(samples: &VecDeque<(f64, f32, f32)>, now: f64) -> Option<(f32, f32)> {
    let &(last_at, last_x, last_y) = samples.back()?;
    if now - last_at > STOPPED_MS {
        return None;
    }
    let &(first_at, first_x, first_y) = samples
        .iter()
        .find(|(at, _, _)| last_at - at <= SPEED_WINDOW_MS)?;
    let span = (last_at - first_at) as f32;
    (span > 0.0).then_some(((last_x - first_x) / span, (last_y - first_y) / span))
}

fn on_pointer(event: PointerEvent) {
    if event.pointer_type() != "touch" {
        return;
    }
    let at = (event.client_x() as f32, event.client_y() as f32);
    let id = event.pointer_id();
    let now = event.time_stamp();
    FINGERS.with(|fingers| {
        let mut fingers = fingers.borrow_mut();
        match event.type_().as_str() {
            "pointerdown" => {
                fingers.down.insert(id, at);
                fingers.pan = (0.0, 0.0);
                fingers.samples.clear();
                fingers.thrown = None;
                if fingers.down.len() == 2 {
                    fingers.start = span(&fingers.down);
                }
            }
            "pointermove" => {
                let alone = fingers.down.len() == 1;
                let Some(finger) = fingers.down.get_mut(&id) else {
                    return;
                };
                let (dx, dy) = (at.0 - finger.0, at.1 - finger.1);
                *finger = at;
                if alone {
                    fingers.pan.0 += dx;
                    fingers.pan.1 += dy;
                    fingers.samples.push_back((now, at.0, at.1));
                    while fingers
                        .samples
                        .front()
                        .is_some_and(|(then, _, _)| now - then > SPEED_WINDOW_MS)
                    {
                        fingers.samples.pop_front();
                    }
                }
            }
            kind => {
                let alone = fingers.down.len() == 1;
                if fingers.down.remove(&id).is_none() {
                    return;
                }
                if alone && kind == "pointerup" {
                    fingers.thrown = speed(&fingers.samples, now);
                }
                fingers.samples.clear();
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
        // A browser that refuses the listener leaves the canvas with the engine's own pans; there is nothing to tell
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

/// How many fingers are on the page.
pub(crate) fn down() -> usize {
    FINGERS.with(|fingers| fingers.borrow().down.len())
}

/// How far the only finger down travelled since the last call, in window pixels.
pub(crate) fn take_pan() -> (f32, f32) {
    FINGERS.with(|fingers| std::mem::take(&mut fingers.borrow_mut().pan))
}

/// The speed the last finger lifted at, in pixels per millisecond, once; `None` when it had stopped.
pub(crate) fn take_thrown() -> Option<(f32, f32)> {
    FINGERS.with(|fingers| fingers.borrow_mut().thrown.take())
}
