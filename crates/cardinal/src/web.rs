//! Browser-only helpers for the WebAssembly build, where there is no file system.
//!
//! Files are handed to the user as downloads of an in-memory `Blob`; the MIME type is chosen from the file extension.

pub mod bridge;

use js_sys::{Array, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, File, FilePropertyBag, HtmlAnchorElement, Navigator, ShareData, Url,
};

fn blob_url(bytes: &[u8], mime: &str) -> Option<String> {
    let parts = Array::new();
    parts.push(&Uint8Array::from(bytes).into());
    let opts = BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &opts).ok()?;
    Url::create_object_url_with_blob(&blob).ok()
}

fn mime_of(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "sql" | "txt" | "mmd" | "md" | "prisma" | "dbml" => "text/plain;charset=utf-8",
        "json" | "cardinal" => "application/json",
        _ => "application/octet-stream",
    }
}

/// Whether the page runs as the installed app (a PWA window) rather than in a browser tab.
/// iOS reports it through `navigator.standalone` instead of the display-mode media query.
pub fn installed() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let matches = |query: &str| {
        window
            .match_media(query)
            .ok()
            .flatten()
            .is_some_and(|list| list.matches())
    };
    matches("(display-mode: standalone)")
        || matches("(display-mode: window-controls-overlay)")
        || js_sys::Reflect::get(&window.navigator(), &"standalone".into())
            .ok()
            .is_some_and(|value| value.is_truthy())
}

/// Starts a browser download of `bytes` named `name`. Errors with a message when the browser refuses the blob or there is no document.
///
/// The object URL is deliberately never revoked, because the download may still be reading it.
pub fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
    let url = blob_url(bytes, mime_of(name)).ok_or(cardinal_i18n::tr!("files.browser_refused"))?;
    let no_document = || cardinal_i18n::tr!("files.no_document");
    let doc = web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(no_document)?;
    let anchor: HtmlAnchorElement = doc
        .create_element("a")
        .map_err(|_| no_document())?
        .dyn_into()
        .map_err(|_| no_document())?;
    anchor.set_href(&url);
    anchor.set_download(name);
    // Not revoked: the download may still be reading it.
    anchor.click();
    Ok(())
}

/// What the Web Share API is handed to share `bytes` as a file named `name`.
fn share_data(name: &str, bytes: &[u8]) -> Option<ShareData> {
    let options = FilePropertyBag::new();
    options.set_type(mime_of(name));
    let parts = Array::of1(&Uint8Array::from(bytes));
    let file = File::new_with_u8_array_sequence_and_options(&parts, name, &options).ok()?;
    let data = ShareData::new();
    data.set_files(&Array::of1(&file));
    Some(data)
}

/// The browser's navigator when it takes `data` to share.
fn sharer(data: &ShareData) -> Option<Navigator> {
    let navigator = web_sys::window()?.navigator();
    // A browser without the API has no such methods, and calling a missing one throws.
    let has = |method: &str| js_sys::Reflect::has(&navigator, &method.into()).unwrap_or(false);
    (has("canShare") && has("share") && navigator.can_share_with_data(data)).then_some(navigator)
}

/// Whether the browser can share a file with the extension of `name`.
pub fn can_share(name: &str) -> bool {
    share_data(name, &[]).is_some_and(|data| sharer(&data).is_some())
}

/// Opens the system's share sheet with `bytes` as a file named `name` and waits until it closes; closing it without
/// sharing is not an error. The browser refuses it when the user's last tap is more than a few seconds old.
pub async fn share(name: &str, bytes: &[u8]) -> Result<(), String> {
    let failed = || cardinal_i18n::tr!("phone.share_failed").to_string();
    let data = share_data(name, bytes).ok_or_else(failed)?;
    let navigator = sharer(&data).ok_or_else(failed)?;
    let Err(error) = JsFuture::from(navigator.share_with_data(&data)).await else {
        return Ok(());
    };
    let cancelled = js_sys::Reflect::get(&error, &"name".into())
        .is_ok_and(|name| name.as_string().as_deref() == Some("AbortError"));
    if cancelled {
        Ok(())
    } else {
        Err(failed())
    }
}

/// Opens `bytes` as a PDF in a new tab. Fails with a message when the browser blocks the pop-up.
pub fn open_pdf(bytes: &[u8]) -> Result<(), String> {
    let url =
        blob_url(bytes, "application/pdf").ok_or(cardinal_i18n::tr!("files.browser_refused"))?;
    web_sys::window()
        .ok_or_else(|| cardinal_i18n::tr!("files.no_window"))?
        .open_with_url_and_target(&url, "_blank")
        .map_err(|_| cardinal_i18n::tr!("files.popup_blocked"))?;
    Ok(())
}

/// Puts the PNG `bytes` on the browser's clipboard. Must run inside the user's input event, which the browser
/// requires; fails with a message when the browser has no clipboard that takes pictures.
pub fn copy_png(bytes: &[u8]) -> Result<(), String> {
    use js_sys::{Function, Object, Reflect};
    let refused = || cardinal_i18n::tr!("files.browser_refused");
    let window = web_sys::window().ok_or_else(|| cardinal_i18n::tr!("files.no_window"))?;
    let parts = Array::new();
    parts.push(&Uint8Array::from(bytes).into());
    let opts = BlobPropertyBag::new();
    opts.set_type("image/png");
    let blob =
        Blob::new_with_u8_array_sequence_and_options(&parts, &opts).map_err(|_| refused())?;
    let record = Object::new();
    Reflect::set(&record, &"image/png".into(), &blob).map_err(|_| refused())?;
    let constructor: Function = Reflect::get(&js_sys::global(), &"ClipboardItem".into())
        .map_err(|_| refused())?
        .dyn_into()
        .map_err(|_| refused())?;
    let item = Reflect::construct(&constructor, &Array::of1(&record)).map_err(|_| refused())?;
    let navigator = Reflect::get(&window, &"navigator".into()).map_err(|_| refused())?;
    let clipboard = Reflect::get(&navigator, &"clipboard".into()).map_err(|_| refused())?;
    let write: Function = Reflect::get(&clipboard, &"write".into())
        .map_err(|_| refused())?
        .dyn_into()
        .map_err(|_| refused())?;
    // The promise settles after this event; a later refusal shows in the browser's console, as for text.
    write
        .call1(&clipboard, &Array::of1(&item))
        .map_err(|_| refused())?;
    Ok(())
}
