//! The phone's files. Every document lives in the app's own storage, the browser's on the web, and is saved each
//! time it changes: there is no file to pick and no "save" to forget.

use anyhow::{anyhow, Result};
use cardinal_core::format;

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

/// The ids of the stored documents, the last changed first. When the order cannot be read, the files that are there
/// still count, after the ones it names.
fn order() -> Vec<u64> {
    let mut ids: Vec<u64> = store::read(ORDER)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut rest: Vec<u64> = stored()
        .into_iter()
        .filter(|id| !ids.contains(id))
        .collect();
    rest.sort_unstable_by(|a, b| b.cmp(a));
    ids.extend(rest);
    ids
}

/// The largest id a stored file has, so a new document never takes the name of one, even one that cannot be read.
pub(super) fn largest_id() -> u64 {
    stored().into_iter().max().unwrap_or(0)
}

/// The stored documents, the last changed first. One that cannot be read is left out, and its file kept.
pub(super) fn load() -> Vec<Document> {
    order()
        .into_iter()
        .filter_map(|id| {
            let project = format::read(&store::read(&name(id))?).ok()?;
            Some(Document::from_project(id, project))
        })
        .collect()
}

/// Stores `doc` and puts it first.
///
/// # Errors
///
/// When the document cannot be written, as when the browser's storage is full.
pub(super) fn save(doc: &Document) -> Result<()> {
    let text = format::write(&doc.project()).map_err(|error| anyhow!("{error}"))?;
    store::write_checked(&name(doc.id), &text)?;
    let mut ids = order();
    ids.retain(|id| *id != doc.id);
    ids.insert(0, doc.id);
    store::write_checked(ORDER, &serde_json::to_string(&ids)?)?;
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
    let mut ids = order();
    ids.retain(|kept| *kept != id);
    store::write_checked(ORDER, &serde_json::to_string(&ids)?)?;
    Ok(())
}

/// The space the stored files take, in bytes as the browser counts them: two per character of text.
pub(super) fn used_bytes() -> usize {
    store::list("phone")
        .iter()
        .filter_map(|key| store::read(key))
        .map(|text| text.encode_utf16().count() * 2)
        .sum()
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
        let first = Document::blank(1, DiagramKind::Flowchart, 1);
        let second = Document::blank(2, DiagramKind::MindMap, 1);
        assert!(save(&first).is_ok());
        assert!(save(&second).is_ok());
        assert!(save(&first).is_ok());
        let loaded: Vec<_> = load()
            .iter()
            .map(|doc| (doc.id, doc.diagram.kind))
            .collect();
        assert_eq!(
            loaded,
            vec![(1, DiagramKind::Flowchart), (2, DiagramKind::MindMap)]
        );
        assert!(remove(2).is_ok());
        assert_eq!(load().iter().map(|doc| doc.id).collect::<Vec<_>>(), vec![1]);
        assert!(save(&second).is_ok());
        store::write(ORDER, "not json");
        assert_eq!(load().len(), 2);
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
