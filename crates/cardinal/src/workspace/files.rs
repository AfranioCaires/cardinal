//! Document lifecycle: creating, opening, saving, closing, autosaving and recovering.
//!
//! Closing a modified document asks to save through a [`crate::panels::confirm::Confirm`]. Autosave writes dirty documents at the interval set in the settings and on quit, keyed by document id; a clean close deletes the autosave.
//! On the web build there is no file system, so open takes bytes and save downloads.
use super::*;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;
use web_time::Instant;

use cardinal_core::DiagramKind;
use gpui::{Context, Window};

use crate::doc::Document;
use crate::io::{self};
use crate::tools::Tool;

pub(crate) mod dialogs;
mod export;

impl Workspace {
    /// Adds `doc` as the active tab: in place of the start tab shown, or after the last tab.
    pub fn add_doc(&mut self, doc: Document, cx: &mut Context<Self>) {
        let at = self.take_shown_home().unwrap_or(self.docs.len());
        self.docs.insert(at, doc);
        self.activate(Some(at), cx);
    }

    /// Gives a new document the workspace's preferences for projects: the SQL dialect.
    pub(crate) fn seed_defaults(&self, doc: &mut Document) {
        if let Some(dialect) = &self.settings.sql_dialect {
            doc.seed_setting(crate::panels::sql::DIALECT_KEY, dialect);
        }
    }

    /// A document id no open document has.
    pub fn new_doc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Makes document `i` the active one, or none, and resets the per-document UI state.
    pub fn activate(&mut self, i: Option<usize>, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        if self.active != i {
            self.status = None;
        }
        self.active = i;
        self.after_switch(cx);
    }

    /// Resets per-document UI state (tool, gesture, review) after the active document or model changes.
    pub fn after_switch(&mut self, cx: &mut Context<Self>) {
        // Opening, creating or picking a document leaves the start tab and the gallery.
        self.home = None;
        self.gallery_open = false;
        self.close_peek(cx);
        self.commit_text(cx);
        self.paper_commit(cx);
        self.slides_commit(cx);
        self.sprout_menu = None;
        self.format_pop = None;
        self.export_dialog = None;
        self.port_owner = None;
        self.pins.open = None;
        self.tool = Tool::Select;
        self.clear_drag_state();
        self.review = None;
        self.compare = None;
        self.focus_canvas_pending = true;
        self.inspector.invalidate();
        self.paper_release_hidden(cx);
        cx.defer(crate::render::picture::release_unused);
        self.paper.scroll.set_offset(gpui::Point::default());
        #[cfg(not(target_family = "wasm"))]
        self.react_to_stale(false, cx);
        cx.notify();
    }

    /// Opens a blank diagram of `kind`, numbered after the existing ones of that kind.
    pub fn new_doc(&mut self, kind: DiagramKind, cx: &mut Context<Self>) {
        self.open_blank(kind, cx);
        self.say(
            crate::workspace::said!(tr!(
                "workspace.new_diagram",
                kind = kind.label().to_lowercase()
            )),
            Tone::Info,
        );
    }

    /// Opens a blank diagram of `kind` with no message, so the empty canvas is the whole arrival.
    pub fn open_blank(&mut self, kind: DiagramKind, cx: &mut Context<Self>) {
        let number = self.docs.iter().filter(|d| d.diagram.kind == kind).count() + 1;
        let mut doc = Document::blank(self.new_doc_id(), kind, number);
        self.seed_defaults(&mut doc);
        self.add_doc(doc, cx);
    }

    /// Opens a new document holding a copy of starter `template`, fitted to the view.
    pub fn new_from_template(
        &mut self,
        template: crate::templates::Template,
        cx: &mut Context<Self>,
    ) {
        self.open_template(template, cx);
        self.say(
            crate::workspace::said!(tr!("workspace.new_from_template", name = template.label())),
            Tone::Info,
        );
    }

    /// Opens a new document holding a copy of `template`, without a message.
    pub(crate) fn open_template(
        &mut self,
        template: crate::templates::Template,
        cx: &mut Context<Self>,
    ) {
        let id = self.new_doc_id();
        let mut doc = Document::new(id, template.build());
        self.seed_defaults(&mut doc);
        self.add_doc(doc, cx);
    }

    #[cfg(not(target_family = "wasm"))]
    /// Opens a file, or activates its tab if it is already open; failed paths are dropped from the recent list.
    pub fn open_path(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        if let Some(i) = self
            .docs
            .iter()
            .position(|d| d.path.as_deref() == Some(path) || d.source.as_deref() == Some(path))
        {
            self.activate(Some(i), cx);
            return;
        }
        let file = path
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();
        if let Some(kind) = crate::workspace::imports::kind_of(&file) {
            match std::fs::read(path) {
                Ok(bytes) => {
                    let before = self.docs.len();
                    self.reading(path.to_path_buf(), cx, |this, cx| {
                        this.import_bytes(kind, &file, bytes, cx)
                    });
                    // Remembered so opening the same file again goes back to its tab, as `io::open` does.
                    for doc in self.docs.iter_mut().skip(before) {
                        doc.source.get_or_insert_with(|| path.to_path_buf());
                    }
                }
                Err(error) => {
                    self.fail(
                        crate::workspace::said!(tr!(
                            "workspace.read_failed",
                            name = file,
                            error = error
                        )),
                        Some(path.to_path_buf()),
                    );
                    cx.notify();
                }
            }
            return;
        }
        // `.uml` holds XMI or Visual Studio models, but some projects keep Mermaid text in it.
        if file.to_ascii_lowercase().ends_with(".uml") {
            if let Ok(bytes) = std::fs::read(path) {
                if crate::workspace::imports::is_mermaid(&bytes) {
                    self.reading(path.to_path_buf(), cx, |this, cx| {
                        this.import_bytes(
                            crate::workspace::imports::ImportKind::Mermaid,
                            &file,
                            bytes,
                            cx,
                        )
                    });
                    return;
                }
            }
        }
        if self.refuse_unsupported_file(&file, || std::fs::read(path).unwrap_or_default(), cx) {
            return;
        }
        let res = io::open(path, &mut self.next_id);
        self.add_opened(res, Some(path), &file, cx);
    }

    #[cfg(target_family = "wasm")]
    pub fn open_path(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let path = path.display().to_string();
        self.say(
            crate::workspace::said!(tr!("workspace.open_via_button", path = path)),
            Tone::Info,
        );
        cx.notify();
    }

    #[cfg(target_family = "wasm")]
    /// Opens a file that arrived as bytes, such as an upload in the browser.
    pub fn open_bytes(&mut self, bytes: Vec<u8>, file: &str, cx: &mut Context<Self>) {
        if let Some(kind) = crate::workspace::imports::kind_of(file) {
            self.import_bytes(kind, file, bytes, cx);
            return;
        }
        if self.refuse_unsupported_file(file, || bytes.clone(), cx) {
            return;
        }
        let res = io::open_bytes(bytes, file, None, &mut self.next_id);
        self.add_opened(res, None, file, cx);
    }

    pub(crate) fn add_opened(
        &mut self,
        res: anyhow::Result<Vec<Document>>,
        path: Option<&std::path::Path>,
        file: &str,
        cx: &mut Context<Self>,
    ) {
        match res {
            Ok(docs) if docs.is_empty() => {
                self.say(tr!("files.nothing_recoverable").to_string(), Tone::Error);
            }
            Ok(docs) => {
                let count = docs.len();
                let first = docs.first().map(|d| (d.imported.clone(), d.diagram.kind));
                for doc in docs {
                    self.docs.push(doc);
                }
                self.activate(Some(self.docs.len() - count), cx);
                if let Some((imported, kind)) = first {
                    if let Some(path) = path {
                        self.settings.push_recent(path, imported.is_some(), kind);
                    }
                    match imported {
                        Some(imported) if !imported.warnings.is_empty() => {
                            let (label, count) = (imported.label, imported.warnings.len());
                            self.say(
                                crate::workspace::said!(tr_n!(
                                    "workspace.imported_with_warnings",
                                    count
                                )
                                .replace("{label}", &label)),
                                Tone::Info,
                            )
                        }
                        Some(imported) => self.say(
                            crate::workspace::said!(tr!(
                                "workspace.imported",
                                label = imported.label
                            )),
                            Tone::Ok,
                        ),
                        None => {
                            self.say(crate::workspace::said!(tr!("workspace.opened")), Tone::Ok)
                        }
                    }
                }
            }
            Err(error) => {
                if let Some(path) = path {
                    self.settings.recent.retain(|r| r.path != path);
                    self.settings.save();
                }
                let (file, error) = (file.to_string(), format!("{error:#}"));
                self.fail(
                    crate::workspace::said!(tr!(
                        "workspace.open_failed",
                        file = file,
                        error = error
                    )),
                    path.map(std::path::Path::to_path_buf),
                );
                cx.notify();
            }
        }
    }

    /// Saves the active document, asking for a path when it has none or `as_new` is set.
    pub fn save(&mut self, as_new: bool, cx: &mut Context<Self>) {
        self.save_then(as_new, cx, |_, _| {});
    }

    /// Like [`Workspace::save`], and runs `after` only once the file was actually written and the document has not
    /// been edited since.
    pub fn save_then(
        &mut self,
        as_new: bool,
        cx: &mut Context<Self>,
        after: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let Some(i) = self.active else { return };
        let id = self.docs[i].id;
        if let (Some(path), false) = (self.docs[i].path.clone(), as_new) {
            self.write_doc(id, path, Box::new(after), cx);
            return;
        }
        let sug = io::suggested_path(&self.docs[i]);
        let ext = cardinal_core::format::EXTENSION;
        self.ask_save_path(
            tr!("workspace.save_title"),
            "Cardinal",
            &[ext],
            sug,
            cx,
            move |this, path, cx| {
                let path = if path.extension().is_none() {
                    path.with_extension(ext)
                } else {
                    path
                };
                this.write_doc(id, path, Box::new(after), cx);
            },
        );
    }

    /// Writes document `id` to `path` off the UI thread and reports the outcome; `after` runs once it worked.
    #[cfg(not(target_family = "wasm"))]
    fn write_doc(
        &mut self,
        id: u64,
        path: std::path::PathBuf,
        after: saving::After,
        cx: &mut Context<Self>,
    ) {
        self.save_to(id, path, Some(after), cx);
    }

    /// Writes document `id` to `path`, which on the web is a download, and reports the outcome.
    #[cfg(target_family = "wasm")]
    fn write_doc(
        &mut self,
        id: u64,
        path: std::path::PathBuf,
        after: Box<dyn FnOnce(&mut Self, &mut Context<Self>)>,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) else {
            return;
        };
        let kind = doc.diagram.kind;
        match io::save(doc, &path) {
            Ok(()) => {
                let left_out = doc.format.as_deref().and_then(|format| {
                    crate::formats::left_out_message(format, &doc.project(), &path)
                });
                self.settings.push_recent(&path, false, kind);
                match left_out {
                    Some(message) => self.say(message, Tone::Info),
                    None => self.say(
                        crate::workspace::said!(tr!("workspace.downloaded", path = path.display())),
                        Tone::Ok,
                    ),
                }
                after(self, cx);
            }
            Err(error) => {
                let error = format!("{error:#}");
                self.fail(
                    crate::workspace::said!(tr!("workspace.save_failed", error = error)),
                    None,
                );
            }
        }
        cx.notify();
    }

    /// Closes tab `i`, asking first when it has unsaved changes.
    pub fn close_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i >= self.docs.len() {
            return;
        }
        if self.docs[i].dirty {
            let name = self.docs[i].title();
            let id = self.docs[i].id;
            // A document that never had a file has no "changes" to speak of: it is saved for the first time.
            let (title, detail) = if self.docs[i].path.is_some() {
                (
                    tr!("workspace.save_changes_title", name = name),
                    tr!("workspace.save_changes_detail"),
                )
            } else {
                (
                    tr!("workspace.save_new_title", name = name),
                    tr!("workspace.save_new_detail"),
                )
            };
            let dialog = crate::panels::confirm::Confirm::new(
                title,
                detail,
                vec![
                    (tr!("workspace.dont_save"), crate::ui::Kind::Danger),
                    (tr!("workspace.cancel"), crate::ui::Kind::Quiet),
                    (tr!("workspace.save"), crate::ui::Kind::Primary),
                ],
                1,
                move |this, choice, _, cx| {
                    let Some(j) = this.docs.iter().position(|d| d.id == id) else {
                        return;
                    };
                    match choice {
                        0 => this.force_close(j, cx),
                        1 => this.close_queue.clear(),
                        2 => {
                            this.active = Some(j);
                            this.save_then(false, cx, move |this, cx| {
                                if let Some(j) = this.docs.iter().position(|d| d.id == id) {
                                    this.force_close(j, cx);
                                }
                            });
                        }
                        _ => {}
                    }
                },
            );
            self.ask(dialog, window, cx);
            return;
        }
        self.force_close(i, cx);
    }

    /// Closes the projects `close` picks: those without unsaved changes at once, then the others one by one, each
    /// asking first. Cancelling a question keeps the rest open.
    pub fn close_tabs(
        &mut self,
        close: impl Fn(&crate::doc::Document) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picked: Vec<(u64, bool)> = self
            .docs
            .iter()
            .filter(|doc| close(doc))
            .map(|doc| (doc.id, doc.dirty))
            .collect();
        for (id, _) in picked.iter().filter(|(_, dirty)| !dirty) {
            if let Some(i) = self.docs.iter().position(|doc| doc.id == *id) {
                self.force_close(i, cx);
            }
        }
        self.close_queue = picked
            .into_iter()
            .filter(|(_, dirty)| *dirty)
            .map(|(id, _)| id)
            .rev()
            .collect();
        self.close_queued(window, cx);
    }

    /// Closes the next queued projects until one asks about its unsaved changes.
    pub(crate) fn close_queued(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while !self.any_modal_open() {
            let Some(id) = self.close_queue.pop() else {
                return;
            };
            if let Some(i) = self.docs.iter().position(|doc| doc.id == id) {
                self.close_tab(i, window, cx);
            }
        }
    }

    /// Closes tab `i` without asking and deletes its autosave.
    pub(crate) fn force_close(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.docs.len() {
            return;
        }
        let doc = self.docs.remove(i);
        self.doc_removed(i);
        io::clear_autosave(doc.id);
        self.activate(
            if self.docs.is_empty() {
                None
            } else {
                Some(self.active.unwrap_or(0).min(self.docs.len() - 1))
            },
            cx,
        );
    }

    /// Autosaves every document modified since its last autosave.
    pub fn autosave_tick(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_family = "wasm"))]
        let any = self.autosave_in_background(cx);
        #[cfg(target_family = "wasm")]
        let any = {
            let mut any = false;
            for doc in &mut self.docs {
                if doc.dirty && doc.rev != doc.autosaved_rev {
                    io::autosave(doc);
                    doc.autosaved_rev = doc.rev;
                    any = true;
                }
            }
            any
        };
        if any {
            self.last_autosave = Some(Instant::now());
            cx.notify();
        }
    }

    /// Keeps the panic hook's copy of the open documents current. Skipped mid-gesture, where copying a big project
    /// would stall the drag.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn snapshot_for_crash(&self) {
        if !matches!(self.drag, Drag::None) {
            return;
        }
        for doc in &self.docs {
            crate::crash::snapshot(doc);
        }
    }

    /// Autosaves dirty documents and clears the autosaves of clean ones.
    pub(crate) fn on_quit(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        self.settle_saves();
        // A failed write leaves the document dirty, so the recovery copy below still keeps the edits.
        #[cfg(not(target_family = "wasm"))]
        let _ = self.write_back_docs(true);
        for doc in &self.docs {
            if doc.dirty {
                io::autosave(doc);
            } else {
                io::clear_autosave(doc.id);
            }
        }
    }

    /// Opens every autosaved document left by a previous session.
    pub fn recover(&mut self, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        let docs = io::recover(&mut self.next_id);
        let count = docs.len();
        for doc in docs {
            self.docs.push(doc);
        }
        self.recovered = 0;
        if count > 0 {
            self.active = Some(self.docs.len() - count);
            self.say(
                crate::workspace::said!(tr_n!("workspace.recovered", count)),
                Tone::Ok,
            );
        }
        self.after_switch(cx);
    }
}
