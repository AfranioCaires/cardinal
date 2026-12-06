//! The insert menu that "/" opens over an empty spot of the canvas, and what each of its entries adds there.
use cardinal_core::{edit, layout, shapes, Point};
use cardinal_i18n::tr;
use gpui::{point, px, Context, KeyDownEvent, Window};

use crate::commands::Cmd;
use crate::panels::drawer::Drawer;
use crate::shell::appmenu::Which;
use crate::tools::Tool;
use crate::workspace::Workspace;

/// What the insert menu can add.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertKind {
    Shape,
    Icon,
    Picture,
    Text,
    Code,
    Legend,
    Note,
}

impl InsertKind {
    pub const ALL: [InsertKind; 7] = [
        InsertKind::Shape,
        InsertKind::Icon,
        InsertKind::Picture,
        InsertKind::Text,
        InsertKind::Code,
        InsertKind::Legend,
        InsertKind::Note,
    ];

    /// The key that picks the entry while the menu is open.
    pub fn key(self) -> &'static str {
        match self {
            InsertKind::Shape => "s",
            InsertKind::Icon => "i",
            InsertKind::Picture => "f",
            InsertKind::Text => "t",
            InsertKind::Code => "c",
            InsertKind::Legend => "l",
            InsertKind::Note => "n",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            InsertKind::Shape => tr!("canvas.insert.shape"),
            InsertKind::Icon => tr!("canvas.insert.icon"),
            InsertKind::Picture => tr!("canvas.insert.picture"),
            InsertKind::Text => tr!("canvas.insert.text"),
            InsertKind::Code => tr!("canvas.insert.code"),
            InsertKind::Legend => tr!("canvas.insert.legend"),
            InsertKind::Note => tr!("canvas.insert.note"),
        }
    }
}

impl Workspace {
    /// The entries the insert menu offers for the active diagram.
    pub(crate) fn insert_kinds(&self) -> Vec<InsertKind> {
        let Some(kind) = self.doc().map(|doc| doc.diagram.kind) else {
            return Vec::new();
        };
        InsertKind::ALL
            .into_iter()
            .filter(|entry| match entry {
                InsertKind::Shape => shapes::for_kind(kind).next().is_some(),
                InsertKind::Icon => Drawer::Icons.fits(kind),
                _ => true,
            })
            .collect()
    }

    /// Opens the insert menu at the pointer when it is over an empty spot of the canvas.
    pub(crate) fn open_insert_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        if !self.canvas_bounds.get().contains(&at) {
            return;
        }
        let spot = self.to_diagram(at);
        let Some(doc) = self.doc() else { return };
        if layout::hit(&doc.diagram, spot, 4.0).is_some() {
            return;
        }
        self.menu_at = (f32::from(at.x), f32::from(at.y));
        self.show_menu(Which::Insert, point(at.x + px(2.0), at.y), window, cx);
    }

    /// Runs the entry whose key `event` presses while the insert menu is open; returns whether it did.
    pub(crate) fn insert_menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let open = self
            .app_menu
            .as_ref()
            .is_some_and(|menu| menu.which == Which::Insert);
        let key = event.keystroke.key.as_str();
        let picked = self
            .insert_kinds()
            .into_iter()
            .find(|entry| open && entry.key() == key);
        let Some(entry) = picked else {
            return false;
        };
        let (x, y) = self.menu_at;
        self.app_menu = None;
        self.run_cmd(Cmd::Insert(entry, x, y), window, cx);
        true
    }

    /// Adds what `entry` stands for, centered on window position `(x, y)`.
    pub(crate) fn insert_kind_at(
        &mut self,
        entry: InsertKind,
        x: f32,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.to_diagram(point(px(x), px(y)));
        match entry {
            InsertKind::Shape => self.insert_first_shape(at, window, cx),
            InsertKind::Icon => {
                self.panes.icon_at = Some(at);
                if self.shown_drawer() != Some(Drawer::Icons) {
                    self.toggle_drawer(Drawer::Icons, cx);
                }
                cx.notify();
            }
            InsertKind::Picture => self.pick_pictures(cx),
            InsertKind::Text => self.write_text_at(at, window, cx),
            InsertKind::Code => self.insert_code_block(at, window, cx),
            InsertKind::Legend => self.insert_legend(at, cx),
            InsertKind::Note => self.insert_at(Tool::Text, x, y, window, cx),
        }
    }

    fn insert_first_shape(&mut self, at: Point, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let Some(def) = shapes::for_kind(doc.diagram.kind).find(|d| !d.glyph.is_container()) else {
            return;
        };
        let layer = doc.layer;
        let mut made = None;
        doc.edit(tr!("canvas.insert.edit_shape"), |diagram| {
            let id = edit::create_shape(diagram, def, at);
            if let Some(element) = diagram.get_mut(id) {
                element.layer = layer;
            }
            diagram.adopt(&[id]);
            made = Some(id);
        });
        doc.select(made.into_iter().collect());
        self.inspector.invalidate();
        if let Some(id) = made {
            self.edit_text_of(id, window, cx);
        }
        cx.notify();
    }

    /// Adds a code block at `at`, tied to the selected element when exactly one is selected, and opens it for typing.
    pub(crate) fn insert_code_block(
        &mut self,
        at: Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.target_one();
        let Some(doc) = self.doc_mut() else { return };
        let layer = doc.layer;
        let mut made = None;
        doc.edit(tr!("canvas.insert.edit_code"), |diagram| {
            let id = edit::add_code_block(diagram, at, "", "", target);
            if let Some(element) = diagram.get_mut(id) {
                element.layer = layer;
            }
            made = Some(id);
        });
        doc.select(made.into_iter().collect());
        self.inspector.invalidate();
        if let Some(id) = made {
            self.edit_text_of(id, window, cx);
        }
        cx.notify();
    }

    /// Adds a legend of the connections and group colors of the diagram at `at`.
    pub(crate) fn insert_legend(&mut self, at: Point, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let layer = doc.layer;
        let mut made = None;
        doc.edit(tr!("canvas.insert.edit_legend"), |diagram| {
            let id = edit::add_legend(diagram, at);
            if let Some(element) = diagram.get_mut(id) {
                element.layer = layer;
            }
            made = Some(id);
        });
        doc.select(made.into_iter().collect());
        self.inspector.invalidate();
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
