//! Browser glue of the `postMessage` protocol ([`cardinal_core::bridge`]) for the editor embedded in a host page.
//!
//! The listener only decodes and queues; the workspace drains the queue on its own timer, so no message handler ever
//! touches the UI state from outside GPUI.

use std::cell::RefCell;
use std::collections::VecDeque;

use cardinal_core::bridge::{self, FromEditor, ToEditor};
use js_sys::{Array, ArrayBuffer, Object, Reflect, Uint8Array, JSON};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{MessageEvent, Window};

/// What the page told the editor since the last [`drain`].
pub enum Inbound {
    /// A decoded message of the host and its `bytes`, when it carried them.
    Message(ToEditor, Option<Vec<u8>>),
    /// A message that came from the host but is not valid, with the reason.
    Invalid(String),
    /// The page lost focus: unsaved work should be handed over now.
    Blur,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Inbound>> = const { RefCell::new(VecDeque::new()) };
}

fn push(item: Inbound) {
    QUEUE.with(|queue| queue.borrow_mut().push_back(item));
}

/// Takes every queued item, oldest first.
pub fn drain() -> Vec<Inbound> {
    QUEUE.with(|queue| queue.borrow_mut().drain(..).collect())
}

/// The window that embeds this page, or `None` when the page is not inside a frame.
fn host() -> Option<Window> {
    let window = web_sys::window()?;
    let parent = window.parent().ok().flatten()?;
    (!Object::is(&window, &parent)).then_some(parent)
}

/// Whether the page was opened to be embedded: the address carries `host=1`.
pub fn hosted() -> bool {
    let search = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    search
        .trim_start_matches('?')
        .split('&')
        .any(|pair| pair == "host=1")
}

fn bytes_of(data: &JsValue) -> Option<Vec<u8>> {
    let field = Reflect::get(data, &"bytes".into()).ok()?;
    let buffer = field.dyn_into::<ArrayBuffer>().ok()?;
    Some(Uint8Array::new(&buffer).to_vec())
}

fn on_message(event: MessageEvent) {
    let from_host = match (event.source(), host()) {
        (Some(source), Some(parent)) => Object::is(&source, &parent),
        _ => false,
    };
    if !from_host {
        return;
    }
    let data = event.data();
    let Some(json) = JSON::stringify(&data).ok().and_then(|s| s.as_string()) else {
        return;
    };
    match bridge::parse(&json) {
        Ok(message) => push(Inbound::Message(message, bytes_of(&data))),
        Err(bridge::ParseError::Protocol) => {}
        Err(bridge::ParseError::Malformed(reason)) => push(Inbound::Invalid(reason)),
        Err(bridge::ParseError::UnknownType(kind)) => push(Inbound::Invalid(kind)),
    }
}

/// Starts listening to the host page and to the page losing focus.
pub fn install() {
    let Some(window) = web_sys::window() else {
        return;
    };
    // A browser that refuses a listener leaves the embedded editor without that input; the page has no
    // other channel to tell the user.
    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(on_message);
    window
        .add_event_listener_with_callback("message", on_message.as_ref().unchecked_ref())
        .ok();
    // Lives as long as the page.
    on_message.forget();
    let on_blur = Closure::<dyn FnMut()>::new(|| push(Inbound::Blur));
    window
        .add_event_listener_with_callback("blur", on_blur.as_ref().unchecked_ref())
        .ok();
    on_blur.forget();
}

/// Sends `message` to the host page. `bytes` are copied once into an `ArrayBuffer`, which is then transferred to the
/// host without a second copy.
pub fn post(message: &FromEditor, bytes: Option<Vec<u8>>) {
    let Some(parent) = host() else { return };
    let Ok(envelope) = JSON::parse(&message.encode()) else {
        return;
    };
    let transfer = Array::new();
    if let Some(bytes) = bytes {
        let buffer = Uint8Array::from(bytes.as_slice()).buffer();
        Reflect::set(&envelope, &"bytes".into(), &buffer).ok();
        transfer.push(&buffer);
    }
    // The host's origin is opaque to a sandboxed frame, so only "*" reaches it; no message carries a secret.
    parent
        .post_message_with_transfer(&envelope, "*", &transfer)
        .ok();
}
