//! The application menu, the new-tab menu and the canvas context menu, all drawn by one popup.
//!
//! [`AppMenu`] records which menu is open, where, and the keyboard selection. `entries.rs` builds the rows for each [`Which`] and `render.rs` draws them.
//! Rows run a [`crate::panels::palette::Cmd`] and the popup closes first, so a command that opens a dialog can take focus.
//! The popup owns keyboard focus while open: arrows move, Right or Enter opens a submenu, Left or Escape goes back.
use gpui::{px, Context, KeyDownEvent, MouseButton, Window};

use crate::panels::palette::Cmd;
use crate::tools::Tool;
use crate::workspace::Workspace;

mod entries;
/// The color bar at the top of the canvas menu.
mod quick;
mod render;

const W: f32 = 290.0;
const ROW: f32 = 28.0;

#[derive(Clone)]
enum Entry {
    Item {
        label: String,
        keys: &'static str,
        cmd: Cmd,
    },
    Sub {
        label: &'static str,
        items: Vec<(String, &'static str, Cmd)>,
    },
    Rule,
}

impl Entry {
    fn item(label: &str, keys: &'static str, cmd: Cmd) -> Entry {
        Entry::Item {
            label: label.to_string(),
            keys,
            cmd,
        }
    }

    fn selectable(&self) -> bool {
        !matches!(self, Entry::Rule)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
/// Which menu the popup shows.
pub enum Which {
    #[default]
    App,
    NewTab,
    Canvas,
    /// Actions on one recent file of the start screen, named by `Workspace::recent_menu`.
    Recent,
}

#[derive(Clone, Copy, Debug, Default)]
/// State of the open menu popup.
pub struct AppMenu {
    pub which: Which,
    /// Left edge in window pixels.
    pub left: f32,
    /// Top edge in window pixels.
    pub top: f32,
    /// Index of the highlighted row in the entry list.
    pub sel: usize,
    /// `(parent row, highlighted item)` while a submenu is open.
    pub sub: Option<(usize, usize)>,
    /// What the color bar of the canvas menu has open.
    pub quick: Option<quick::Quick>,
    /// Window size in pixels when the menu opened, so the menu and its submenu stay inside it; zero when unknown.
    pub view: (f32, f32),
}

impl Workspace {
    /// Opens the context menu at `at`.
    /// A right-click on an unselected element selects it first and one on empty canvas clears the selection.
    /// The popup is moved up or left when it would run off the window.
    pub(crate) fn open_canvas_menu(
        &mut self,
        at: gpui::Point<gpui::Pixels>,
        hit: Option<cardinal_core::ElementId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let locked = hit.filter(|id| doc.diagram.get(*id).is_some_and(|e| e.locked));
        match (hit, locked) {
            (_, Some(_)) => {}
            (Some(id), None) if !doc.selection.contains(&id) => doc.select(vec![id]),
            (None, _) => doc.select(Vec::new()),
            _ => {}
        }
        self.menu_locked = locked;
        self.inspector.invalidate();
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        self.menu_at = (x, y);
        self.app_menu = None;
        let entries = self.canvas_entries().len();
        let size = window.viewport_size();
        let bar = self.quick_style().map_or(0.0, |_| quick::height(true));
        let tall = entries as f32 * ROW + 16.0 + bar;
        let below = y + tall <= f32::from(size.height) - 8.0;
        let top = if below { y } else { (y - tall).max(8.0) };
        let left = (x + 2.0).min(f32::from(size.width) - W - 8.0).max(8.0);
        self.app_menu = Some(AppMenu {
            which: Which::Canvas,
            left,
            top,
            view: (f32::from(size.width), f32::from(size.height)),
            ..Default::default()
        });
        let menu = self.app_menu_focus.clone();
        window.defer(cx, move |window, cx| menu.focus(window, cx));
        cx.notify();
    }

    /// Inserts an element of `tool` at window position `(x, y)` by replaying a left click, then starts renaming it when something was created.
    pub(crate) fn insert_at(
        &mut self,
        tool: Tool,
        x: f32,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_tool(tool, cx);
        let ev = gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: gpui::point(px(x), px(y)),
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        };
        let before = self.doc().map(|d| d.diagram.elements.len()).unwrap_or(0);
        self.mouse_down(&ev, window, cx);
        self.tool = Tool::Select;
        self.drag = crate::workspace::Drag::None;
        let after = self.doc().map(|d| d.diagram.elements.len()).unwrap_or(0);
        if after > before || matches!(tool, Tool::Field | Tool::KeyField) {
            self.rename(window, cx);
        }
    }

    /// Opens the actions menu of the recent file `path` at window position `at`.
    pub(crate) fn open_recent_menu(
        &mut self,
        path: std::path::PathBuf,
        at: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.recent_menu = Some(path);
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let size = window.viewport_size();
        let tall = self.recent_entries().len() as f32 * ROW + 16.0;
        let top = (y + 2.0).min(f32::from(size.height) - tall - 8.0).max(8.0);
        let left = (x + 2.0).min(f32::from(size.width) - W - 8.0).max(8.0);
        self.app_menu = Some(AppMenu {
            which: Which::Recent,
            left,
            top,
            ..Default::default()
        });
        let menu = self.app_menu_focus.clone();
        window.defer(cx, move |window, cx| menu.focus(window, cx));
        cx.notify();
    }

    /// Opens or closes the application menu.
    pub(crate) fn toggle_app_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_menu(Which::App, 6.0, window, cx);
    }

    /// Opens `which` with its left edge at `left`, or closes it when that menu is already open.
    pub(crate) fn toggle_menu(
        &mut self,
        which: Which,
        left: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was = self.app_menu.take().map(|m| m.which);
        self.canvas_focus.focus(window, cx);
        if was != Some(which) {
            self.app_menu = Some(AppMenu {
                which,
                left,
                top: 38.0,
                view: {
                    let s = window.viewport_size();
                    (f32::from(s.width), f32::from(s.height))
                },
                ..Default::default()
            });
            self.app_menu_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn close_app_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.app_menu = None;
        self.canvas_focus.focus(window, cx);
        cx.notify();
    }

    fn run_menu(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) {
        self.close_app_menu(window, cx);
        self.run_cmd(cmd, window, cx);
    }

    fn menu_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut m) = self.app_menu else { return };
        let entries = self.menu_entries(m.which);
        let step = |from: usize, up: bool| {
            let n = entries.len();
            let mut i = from;
            for _ in 0..n {
                i = if up { (i + n - 1) % n } else { (i + 1) % n };
                if entries[i].selectable() {
                    return i;
                }
            }
            from
        };
        let sub_len = |i: usize| match &entries[i] {
            Entry::Sub { items, .. } => items.len(),
            _ => 0,
        };
        cx.stop_propagation();
        match (ev.keystroke.key.as_str(), m.sub) {
            ("escape", Some(_)) | ("left", Some(_)) => m.sub = None,
            ("escape", None) => {
                self.close_app_menu(window, cx);
                return;
            }
            ("down", Some((s, k))) => m.sub = Some((s, (k + 1) % sub_len(s).max(1))),
            ("up", Some((s, k))) => {
                let n = sub_len(s).max(1);
                m.sub = Some((s, (k + n - 1) % n));
            }
            ("down", None) => m.sel = step(m.sel, false),
            ("up", None) => m.sel = step(m.sel, true),
            ("right", None) if sub_len(m.sel) > 0 => m.sub = Some((m.sel, 0)),
            ("enter", Some((s, k))) => {
                if let Entry::Sub { items, .. } = &entries[s] {
                    if let Some((_, _, cmd)) = items.get(k).cloned() {
                        self.run_menu(cmd, window, cx);
                        return;
                    }
                }
            }
            ("enter", None) => match entries.get(m.sel).cloned() {
                Some(Entry::Item { cmd, .. }) => {
                    self.run_menu(cmd, window, cx);
                    return;
                }
                Some(Entry::Sub { .. }) => m.sub = Some((m.sel, 0)),
                _ => {}
            },
            _ => {}
        }
        self.app_menu = Some(m);
        cx.notify();
    }
}
