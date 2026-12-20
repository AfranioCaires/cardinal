//! Document tabs: reordering by drag, moving a tab to another window and opening dropped files.
//!
//! Windows register in the [`Windows`] global so a tab dropped outside its window can be adopted by whichever other window is under the pointer, or torn off into a new one.
use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_i18n::tr;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    div, prelude::*, px, AnyWindowHandle, App, Bounds, Context, EntityId, ExternalPaths, Global,
    IntoElement, MouseUpEvent, Pixels, Point, SharedString, Styled, WeakEntity, Window,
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

/// A tab of the strip: a document's, by id, or the start screen's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Doc(u64),
    Home,
}

#[derive(Clone)]
/// Payload of a tab drag: the source workspace and the tab.
pub struct TabDrag {
    pub from: EntityId,
    pub tab: Tab,
}

/// The floating preview shown while dragging a tab.
pub struct TabGhost {
    /// The document's kind chip, or none for the start screen's house.
    tag: Option<&'static str>,
    title: SharedString,
    tokens: Tokens,
}

impl Render for TabGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tokens = &self.tokens;
        div()
            .h(ui::height(ui::Control::Tab))
            .pl(px(inset::CONTROL))
            .pr(px(inset::BUTTON))
            .flex()
            .items_center()
            .gap(px(space::INSIDE))
            .rounded(ui::radius(ui::Component::ListRow))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .shadow(ui::shadow(tokens, ui::Elevation::Floating))
            .text_color(tokens.text)
            .font_family(crate::theme::UI_FONT)
            .child(match self.tag {
                Some(tag) => ui::chip(tokens, tag, false).into_any_element(),
                None => ui::icon_sized(
                    gpui_kit_assets::IconName::House,
                    tokens.text,
                    ui::Region::TitleBar,
                )
                .into_any_element(),
            })
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child(self.title.clone()),
            )
    }
}

/// Creates the drag preview for a tab, with its kind chip or, without one, the start screen's house.
pub(crate) fn ghost(
    tag: Option<&'static str>,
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

/// The slot between tabs that a pointer at window x `x` points at: before the first tab whose middle lies past it.
pub(crate) fn drop_slot(edges: &[(f32, f32)], x: f32) -> usize {
    edges
        .iter()
        .take_while(|(left, right)| (left + right) / 2.0 < x)
        .count()
}

/// Where the tab at `from` lands when dropped at `slot`: the slots after it shift left once it leaves its place.
pub(crate) fn drop_index(from: usize, slot: usize) -> usize {
    if slot > from {
        slot - 1
    } else {
        slot
    }
}

impl Workspace {
    /// Where the start screen's tab sits among the document tabs, if it shows: it has no tab while no document is
    /// open, since the start screen is then the whole window.
    pub(crate) fn home_slot(&self) -> Option<usize> {
        if self.docs.is_empty() {
            return None;
        }
        let len = self.docs.len();
        self.home_at
            .or(self.home_tab.then_some(len))
            .map(|at| at.min(len))
    }

    /// The tabs of the strip, in order.
    pub(crate) fn strip(&self) -> Vec<Tab> {
        let mut tabs: Vec<Tab> = self.docs.iter().map(|d| Tab::Doc(d.id)).collect();
        if let Some(at) = self.home_slot() {
            tabs.insert(at, Tab::Home);
        }
        tabs
    }

    /// Shows the start screen, opening its tab after the others when it is closed.
    pub(crate) fn show_home(&mut self, cx: &mut Context<Self>) {
        self.gallery_open = false;
        self.home_tab = true;
        if self.home_at.is_none() {
            self.home_at = Some(self.docs.len());
        }
        cx.notify();
    }

    /// Closes the start screen's tab, showing the active document again.
    pub(crate) fn close_home(&mut self, cx: &mut Context<Self>) {
        self.home_tab = false;
        self.home_at = None;
        cx.notify();
    }

    /// Keeps the start screen's tab beside the same neighbours after document `i` left the strip.
    pub(crate) fn doc_removed(&mut self, i: usize) {
        self.home_at = match self.home_at {
            _ if self.docs.is_empty() => None,
            Some(at) if at > i => Some(at - 1),
            at => at,
        };
    }

    /// Moves the dragged tab to the slot under the pointer at window x `x`, as browsers do.
    pub(crate) fn tab_drop_at(&mut self, drag: &TabDrag, x: f32, cx: &mut Context<Self>) {
        let Some(from) = self.strip().iter().position(|t| *t == drag.tab) else {
            self.tab_drag = None;
            return;
        };
        let slot = drop_slot(&self.tab_edges.borrow(), x);
        self.tab_drop_on(drag, drop_index(from, slot), cx);
    }

    /// Moves the dragged tab to place `at` of the strip and shows it; ignored when the drag came from another
    /// window.
    pub(crate) fn tab_drop_on(&mut self, drag: &TabDrag, at: usize, cx: &mut Context<Self>) {
        self.tab_drag = None;
        if drag.from != cx.entity_id() {
            return;
        }
        let mut strip = self.strip();
        let Some(from) = strip.iter().position(|t| *t == drag.tab) else {
            return;
        };
        let tab = strip.remove(from);
        strip.insert(at.min(strip.len()), tab);
        let shown = self.doc().map(|d| d.id);
        let mut left = std::mem::take(&mut self.docs);
        self.home_at = None;
        for tab in &strip {
            match tab {
                Tab::Home => self.home_at = Some(self.docs.len()),
                Tab::Doc(id) => {
                    if let Some(i) = left.iter().position(|d| d.id == *id) {
                        self.docs.push(left.remove(i));
                    }
                }
            }
        }
        self.docs.append(&mut left);
        let find = |id: u64, docs: &[Document]| docs.iter().position(|d| d.id == id);
        match tab {
            Tab::Doc(id) => {
                let i = find(id, &self.docs);
                self.activate(i, cx);
            }
            Tab::Home => {
                self.active = shown.and_then(|id| find(id, &self.docs));
                self.show_home(cx);
            }
        }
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
        // The start screen's tab only moves along the strip: it has no document to carry to another window.
        let Some(Tab::Doc(doc)) = self.tab_drag else {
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
        let Some(Tab::Doc(doc)) = self.tab_drag.take() else {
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
        self.doc_removed(i);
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
    use super::{Tab, TabDrag};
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
                    tab: Tab::Doc(ids[2]),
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

    #[test]
    fn a_tab_lands_in_the_slot_on_the_side_of_the_middle_the_pointer_is_on() {
        use super::{drop_index, drop_slot};
        let edges = [(0.0, 100.0), (104.0, 204.0), (208.0, 308.0)];
        assert_eq!(drop_slot(&edges, 20.0), 0);
        assert_eq!(drop_slot(&edges, 140.0), 1);
        assert_eq!(drop_slot(&edges, 170.0), 2);
        assert_eq!(drop_slot(&edges, 400.0), 3);
        assert_eq!(drop_index(0, 2), 1);
        assert_eq!(drop_index(0, 3), 2);
        assert_eq!(drop_index(2, 0), 0);
        assert_eq!(drop_index(1, 1), 1);
    }

    /// Drags the tab at `from` by the mouse and releases it `fraction` of the way across the tab at `onto`.
    fn drag_tab(cx: &mut gpui::VisualTestContext, from: usize, onto: usize, fraction: f32) {
        use gpui::{point, Modifiers, MouseButton};
        const TABS: [&str; 4] = ["tab-at-0", "tab-at-1", "tab-at-2", "tab-at-3"];
        let source = cx.debug_bounds(TABS[from]).expect("dragged tab drawn");
        let target = cx.debug_bounds(TABS[onto]).expect("target tab drawn");
        let start = source.center();
        let end = point(target.origin.x + target.size.width * fraction, start.y);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        for step in 1..=8 {
            let x = start.x + (end.x - start.x) * (step as f32 / 8.0);
            cx.simulate_mouse_move(point(x, start.y), MouseButton::Left, Modifiers::none());
        }
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        settle(cx);
    }

    fn order(
        cx: &mut gpui::VisualTestContext,
        workspace: &gpui::Entity<crate::workspace::Workspace>,
    ) -> Vec<u64> {
        workspace.read_with(cx, |this, _| this.docs.iter().map(|d| d.id).collect())
    }

    #[gpui::test]
    fn dragging_a_tab_past_the_middle_of_the_next_one_swaps_them(cx: &mut gpui::TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.simulate_resize(gpui::size(gpui::px(1360.0), gpui::px(840.0)));
        let ids = open_three(cx, &workspace);
        settle(cx);
        drag_tab(cx, 0, 1, 0.75);
        assert_eq!(order(cx, &workspace), vec![ids[1], ids[0], ids[2]]);
    }

    #[gpui::test]
    fn a_tab_released_on_the_left_half_of_another_lands_before_it(cx: &mut gpui::TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.simulate_resize(gpui::size(gpui::px(1360.0), gpui::px(840.0)));
        let ids = open_three(cx, &workspace);
        settle(cx);
        drag_tab(cx, 0, 2, 0.25);
        assert_eq!(order(cx, &workspace), vec![ids[1], ids[0], ids[2]]);
        drag_tab(cx, 0, 2, 0.75);
        assert_eq!(order(cx, &workspace), vec![ids[0], ids[2], ids[1]]);
    }

    #[gpui::test]
    fn a_tab_dragged_from_another_window_does_not_reorder_this_one(cx: &mut gpui::TestAppContext) {
        let (cx, workspace) = window(cx);
        let ids = open_three(cx, &workspace);
        workspace.update(cx, |this, cx| {
            this.tab_drop_on(
                &TabDrag {
                    from: gpui::EntityId::from(u64::MAX),
                    tab: Tab::Doc(ids[2]),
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

    fn strip(
        cx: &mut gpui::VisualTestContext,
        workspace: &gpui::Entity<crate::workspace::Workspace>,
    ) -> Vec<Tab> {
        workspace.read_with(cx, |this, _| this.strip())
    }

    /// Three documents with the start screen's tab opened after them, the window wide enough for all four.
    fn three_and_home(
        cx: &mut gpui::TestAppContext,
    ) -> (
        &mut gpui::VisualTestContext,
        gpui::Entity<crate::workspace::Workspace>,
        Vec<u64>,
    ) {
        let (cx, workspace) = window(cx);
        cx.simulate_resize(gpui::size(gpui::px(1360.0), gpui::px(840.0)));
        let ids = open_three(cx, &workspace);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.run_cmd(Cmd::Home, window, cx))
        });
        settle(cx);
        (cx, workspace, ids)
    }

    #[gpui::test]
    fn the_start_tab_stays_in_the_strip_when_a_document_is_shown(cx: &mut gpui::TestAppContext) {
        let (cx, workspace, ids) = three_and_home(cx);
        workspace.update(cx, |this, cx| this.activate(Some(0), cx));
        settle(cx);
        let shown = workspace.read_with(cx, |this, _| this.home_tab);
        assert!(!shown);
        assert_eq!(
            strip(cx, &workspace),
            vec![
                Tab::Doc(ids[0]),
                Tab::Doc(ids[1]),
                Tab::Doc(ids[2]),
                Tab::Home
            ]
        );
    }

    #[gpui::test]
    fn the_start_tab_dragged_between_two_documents_stays_there(cx: &mut gpui::TestAppContext) {
        let (cx, workspace, ids) = three_and_home(cx);
        drag_tab(cx, 3, 1, 0.25);
        assert_eq!(
            strip(cx, &workspace),
            vec![
                Tab::Doc(ids[0]),
                Tab::Home,
                Tab::Doc(ids[1]),
                Tab::Doc(ids[2])
            ]
        );
        let shown = workspace.read_with(cx, |this, _| this.home_tab);
        assert!(shown);
    }

    #[gpui::test]
    fn a_document_dragged_past_the_start_tab_lands_after_it(cx: &mut gpui::TestAppContext) {
        let (cx, workspace, ids) = three_and_home(cx);
        drag_tab(cx, 3, 0, 0.25);
        drag_tab(cx, 1, 3, 0.75);
        assert_eq!(
            strip(cx, &workspace),
            vec![
                Tab::Home,
                Tab::Doc(ids[1]),
                Tab::Doc(ids[2]),
                Tab::Doc(ids[0])
            ]
        );
        let (shown, active) = workspace.read_with(cx, |this, _| (this.home_tab, this.active));
        assert!(!shown);
        assert_eq!(active, Some(2));
    }

    #[gpui::test]
    fn closing_a_document_before_the_start_tab_keeps_its_neighbours(cx: &mut gpui::TestAppContext) {
        let (cx, workspace, ids) = three_and_home(cx);
        drag_tab(cx, 3, 2, 0.25);
        workspace.update(cx, |this, cx| this.force_close(0, cx));
        settle(cx);
        assert_eq!(
            strip(cx, &workspace),
            vec![Tab::Doc(ids[1]), Tab::Home, Tab::Doc(ids[2])]
        );
    }

    #[gpui::test]
    fn closing_the_start_tab_takes_it_out_of_the_strip(cx: &mut gpui::TestAppContext) {
        let (cx, workspace, ids) = three_and_home(cx);
        workspace.update(cx, |this, cx| this.close_home(cx));
        settle(cx);
        assert_eq!(
            strip(cx, &workspace),
            ids.into_iter().map(Tab::Doc).collect::<Vec<_>>()
        );
    }
}
