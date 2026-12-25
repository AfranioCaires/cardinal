//! The editor as the host page sees it: a single document opened by `load`, saved through `save`, and rendered to
//! images on `request-export`.
//!
//! The preferences live in the host page, whose sandbox leaves the editor without `localStorage`: the host hands them
//! over in `settings` (or in `load`) and the editor reports every change in `settings-changed`.
//!
//! A timer drains what [`crate::web::bridge`] queued and watches the document. The first edit after a save is
//! announced with `dirty`; a save goes out 800 ms after the last edit, or at once when the page loses focus. Only one
//! save is in flight: the next waits for `saved` or `save-rejected`.
use super::*;
use crate::web::bridge::{self, Inbound};
use cardinal_core::bridge::conflict_notices;
use cardinal_core::bridge::{ExportFormat, FromEditor, ToEditor};
use cardinal_core::disk::{decide, Action};
use cardinal_core::format;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::save_sync::{External, SaveSync};
use cardinal_i18n::tr;

use crate::settings::Settings;
use crate::store;
use crate::theme;

use crate::render::export::{png_with, svg_with, ImageOptions};

const TICK: Duration = Duration::from_millis(100);

/// How long the document must stay still before it is saved.
const SAVE_QUIET: Duration = Duration::from_millis(800);

/// How long the preferences must stay still before they go to the host.
const SETTINGS_QUIET: Duration = Duration::from_millis(400);

const SETTINGS_KEY: &str = "settings.json";

const LARGEST_SCALE: f32 = 8.0;

/// Where the preferences stand between the editor and the host.
#[derive(Default)]
struct Prefs {
    /// The host's stored preferences were adopted; the later ones of the session are ignored.
    adopted: bool,
    /// The text in the store at the last tick, to notice a change.
    seen: Option<String>,
    seen_at: Option<Instant>,
    /// The text the host already holds.
    sent: Option<String>,
    /// The page lost focus: changes go out without waiting for the quiet.
    flush: bool,
}

/// State of the embedded editor.
#[derive(Default)]
pub(super) struct Host {
    prefs: Prefs,
    ready_sent: bool,
    /// The save conversation with the host; the payload is the project the save in flight carries.
    sync: SaveSync<Project>,
    /// `doc.rev` last seen, to notice edits.
    seen_rev: u64,
    announced: bool,
    last_edit: Option<Instant>,
    blurred: bool,
}

impl Workspace {
    /// Starts talking to the host page when the app was opened with `?host=1`.
    pub(super) fn start_host(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.host.is_none() {
            return;
        }
        self.recovered = 0;
        bridge::install();
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(TICK).await;
            if this
                .update_in(cx, |this, window, cx| this.host_tick(window, cx))
                .is_err()
            {
                break;
            }
        })
        .detach();
    }

    fn host_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(host) = self.host.as_mut() else {
            return;
        };
        if !host.ready_sent {
            host.ready_sent = true;
            bridge::post(
                &FromEditor::Ready {
                    app: concat!("cardinal ", env!("CARGO_PKG_VERSION")).into(),
                    format: format::SCHEMA_VERSION,
                },
                None,
            );
        }
        for item in bridge::drain() {
            match item {
                Inbound::Message(message, bytes) => self.host_receive(message, bytes, window, cx),
                Inbound::Invalid(reason) => self.host_error("invalid-message", reason),
                Inbound::Blur => {
                    if let Some(host) = self.host.as_mut() {
                        host.blurred = true;
                        host.prefs.flush = true;
                    }
                }
            }
        }
        self.host_watch(cx);
        self.host_watch_settings();
    }

    fn host_error(&self, code: &str, message: String) {
        bridge::post(
            &FromEditor::Error {
                code: code.into(),
                message,
            },
            None,
        );
    }

    fn host_receive(
        &mut self,
        message: ToEditor,
        bytes: Option<Vec<u8>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match message {
            ToEditor::Load {
                rev,
                read_only,
                settings,
            } => {
                if let Some(settings) = settings {
                    self.host_adopt_settings(settings, window, cx);
                }
                match bytes {
                    Some(bytes) => self.host_load(bytes, rev, read_only, cx),
                    None => self.host_error("missing-bytes", "load without bytes".into()),
                }
            }
            ToEditor::Settings { settings } => self.host_adopt_settings(settings, window, cx),
            ToEditor::SetReadonly { value } => {
                if let Some(doc) = self.doc_mut() {
                    doc.read_only = value;
                }
                cx.notify();
            }
            ToEditor::RequestExport {
                id,
                format,
                diagram,
                scale,
            } => self.host_export(id, format, diagram, scale),
            ToEditor::Saved { rev } => self.host_saved(rev),
            ToEditor::SaveRejected { current_rev } => {
                if let Some(host) = self.host.as_mut() {
                    host.sync.save_rejected(&current_rev);
                }
            }
            ToEditor::ExternalChange { rev } => match bytes {
                Some(bytes) => self.host_external_change(bytes, rev, cx),
                None => self.host_error("missing-bytes", "external-change without bytes".into()),
            },
        }
    }

    /// Replaces every open document with the one in `bytes`, which becomes the merge base at `rev`.
    fn host_load(&mut self, bytes: Vec<u8>, rev: String, read_only: bool, cx: &mut Context<Self>) {
        let opened = io::open_bytes(bytes, "diagram.cardinal", None, &mut self.next_id);
        let mut doc = match opened {
            Ok(docs) => match docs.into_iter().next() {
                Some(doc) => doc,
                None => return self.host_error("load-failed", "no diagram in the file".into()),
            },
            Err(error) => return self.host_error("load-failed", format!("{error:#}")),
        };
        doc.read_only = read_only;
        let abandons_save = self.host.as_ref().is_some_and(|h| h.sync.abandons_save());
        if abandons_save || self.doc().is_some_and(|d| d.dirty) {
            self.host_error(
                "edits-discarded",
                "load replaced a document with unsaved edits".into(),
            );
        }
        self.docs.clear();
        self.homes.clear();
        self.home = None;
        self.active = None;
        self.add_doc(doc, cx);
        self.status = None;
        if let Some(host) = self.host.as_mut() {
            *host = Host {
                ready_sent: true,
                sync: SaveSync::new(rev),
                prefs: std::mem::take(&mut host.prefs),
                ..Host::default()
            };
        }
        cx.notify();
    }

    /// Applies the file's new content: a clean document is replaced, an edited one is merged with the user's side
    /// winning every conflict, and the host is told what was settled that way.
    fn host_external_change(&mut self, bytes: Vec<u8>, rev: String, cx: &mut Context<Self>) {
        let project = match std::str::from_utf8(&bytes)
            .map_err(|error| error.to_string())
            .and_then(|text| format::read(text).map_err(|error| error.to_string()))
        {
            Ok(project) => project,
            Err(error) => return self.host_error("load-failed", error),
        };
        let echo = self
            .host
            .as_mut()
            .is_some_and(|host| host.sync.external_change(rev) == External::Ignore);
        if echo {
            return;
        }
        let Some(doc) = self.doc_mut() else { return };
        let notices = match decide(true, true, doc.dirty) {
            Action::Merge => {
                if let Err(error) = doc.merge_disk(tr!("workspace.merge_step"), project) {
                    if let Some(host) = self.host.as_mut() {
                        host.sync.external_change_failed();
                    }
                    return self.host_error("merge-failed", error.to_string());
                }
                doc.conflicts.take().map(|c| conflict_notices(&c.places))
            }
            _ => {
                doc.reload(tr!("workspace.reload_step"), project);
                None
            }
        };
        if let Some(conflicts) = notices.filter(|c| !c.is_empty()) {
            bridge::post(&FromEditor::MergeNotice { conflicts }, None);
        }
        cx.notify();
    }

    /// Announces edits, and sends the save when the document has been still long enough or the page lost focus.
    fn host_watch(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let (rev, dirty, read_only) = (doc.rev, doc.dirty, doc.read_only);
        let Some(host) = self.host.as_mut() else {
            return;
        };
        if rev != host.seen_rev {
            host.seen_rev = rev;
            host.last_edit = Some(Instant::now());
        }
        if !dirty {
            host.announced = false;
            host.blurred = false;
            return;
        }
        if read_only {
            return self.host_discard_edits(cx);
        }
        if !host.announced {
            host.announced = true;
            bridge::post(&FromEditor::Dirty, None);
        }
        let quiet = host.last_edit.is_some_and(|at| at.elapsed() >= SAVE_QUIET);
        if host.sync.may_send(quiet || host.blurred) {
            host.blurred = false;
            self.host_save();
        }
    }

    /// Takes the host's stored preferences as the editor's own: language, theme and the rest apply at once, and the
    /// first-run setup opens when they say it never ran. Only the first set of a session counts, so a later one cannot
    /// undo what the user changed since.
    fn host_adopt_settings(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(host) = self.host.as_mut() else {
            return;
        };
        if host.prefs.adopted {
            return;
        }
        host.prefs = Prefs {
            adopted: true,
            seen: Some(text.clone()),
            sent: Some(text.clone()),
            ..Prefs::default()
        };
        store::write(SETTINGS_KEY, &text);
        let side_hidden = self.settings.side_hidden;
        self.settings = Settings::load();
        self.settings.side_hidden = side_hidden;
        if let Some(error) = self
            .settings
            .open_space(cardinal_i18n::tr!("workspace.space_default_name"))
        {
            self.say(error.to_string(), crate::workspace::Tone::Error);
        }
        crate::ui::set_language(
            self.settings
                .language
                .as_deref()
                .unwrap_or_else(|| cardinal_i18n::system_language()),
        );
        let appearance = crate::themes::Appearance::from_settings(&self.settings);
        let tokens = appearance.resolve_with(
            crate::workspace::os_dark(window),
            &self.settings.accessibility,
        );
        theme::apply(&tokens, &self.settings.accessibility, cx);
        self.theme = crate::workspace::Theme { appearance, tokens };
        if !self.settings.onboarded {
            self.open_onboarding(window, cx);
        }
        cx.notify();
    }

    /// Sends the preferences to the host once they have been still for a moment, or at once when the page loses focus.
    fn host_watch_settings(&mut self) {
        let current = store::read(SETTINGS_KEY);
        let Some(host) = self.host.as_mut() else {
            return;
        };
        let prefs = &mut host.prefs;
        // Before the host's copy arrives the store only holds defaults, which must not replace it.
        if !prefs.adopted {
            return;
        }
        if current != prefs.seen {
            prefs.seen = current;
            prefs.seen_at = Some(Instant::now());
        }
        let Some(text) = prefs
            .seen
            .clone()
            .filter(|text| prefs.sent.as_ref() != Some(text))
        else {
            prefs.flush = false;
            return;
        };
        let quiet = prefs
            .seen_at
            .is_some_and(|at| at.elapsed() >= SETTINGS_QUIET);
        if quiet || prefs.flush {
            prefs.flush = false;
            prefs.sent = Some(text.clone());
            bridge::post(&FromEditor::SettingsChanged { settings: text }, None);
        }
    }

    /// Puts the file's content back after an edit slipped past the read-only gate of the document.
    fn host_discard_edits(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            let base = doc.base().clone();
            doc.reload(tr!("workspace.reload_step"), base);
            doc.dirty = false;
        }
        cx.notify();
    }

    fn host_save(&mut self) {
        let Some(doc) = self.doc() else { return };
        let (project, doc_rev) = (doc.project(), doc.rev);
        let text = match format::write(&project) {
            Ok(text) => text,
            Err(error) => return self.host_error("save-failed", error.to_string()),
        };
        let Some(host) = self.host.as_mut() else {
            return;
        };
        let base_rev = host.sync.base_rev().to_owned();
        host.sync.sent(doc_rev, project);
        bridge::post(&FromEditor::Save { base_rev }, Some(text.into_bytes()));
    }

    fn host_saved(&mut self, rev: String) {
        let Some(saved) = self.host.as_mut().and_then(|h| h.sync.saved(rev)) else {
            return;
        };
        if let Some(doc) = self.doc_mut() {
            doc.set_base(saved.payload);
            if doc.rev == saved.doc_rev {
                doc.dirty = false;
            }
        }
    }

    fn host_export(
        &mut self,
        id: String,
        format: ExportFormat,
        model: Option<String>,
        scale: Option<f32>,
    ) {
        let rendered = self
            .doc()
            .ok_or_else(|| "no document".to_string())
            .and_then(|doc| {
                let project = doc.project();
                let diagram = match model {
                    Some(model) => project
                        .model(&ModelId(model.clone()))
                        .map(|m| m.diagram.clone())
                        .ok_or(format!("no model {model}"))?,
                    None => doc.diagram.clone(),
                };
                let options = ImageOptions::default();
                match format {
                    ExportFormat::Svg => Ok(svg_with(&diagram, &options).into_bytes()),
                    ExportFormat::Png => {
                        let scale = scale.unwrap_or(1.0).clamp(0.1, LARGEST_SCALE);
                        png_with(&diagram, &options, scale).map_err(|error| format!("{error:#}"))
                    }
                }
            });
        let (error, bytes) = match rendered {
            Ok(bytes) => (None, Some(bytes)),
            Err(error) => (Some(error), None),
        };
        bridge::post(&FromEditor::ExportResult { id, format, error }, bytes);
    }
}
