//! The phone's files. Every document lives in the app's own storage, the browser's on the web, and is saved each
//! time it changes: there is no file to pick and no "save" to forget.

use std::collections::HashMap;

use anyhow::{anyhow, Result};
use cardinal_core::format;
use serde::{Deserialize, Serialize};

use crate::doc::Document;
use crate::store;

const ORDER: &str = "phone/order.json";

fn name(id: u64) -> String {
    format!("phone/{id}.{}", format::EXTENSION)
}

/// The ids of every stored document file, readable or not.
fn stored() -> Vec<u64> {
    store::list("phone")
        .iter()
        .filter_map(|key| {
            let (id, extension) = key.strip_prefix("phone/")?.rsplit_once('.')?;
            (extension == format::EXTENSION).then(|| id.parse().ok())?
        })
        .collect()
}

/// A file's place in the list.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Entry {
    id: u64,
    /// When its content last changed, in Unix seconds, or 0 when that is not known.
    edited: u64,
}

/// The stored documents, the last changed first. When the order cannot be read, the files that are there still count,
/// after the ones it names.
fn order() -> Vec<Entry> {
    let mut entries: Vec<Entry> = store::read(ORDER)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut rest: Vec<u64> = stored()
        .into_iter()
        .filter(|id| !entries.iter().any(|entry| entry.id == *id))
        .collect();
    rest.sort_unstable_by(|a, b| b.cmp(a));
    entries.extend(rest.into_iter().map(|id| Entry { id, edited: 0 }));
    entries
}

fn now() -> u64 {
    web_time::SystemTime::now()
        .duration_since(web_time::SystemTime::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Whether there is any file to load.
pub(super) fn any() -> bool {
    !stored().is_empty()
}

/// The largest id a stored file has, so a new document never takes the name of one, even one that cannot be read.
pub(super) fn largest_id() -> u64 {
    stored().into_iter().max().unwrap_or(0)
}

/// The files as the start screen lists them.
#[derive(Default)]
pub(super) struct Shelf {
    /// The documents, the last changed first. One that cannot be read is left out, and its file kept.
    pub(super) docs: Vec<Document>,
    /// When each document last changed, in Unix seconds, for those where it is known.
    pub(super) edited: HashMap<u64, u64>,
    /// The room the files take, in the characters the browser counts.
    pub(super) used: usize,
}

pub(super) fn load() -> Shelf {
    let mut shelf = Shelf::default();
    for Entry { id, edited } in order() {
        let name = name(id);
        let Some(text) = store::read(&name) else {
            continue;
        };
        shelf.used += name.len() + text.encode_utf16().count();
        if edited > 0 {
            shelf.edited.insert(id, edited);
        }
        if let Ok(project) = format::read(&text) {
            shelf.docs.push(Document::from_project(id, project));
        }
    }
    shelf
}

/// Stores `doc` and puts it first, unless it is stored as it is: looking at a file does not change it.
///
/// # Errors
///
/// When the document cannot be written, as when the browser's storage is full.
pub(super) fn save(doc: &Document) -> Result<()> {
    let text = format::write(&doc.project()).map_err(|error| anyhow!("{error}"))?;
    if store::read(&name(doc.id)).is_some_and(|kept| kept == text) {
        return Ok(());
    }
    store::write_checked(&name(doc.id), &text)?;
    let mut entries = order();
    entries.retain(|entry| entry.id != doc.id);
    entries.insert(
        0,
        Entry {
            id: doc.id,
            edited: now(),
        },
    );
    store::write_checked(ORDER, &serde_json::to_string(&entries)?)?;
    #[cfg(target_family = "wasm")]
    keep_storage();
    Ok(())
}

/// Removes the stored document `id` and its place in the order.
///
/// # Errors
///
/// When the order cannot be written back.
pub(super) fn remove(id: u64) -> Result<()> {
    store::remove(&name(id));
    let mut entries = order();
    entries.retain(|entry| entry.id != id);
    store::write_checked(ORDER, &serde_json::to_string(&entries)?)?;
    Ok(())
}

/// Asks the browser not to clear the app's storage when space runs low, so the files stay until the user removes
/// them. Asked once per page; the browser may grant it without asking.
#[cfg(target_family = "wasm")]
fn keep_storage() {
    thread_local! {
        static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if ASKED.with(|asked| asked.replace(true)) {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    // The answer does not change what the app does: unpersisted storage still works, it is only less safe, and the
    // browser offers no way to ask again later that the user would act on.
    window.navigator().storage().persist().ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::DiagramKind;

    #[test]
    fn stored_documents_come_back_the_last_changed_first() {
        let dir = std::env::temp_dir().join(format!("cardinal-phone-files-{}", std::process::id()));
        store::use_test_dir(dir.clone());
        assert_eq!(load().used, 0);
        let mut first = Document::blank(1, DiagramKind::Flowchart, 1);
        let second = Document::blank(2, DiagramKind::MindMap, 1);
        assert!(save(&first).is_ok());
        assert!(save(&second).is_ok());
        assert!(save(&first).is_ok());
        assert_eq!(
            load().docs.first().map(|doc| doc.id),
            Some(2),
            "storing it as it was does not count as a change"
        );
        first.rename("changed".into());
        assert!(save(&first).is_ok());
        assert!(load().edited.contains_key(&1));
        assert!(load().used > 0);
        let loaded: Vec<_> = load()
            .docs
            .iter()
            .map(|doc| (doc.id, doc.diagram.kind))
            .collect();
        assert_eq!(
            loaded,
            vec![(1, DiagramKind::Flowchart), (2, DiagramKind::MindMap)]
        );
        assert!(remove(2).is_ok());
        assert_eq!(
            load().docs.iter().map(|doc| doc.id).collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(load().docs.len(), 1);
        assert!(save(&second).is_ok());
        store::write(ORDER, "not json");
        assert_eq!(load().docs.len(), 2);
        assert_eq!(largest_id(), 2);
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(test)]
mod roundtrip {
    use super::*;

    #[test]
    fn every_template_reads_back_after_it_is_stored() {
        let failed: Vec<String> = crate::templates::Template::ALL
            .iter()
            .filter_map(|template| {
                let doc = Document::new(1, template.build());
                let text = match format::write(&doc.project()) {
                    Ok(text) => text,
                    Err(error) => return Some(format!("{template:?} write: {error}")),
                };
                format::read(&text)
                    .err()
                    .map(|error| format!("{template:?} read: {error}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
