//! Document tabs: reordering by drag, moving a tab to another window and opening dropped files.
//!
//! Windows register in the [`Windows`] global so a tab dropped outside its window can be adopted by whichever other window is under the pointer, or torn off into a new one.
use cardinal_i18n::tr;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    div, point, prelude::*, px, AnyWindowHandle, App, Bounds, Context, EntityId, ExternalPaths,
    FontWeight, Global, IntoElement, MouseUpEvent, Pixels, Point, SharedString, Styled, WeakEntity,
    Window,
};

use super::{Tone, Workspace};
use crate::doc::Document;
use crate::io;
use crate::theme::Tokens;

// Each window numbers its documents from its own base so autosave names (built from the document id) never collide between windows or between processes.
static WINDOW_SEQ: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_family = "wasm"))]
fn process_seed() -> u64 {
    u64::from(std::process::id())
}

#[cfg(target_family = "wasm")]
fn process_seed() -> u64 {
    (js_sys::Math::random() * 1_000_000.0) as u64
}

/// First document id for a new window, built from the process id and a per-process window counter.
pub(crate) fn id_base() -> u64 {
    process_seed() * 1_000_000_000 + WINDOW_SEQ.fetch_add(1, Ordering::Relaxed) * 1_000_000
}

#[derive(Default)]
/// Every open workspace window, used to find a drop target for torn-off tabs.
pub struct Windows(pub Vec<(AnyWindowHandle, WeakEntity<Workspace>)>);

impl Global for Windows {}

/// Adds a window to [`Windows`], dropping entries whose workspace is gone.
pub(crate) fn register(window: &Window, ws: WeakEntity<Workspace>, cx: &mut App) {
    let list = &mut cx.default_global::<Windows>().0;
    list.retain(|(_, w)| w.upgrade().is_some());
    list.push((window.window_handle(), ws));
}

#[derive(Clone)]
/// Payload of a tab drag: the source workspace and the document id.
pub struct TabDrag {
    pub from: EntityId,
    pub doc: u64,
}

/// The floating preview shown while dragging a tab.
pub struct TabGhost {
    tag: &'static str,
    title: SharedString,
    t: Tokens,
}

impl Render for TabGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = &self.t;
        div()
            .h(px(26.0))
            .px(px(10.0))
            .flex()
            .items_center()
            .gap(px(7.0))
            .rounded(px(5.0))
            .bg(t.panel)
            .border_1()
            .border_color(t.accent)
            .shadow_lg()
            .text_color(t.text)
            .font_family(crate::theme::UI_FONT)
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.accent_text)
                    .child(self.tag),
            )
            .child(div().text_size(px(12.5)).child(self.title.clone()))
    }
}

/// Creates the drag preview for a tab.
pub(crate) fn ghost(
    tag: &'static str,
    title: String,
    t: Tokens,
    cx: &mut App,
) -> gpui::Entity<TabGhost> {
    cx.new(|_| TabGhost {
        tag,
        title: title.into(),
        t,
    })
}

impl Workspace {
    /// Moves the dragged document to index `at`; ignored when the drag came from another window.
    pub(crate) fn tab_drop_on(&mut self, drag: &TabDrag, at: usize, cx: &mut Context<Self>) {
        self.tab_drag = None;
        if drag.from != cx.entity_id() {
            return;
        }
        let Some(from) = self.docs.iter().position(|d| d.id == drag.doc) else {
            return;
        };
        let d = self.docs.remove(from);
        let at = at.min(self.docs.len());
        self.docs.insert(at, d);
        self.active = Some(at);
        self.after_switch(cx);
    }

    /// Ends a tab drag. A release outside the window hands the tab to another window under the pointer or tears it off into a new one.
    pub(crate) fn tab_released(
        &mut self,
        ev: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.tab_drag.take() else {
            return;
        };
        let size = window.viewport_size();
        let p = ev.position;
        let zero = px(0.0);
        if p.x >= zero && p.y >= zero && p.x <= size.width && p.y <= size.height {
            return;
        }
        let screen = window.bounds().origin + p;
        self.tear_off(doc, screen, window, cx);
    }

    fn tear_off(
        &mut self,
        doc: u64,
        screen: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(i) = self.docs.iter().position(|d| d.id == doc) else {
            return;
        };
        let me = window.window_handle();
        let others: Vec<(AnyWindowHandle, WeakEntity<Workspace>)> = cx
            .try_global::<Windows>()
            .map(|w| w.0.clone())
            .unwrap_or_default();
        for (h, ws) in others {
            if h == me {
                continue;
            }
            let Some(ws) = ws.upgrade() else { continue };
            let hit = h
                .update(cx, |_, w, _| w.bounds().contains(&screen))
                .unwrap_or(false);
            if !hit {
                continue;
            }
            let d = self.take_doc(i, cx);
            ws.update(cx, |target, cx| target.adopt(d, cx));
            let _ = h.update(cx, |_, w, _| w.activate_window());
            return;
        }
        if self.docs.len() < 2 {
            self.say(tr!("workspace.only_tab"), Tone::Info);
            return;
        }
        let d = self.take_doc(i, cx);
        let size = window.bounds().size;
        let origin = screen - point(px(160.0), px(16.0));
        crate::open_main_window(cx, Vec::new(), vec![d], Some(Bounds { origin, size }));
    }

    fn take_doc(&mut self, i: usize, cx: &mut Context<Self>) -> Document {
        let d = self.docs.remove(i);
        io::clear_autosave(d.id);
        self.active = match self.docs.len() {
            0 => None,
            n => Some(self.active.unwrap_or(0).min(n - 1)),
        };
        self.after_switch(cx);
        d
    }

    /// Takes a document from another window, giving it a fresh id and resetting its autosave state.
    pub(crate) fn adopt(&mut self, mut d: Document, cx: &mut Context<Self>) {
        self.next_id += 1;
        d.id = self.next_id;
        d.autosaved_rev = 0;
        let title = d.title();
        self.add_doc(d, cx);
        self.say(tr!("workspace.tab_moved", title = title), Tone::Ok);
    }

    /// Opens each dropped file.
    pub(crate) fn drop_files(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        for p in paths.paths() {
            self.open_path(p, cx);
        }
    }
}
