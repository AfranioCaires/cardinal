//! Document tabs: reordering by drag, moving a tab to another window and opening dropped files.
//!
//! Windows register in the [`Windows`] global so a tab dropped outside its window can be adopted by whichever other window is under the pointer, or torn off into a new one.
use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_i18n::tr;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    div, prelude::*, px, AnyWindowHandle, App, Bounds, Context, EntityId, ExternalPaths,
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
    tokens: Tokens,
}

impl Render for TabGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tokens = &self.tokens;
        div()
            .h(ui::height(ui::Control::Tab))
            .px(px(inset::CONTROL))
            .flex()
            .items_center()
            .gap(px(space::INSIDE))
            .rounded(ui::radius(ui::Component::ListRow))
            .bg(tokens.panel)
            .border_1()
            .border_color(tokens.accent)
            .shadow(ui::shadow(tokens, ui::Elevation::Floating))
            .text_color(tokens.text)
            .font_family(crate::theme::UI_FONT)
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Chip))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.accent_text)
                    .child(self.tag),
            )
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child(self.title.clone()),
            )
    }
}

/// Creates the drag preview for a tab.
pub(crate) fn ghost(
    tag: &'static str,
    title: String,
    tokens: Tokens,
    cx: &mut App,
) -> gpui::Entity<TabGhost> {
    cx.new(|_| TabGhost {
        tag,
        title: title.into(),
        tokens,
    })
}

/// Height from the top of the window below which a dragged tab leaves its window; above it the tab only reorders.
const TEAR_OFF_Y: f32 = 80.0;

/// Where the pointer lands on a torn-off window, measured from its top-left corner: over its first tab.
const GRIP: Point<Pixels> = Point {
    x: px(160.0),
    y: px(16.0),
};

/// An invisible element that follows the pointer for the whole window while a tab is dragged.
///
/// Element listeners only hear the pointer over their own bounds; these listen to the window, so a tab dragged past
/// the edge still tears off and a release anywhere ends the drag.
pub(crate) fn drag_watcher(ws: WeakEntity<Workspace>) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let w = ws.clone();
            window.on_mouse_event(move |ev: &gpui::MouseMoveEvent, phase, window, cx| {
                if phase == gpui::DispatchPhase::Bubble {
                    if let Some(w) = w.upgrade() {
                        w.update(cx, |this, cx| this.tab_dragged(ev.position, window, cx));
                    }
                }
            });
            let w = ws;
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, cx| {
                if phase == gpui::DispatchPhase::Capture {
                    if let Some(w) = w.upgrade() {
                        w.update(cx, |this, cx| this.tab_released(ev, window, cx));
                    }
                }
            });
        },
    )
    .absolute()
    .size_0()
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
        let doc = self.docs.remove(from);
        let at = at.min(self.docs.len());
        self.docs.insert(at, doc);
        self.activate(Some(at), cx);
    }

    /// Tears the dragged tab off as soon as the pointer leaves the tab strip, as browsers do.
    ///
    /// The tab becomes a new window under the pointer, and the system then moves that window until the button is
    /// released. The only tab of a window moves the window itself instead. Either way, a window released over another
    /// window's tab strip joins it.
    pub(crate) fn tab_dragged(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.tab_drag else {
            return;
        };
        let size = window.viewport_size();
        let past = point.y > px(TEAR_OFF_Y)
            || point.y < px(0.0)
            || point.x < px(0.0)
            || point.x > size.width;
        if !past {
            return;
        }
        self.tab_drag = None;
        cx.stop_active_drag(window);
        if self.docs.len() < 2 {
            if super::window_move::follow_pointer(window) {
                super::merge::watch(window.window_handle(), point, cx);
            }
            return;
        }
        let Some(i) = self.docs.iter().position(|d| d.id == doc) else {
            return;
        };
        let doc = self.take_doc(i, cx);
        let origin = window.bounds().origin + point - GRIP;
        let bounds = Bounds {
            origin,
            size: window.bounds().size,
        };
        let handle = match crate::open_main_window(cx, Vec::new(), vec![doc], Some(bounds)) {
            Ok(handle) => handle,
            Err(error) => {
                self.say(error.to_string(), Tone::Error);
                return;
            }
        };
        let moving = handle
            .update(cx, |_, w, _| super::window_move::follow_pointer(w))
            .unwrap_or(false);
        if moving {
            super::merge::watch(handle, GRIP, cx);
        }
    }

    /// Ends a tab drag. A release well below the tab strip or outside the window hands the tab to another window under
    /// the pointer or tears it off into a new one, as browsers do.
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
        let point = ev.position;
        let zero = px(0.0);
        let inside =
            point.x >= zero && point.y >= zero && point.x <= size.width && point.y <= size.height;
        if inside && point.y < px(TEAR_OFF_Y) {
            return;
        }
        let screen = window.bounds().origin + point;
        self.tear_off(doc, screen, inside, window, cx);
    }

    fn tear_off(
        &mut self,
        doc: u64,
        screen: Point<Pixels>,
        inside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(i) = self.docs.iter().position(|d| d.id == doc) else {
            return;
        };
        // A release over this window is a tear-off, never a move to a window hidden behind it.
        let others = if inside {
            Vec::new()
        } else {
            self.other_windows(window, cx)
        };
        for (h, ws) in others {
            let Some(ws) = ws.upgrade() else { continue };
            let hit = h
                .update(cx, |_, w, _| w.bounds().contains(&screen))
                .unwrap_or(false);
            if !hit {
                continue;
            }
            let doc = self.take_doc(i, cx);
            ws.update(cx, |target, cx| target.adopt(doc, cx));
            // A window that closed meanwhile has nothing to bring forward.
            h.update(cx, |_, w, _| w.activate_window()).ok();
            return;
        }
        if self.docs.len() < 2 {
            if !inside {
                self.say(
                    crate::workspace::said!(tr!("workspace.only_tab")),
                    Tone::Info,
                );
            }
            return;
        }
        let doc = self.take_doc(i, cx);
        let size = window.bounds().size;
        if let Err(error) = crate::open_main_window(
            cx,
            Vec::new(),
            vec![doc],
            Some(Bounds {
                origin: screen - GRIP,
                size,
            }),
        ) {
            self.say(error.to_string(), Tone::Error);
        }
    }

    /// Every other open workspace window.
    fn other_windows(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<(AnyWindowHandle, WeakEntity<Workspace>)> {
        let me = window.window_handle();
        cx.try_global::<Windows>()
            .map(|w| w.0.iter().filter(|(h, _)| *h != me).cloned().collect())
            .unwrap_or_default()
    }

    fn take_doc(&mut self, i: usize, cx: &mut Context<Self>) -> Document {
        let doc = self.docs.remove(i);
        io::clear_autosave(doc.id);
        self.activate(
            match self.docs.len() {
                0 => None,
                n => Some(self.active.unwrap_or(0).min(n - 1)),
            },
            cx,
        );
        doc
    }

    /// Takes a document from another window, giving it a fresh id and resetting its autosave state.
    pub(crate) fn adopt(&mut self, mut doc: Document, cx: &mut Context<Self>) {
        let id = self.new_doc_id();
        doc.id = id;
        doc.autosaved_rev = 0;
        let title = doc.title();
        self.add_doc(doc, cx);
        self.say(
            crate::workspace::said!(tr!("workspace.tab_moved", title = title)),
            Tone::Ok,
        );
    }

    /// Opens each dropped file, except images that hold no diagram, which are placed around `at` or the middle of
    /// the canvas.
    pub(crate) fn drop_files(
        &mut self,
        paths: &ExternalPaths,
        at: Option<cardinal_core::Point>,
        cx: &mut Context<Self>,
    ) {
        let mut pictures = Vec::new();
        for path in paths.paths() {
            // A picture that cannot be read falls through to `open_path`, which reports the failure.
            let bytes = crate::workspace::editing::is_picture_path(path)
                .then(|| std::fs::read(path).ok())
                .flatten()
                .filter(|b| crate::render::embed::extract(b).is_none());
            match bytes {
                Some(bytes) => pictures.push((path.to_string_lossy().to_string(), bytes)),
                None => self.open_path(path, cx),
            }
        }
        if !pictures.is_empty() {
            self.insert_pictures(pictures, at, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TabDrag;
    use crate::commands::Cmd;
    use crate::shell::modal::tests::{settle, window};
    use cardinal_core::DiagramKind;

    fn open_three(
        cx: &mut gpui::VisualTestContext,
        workspace: &gpui::Entity<crate::workspace::Workspace>,
    ) -> Vec<u64> {
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                for _ in 0..3 {
                    this.run_cmd(Cmd::New(DiagramKind::Flowchart), window, cx);
                }
            })
        });
        settle(cx);
        workspace.read_with(cx, |this, _| this.docs.iter().map(|d| d.id).collect())
    }

    #[gpui::test]
    fn dropping_a_tab_on_another_moves_it_there_and_activates_it(cx: &mut gpui::TestAppContext) {
        let (cx, workspace) = window(cx);
        let ids = open_three(cx, &workspace);
        let me = workspace.entity_id();
        workspace.update(cx, |this, cx| {
            this.tab_drop_on(
                &TabDrag {
                    from: me,
                    doc: ids[2],
                },
                0,
                cx,
            )
        });
        let (order, active) = workspace.read_with(cx, |this, _| {
            (
                this.docs.iter().map(|d| d.id).collect::<Vec<_>>(),
                this.active,
            )
        });
        assert_eq!(order, vec![ids[2], ids[0], ids[1]]);
        assert_eq!(active, Some(0));
    }

    #[gpui::test]
    fn a_tab_dragged_from_another_window_does_not_reorder_this_one(cx: &mut gpui::TestAppContext) {
        let (cx, workspace) = window(cx);
        let ids = open_three(cx, &workspace);
        workspace.update(cx, |this, cx| {
            this.tab_drop_on(
                &TabDrag {
                    from: gpui::EntityId::from(u64::MAX),
                    doc: ids[2],
                },
                0,
                cx,
            )
        });
        let order: Vec<u64> =
            workspace.read_with(cx, |this, _| this.docs.iter().map(|d| d.id).collect());
        assert_eq!(order, ids);
    }

    #[gpui::test]
    fn closing_to_the_right_keeps_the_active_tab_and_those_before_it(
        cx: &mut gpui::TestAppContext,
    ) {
        let (cx, workspace) = window(cx);
        let ids = open_three(cx, &workspace);
        workspace.update(cx, |this, cx| this.activate(Some(1), cx));
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.run_cmd(Cmd::CloseRight, window, cx))
        });
        settle(cx);
        let order: Vec<u64> =
            workspace.read_with(cx, |this, _| this.docs.iter().map(|d| d.id).collect());
        assert_eq!(order, vec![ids[0], ids[1]]);
    }
}
