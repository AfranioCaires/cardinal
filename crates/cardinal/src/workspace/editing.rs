//! Editing operations on the active document: tools, undo, selection, clipboard, zoom, layout and theme.
//!
//! The submodules add `impl Workspace` blocks: `clipboard.rs` (copy, cut, paste), `arrangement.rs` (automatic layout and alignment) and `appearance.rs` (theme).
//! Operations here keep the inspector in sync by calling `Inspector::invalidate` after any selection or content change.
use super::*;
use cardinal_i18n::tr;

use cardinal_core::{edit, layout, DiagramKind, ElementKind};
use gpui::{Context, Pixels, Window};

use crate::doc::Document;
use crate::kinds::Primary;
use crate::tools::Tool;

/// The sizes the interface steps through, as a browser zooms a page.
const INTERFACE_ZOOMS: [f32; 13] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];

mod appearance;
mod arrangement;
mod clipboard;
/// Grouping, ungrouping and container shapes.
mod group;
pub use group::is_group;
/// Bold, italic, lines, colors, size and alignment of element text.
mod format;
pub(crate) use format::TextLook;
/// Locking elements so the canvas leaves them alone.
mod lock;
/// Mind map topics: adding them from the keyboard and folding branches.
mod mind;
/// Placing images from files, the clipboard and drops, and replacing them.
mod pictures;
/// Turning shapes by quarter turns and straightening them.
mod rotate;
/// Copying one element's look onto others.
pub(crate) mod style_clip;
pub(crate) use pictures::{is_picture_path, picture_extensions};

/// Fits the whole diagram into a `w` by `h` pixel viewport by setting the document's zoom and offset.
pub fn fit(doc: &mut Document, w: f32, h: f32) {
    let ext = layout::extent(&doc.diagram);
    fit_rect(doc, ext, w, h);
}

/// Zooms `doc` by `factor` around the canvas point (`ax`, `ay`) in pixels, which stays where it is on screen. The zoom
/// stays between 10 % and 400 %.
pub fn zoom_at(doc: &mut Document, factor: f32, ax: f32, ay: f32) {
    let zoom = (doc.zoom * factor).clamp(0.1, 4.0);
    let ratio = zoom / doc.zoom;
    doc.ox = ax - (ax - doc.ox) * ratio;
    doc.oy = ay - (ay - doc.oy) * ratio;
    doc.zoom = zoom;
}

/// Fits `ext` into a `w` by `h` pixel viewport with a 48 px margin, zoom clamped to 0.15..=1.25.
/// With no extent the view resets to zoom 1 and offset 40,40.
pub fn fit_rect(doc: &mut Document, ext: Option<cardinal_core::Rect>, w: f32, h: f32) {
    doc.needs_fit = false;
    let Some(rect) = ext else {
        doc.zoom = 1.0;
        doc.ox = 40.0;
        doc.oy = 40.0;
        return;
    };
    let pad = 48.0;
    let zoom = ((w - pad * 2.0) / rect.w.max(1.0))
        .min((h - pad * 2.0) / rect.h.max(1.0))
        .clamp(0.15, 1.25);
    doc.zoom = zoom;
    doc.ox = (w - rect.w * zoom) / 2.0 - rect.x * zoom;
    doc.oy = (h - rect.h * zoom) / 2.0 - rect.y * zoom;
}

impl Workspace {
    /// Selects `tool` and cancels any gesture.
    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.tool = tool;
        self.sticky_tool = false;
        self.drag = Drag::None;
        cx.notify();
    }

    /// Arms a link from `id`: the next click on another shape joins the two.
    pub fn link_from(&mut self, id: cardinal_core::ElementId, cx: &mut Context<Self>) {
        let Some(element) = self.doc().and_then(|d| d.diagram.get(id)) else {
            return;
        };
        let cur = layout::drawn_bounds(element).center();
        self.drag = Drag::Link {
            from: id,
            cur,
            left: false,
            armed: true,
        };
        self.say(
            crate::workspace::said!(tr!("canvas.link_pick_target")),
            Tone::Info,
        );
        cx.notify();
    }

    /// Undoes (or, with `redo`, redoes) one step and reports its label in the status bar.
    pub fn undo(&mut self, redo: bool, cx: &mut Context<Self>) {
        self.paper_commit(cx);
        self.slides_commit(cx);
        let Some(doc) = self.doc_mut() else { return };
        let undone = if redo { doc.redo() } else { doc.undo() };
        match undone {
            Some(label) => self.say(
                if redo {
                    tr!("workspace.redone", label = label)
                } else {
                    tr!("workspace.undone", label = label)
                },
                Tone::Info,
            ),
            None => self.say(
                if redo {
                    tr!("workspace.nothing_redo")
                } else {
                    tr!("workspace.nothing_undo")
                },
                Tone::Info,
            ),
        }
        if let Some(block) = self.paper_writing() {
            self.paper.selected = Some(block);
            self.paper_blink(cx);
            self.paper_reveal_caret();
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Deletes the selected field when one is focused, otherwise the selected elements with their dependents, as one undo step.
    pub fn delete_selection(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        match (doc.field.filter(|(t, _)| ids == [*t]), ids.len()) {
            (Some((t, i)), _) => {
                doc.edit(tr!("workspace.edit.delete_field"), |diagram| {
                    edit::remove_field(diagram, t, i)
                });
                doc.field = None;
            }
            (None, 0) => return,
            (None, n) => {
                let label = if n == 1 {
                    tr!("workspace.edit.delete_element")
                } else {
                    tr!("workspace.edit.delete_elements")
                };
                doc.edit(label, |diagram| {
                    edit::delete(diagram, &ids);
                    cardinal_layout::keep_arranged(diagram);
                });
                doc.select(Vec::new());
            }
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Copies the selection and pastes it 24 diagram units down and to the right.
    pub fn duplicate(&mut self, cx: &mut Context<Self>) {
        if self.doc().is_none_or(|d| d.selection.is_empty()) {
            return;
        }
        if let Some((text, _)) = self.selection_payload() {
            self.paste_text(text, 24.0, cx);
        }
    }

    /// Selects every element except cardinality labels.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            let diagram = &doc.diagram;
            let mut ids: Vec<ElementId> = Vec::new();
            let pickable = diagram.elements.iter().filter(|e| diagram.selectable(e));
            for element in pickable {
                let top = diagram.pick_target(element.id, &[]);
                if !ids.contains(&top) {
                    ids.push(top);
                }
            }
            doc.select(ids);
            self.inspector.invalidate();
            cx.notify();
        }
    }

    /// Moves the selection by `(dx, dy)` diagram units; consecutive nudges merge into one undo step.
    pub fn nudge(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        if doc.selection.is_empty() {
            return;
        }
        let ids = doc.selection.clone();
        doc.edit_coalesced("nudge", tr!("workspace.edit.move"), |diagram| {
            layout::move_elements(diagram, &ids, dx, dy);
            cardinal_layout::placed_by_hand(diagram);
        });
        cx.notify();
    }

    /// Multiplies the zoom by `factor`, clamped to 0.1..=4.0, keeping the point under `anchor` (default: canvas center) fixed.
    pub fn zoom_by(
        &mut self,
        factor: f32,
        anchor: Option<gpui::Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let bounds = self.canvas_bounds.get();
        let Some(doc) = self.doc_mut() else { return };
        let point = anchor.unwrap_or(bounds.center());
        let (ax, ay) = (
            f32::from(point.x - bounds.origin.x),
            f32::from(point.y - bounds.origin.y),
        );
        zoom_at(doc, factor, ax, ay);
        cx.notify();
    }

    /// Draws the whole interface one step larger or smaller, or back at the system's size when `larger` is `None`,
    /// and remembers it for the next start.
    pub fn zoom_interface(
        &mut self,
        larger: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = window.interface_zoom();
        let zoom = match larger {
            None => 1.0,
            Some(true) => INTERFACE_ZOOMS
                .into_iter()
                .find(|step| *step > now + 0.001)
                .unwrap_or(now),
            Some(false) => INTERFACE_ZOOMS
                .into_iter()
                .rev()
                .find(|step| *step < now - 0.001)
                .unwrap_or(now),
        };
        window.set_interface_zoom(zoom, cx);
        self.settings.interface_zoom = Some(zoom).filter(|zoom| (*zoom - 1.0).abs() > 0.001);
        self.settings.save();
        self.say(
            crate::workspace::said!(format!("{:.0}%", zoom * 100.0)),
            Tone::Info,
        );
        cx.notify();
    }

    /// Selects element `id` and centers it, raising the zoom to at least 0.9.
    pub fn reveal(&mut self, id: cardinal_core::ElementId, cx: &mut Context<Self>) {
        let bounds = self.canvas_bounds.get();
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let Some(doc) = self.doc_mut() else { return };
        let Some((rect, locked)) = doc.diagram.get(id).map(|element| {
            (
                cardinal_core::layout::element_rect(&doc.diagram, element),
                element.locked,
            )
        }) else {
            return;
        };
        // A locked element is shown but not selected, so keyboard edits cannot reach it.
        doc.select(if locked { Vec::new() } else { vec![id] });
        doc.zoom = doc.zoom.max(0.9);
        // A diagram opened for the first time would otherwise fit itself over this view.
        if w > 10.0 {
            doc.needs_fit = false;
        }
        doc.ox = w / 2.0 - (rect.x + rect.w / 2.0) * doc.zoom;
        doc.oy = h / 2.0 - (rect.y + rect.h / 2.0) * doc.zoom;
        self.inspector.invalidate();
        cx.notify();
    }

    /// Fits the active view, or the whole diagram, to the canvas; does nothing before the canvas has been laid out.
    pub fn zoom_fit(&mut self, cx: &mut Context<Self>) {
        let bounds = self.canvas_bounds.get();
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        if w < 10.0 {
            return;
        }
        let view = self.view_set();
        let Some(doc) = self.doc_mut() else { return };
        let ext = match view {
            Some(set) => doc
                .diagram
                .elements
                .iter()
                .filter(|e| set.contains(&e.id))
                .map(|e| layout::element_rect(&doc.diagram, e))
                .reduce(|a, b| a.union(&b)),
            None => layout::extent(&doc.diagram),
        };
        fit_rect(doc, ext, w, h);
        cx.notify();
    }

    /// Turns snapping to guides on or off and saves the setting.
    pub fn toggle_snap(&mut self, cx: &mut Context<Self>) {
        self.settings.snap_off = !self.settings.snap_off;
        self.settings.save();
        self.say(
            if self.settings.snap_off {
                tr!("workspace.snap_now_off")
            } else {
                tr!("workspace.snap_now_on")
            },
            Tone::Info,
        );
        cx.notify();
    }

    /// Runs the main action of the active diagram's kind, the Ctrl+Enter one.
    pub fn primary_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.paper_is_open() {
            self.export_paper_pdf(window, cx);
            return;
        }
        if self.slides_open() {
            return;
        }
        let Some(doc) = self.doc() else { return };
        match crate::kinds::ui(doc.diagram.kind).primary {
            Some(Primary::ToLogical) => self.open_review(cx),
            Some(Primary::Sql) => self.toggle_side(crate::panels::side::Side::Sql, cx),
            None => {}
        }
    }

    /// The name of the main action of the active diagram, as the title bar's button shows it.
    pub fn primary_label(&self) -> Option<&'static str> {
        let doc = self
            .doc()
            .filter(|_| !self.paper_is_open() && !self.slides_open())?;
        Some(match crate::kinds::ui(doc.diagram.kind).primary? {
            Primary::ToLogical => tr!("shell.convert_logical"),
            Primary::Sql if self.shown_side() == crate::panels::side::Side::Sql => {
                tr!("shell.close_sql")
            }
            Primary::Sql => tr!("shell.generate_sql"),
        })
    }

    /// Starts renaming the selected element on the canvas when its label is written there, otherwise the element or
    /// field in the inspector; ignored for kinds without a name.
    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let field = doc.field.is_some();
        if let [id] = doc.selection[..] {
            if !field && self.edit_text_of(id, window, cx) {
                return;
            }
        }
        let Some(doc) = self.doc() else { return };
        let named = doc.selection.len() == 1
            && doc.diagram.get(doc.selection[0]).is_some_and(|e| {
                matches!(
                    e.kind,
                    ElementKind::Entity
                        | ElementKind::AssociativeEntity
                        | ElementKind::Relationship
                        | ElementKind::Attribute(_)
                        | ElementKind::Table(_)
                        | ElementKind::Text
                        | ElementKind::Shape { .. }
                )
            });
        if !(named || field) {
            return;
        }
        if self.reveal_properties(cx) {
            self.inspector.focus_name_next(window, cx);
        } else {
            self.inspector.focus_name(field, window, cx);
        }
    }

    /// Shows the inspector panel, unhiding the side area, and returns whether it had to change anything.
    pub fn reveal_properties(&mut self, cx: &mut Context<Self>) -> bool {
        let hidden =
            self.settings.side_hidden || self.shown_side() != crate::panels::side::Side::Inspector;
        if self.settings.side_hidden {
            self.settings.side_hidden = false;
            self.settings.save();
        }
        self.side = crate::panels::side::Side::Inspector;
        cx.notify();
        hidden
    }

    /// Handles Escape by undoing the innermost open state: palette, review, gesture, pins, field focus, owner selection, tool, then selection.
    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if self.start.peek.is_some() {
            self.close_peek(cx);
            return;
        }
        if self.palette.take().is_some() {
            self.canvas_focus.focus(window, cx);
            return;
        }
        if self.find.take().is_some() {
            self.canvas_focus.focus(window, cx);
            return;
        }
        if self.close_project_overlay(cx) {
            self.canvas_focus.focus(window, cx);
            return;
        }
        if self.review.take().is_some() || self.compare.take().is_some() {
            return;
        }
        if self.cancel_drag(window, cx) {
            return;
        }
        if self.stop_crop() {
            return;
        }
        if self.close_pins(cx) {
            self.canvas_focus.focus(window, cx);
            return;
        }
        if self.sprout_menu.take().is_some() {
            cx.notify();
            return;
        }
        if let Some(doc) = self.doc_mut() {
            if doc.field.take().is_some() {
                self.inspector.invalidate();
                return;
            }
            let up = match doc.selection[..] {
                [id] => doc.diagram.attribute_owner(id),
                _ => None,
            };
            if let Some(owner) = up {
                doc.select(vec![owner]);
                self.inspector.invalidate();
                return;
            }
        }
        if std::mem::replace(&mut self.tool, Tool::Select) != Tool::Select {
            return;
        }
        if let Some(doc) = self.doc_mut() {
            doc.select(Vec::new());
            self.inspector.invalidate();
        }
    }

    /// Shows the tab `delta` places away in the strip, start tabs included, wrapping around.
    pub(crate) fn switch_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        use crate::workspace::tabs::Tab;
        let strip = self.strip();
        if strip.is_empty() {
            return;
        }
        let current = match self.home {
            Some(home) => Tab::Home(home),
            None => match self.active.and_then(|i| self.docs.get(i)) {
                Some(doc) => Tab::Doc(doc.id),
                None => Tab::Home(0),
            },
        };
        let i = strip.iter().position(|tab| *tab == current).unwrap_or(0) as isize;
        let next = (i + delta).rem_euclid(strip.len() as isize) as usize;
        match strip.get(next) {
            Some(Tab::Home(home)) => self.open_home(*home, cx),
            Some(Tab::Doc(id)) => {
                let at = self.docs.iter().position(|doc| doc.id == *id);
                self.activate(at, cx);
            }
            None => {}
        }
    }
}
