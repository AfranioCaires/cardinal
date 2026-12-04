//! Comment pins: markers on the canvas that open discussion threads.
//!
//! A comment is stored in the project ([`cardinal_core::project::Comment`]), not in the diagram, anchored
//! either to an element, to a free point, or to a point relative to an element so the pin follows it when it
//! moves. [`tip`] resolves that anchor to a diagram point. This module holds the placement, submit and drag
//! logic as methods on [`Workspace`], while `view` renders the pins and their cards. The thread list in
//! `panels::comments` shows the same data in a side panel.

use cardinal_core::layout::{self, Hit};
use cardinal_core::project::Comment;
use cardinal_core::{ElementId, Point};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, Context, FontWeight, IntoElement, SharedString, Styled, Window};
use gpui_component::scroll::ScrollableElement as _;

use crate::doc::Document;
use crate::panels::comments::{now_secs, rfc3339};
use crate::theme::Tokens;
use crate::workspace::{Drag, Workspace};

#[cfg(test)]
mod tests;
mod view;

const PIN: f32 = 26.0;
const CARD_W: f32 = 284.0;
const DRAG_SLOP: f32 = 3.0;

/// A comment being written that has not been saved yet, so no thread exists for it.
#[derive(Clone, Copy)]
pub struct Draft {
    /// Where the pin points, in diagram coordinates.
    pub tip: Point,
    /// Element the comment will be anchored to, if the click landed on a shape.
    pub element: Option<ElementId>,
}

/// Transient pin state of the workspace; nothing here is persisted.
#[derive(Default)]
pub struct Pins {
    /// The comment being composed, or `None`.
    pub draft: Option<Draft>,
    /// Id of the thread whose card is expanded.
    pub open: Option<u32>,
    /// Id of the thread whose pin is hovered, shown as a preview card.
    pub hover: Option<u32>,
}

/// Diagram position of the pin for comment `comment`, or `None` when it has neither an element nor a point or its element is gone.
///
/// An element anchor with an offset puts the pin at that offset inside the element's drawn bounds; an
/// element alone puts it on the top-right corner.
pub fn tip(doc: &Document, comment: &Comment) -> Option<Point> {
    let corner = |id| doc.diagram.get(id).map(layout::drawn_bounds);
    match (comment.element, comment.at) {
        (Some(id), Some([x, y])) => corner(id).map(|b| Point::new(b.x + x, b.y + y)),
        (Some(id), None) => corner(id).map(|b| Point::new(b.right(), b.y)),
        (None, Some([x, y])) => Some(Point::new(x, y)),
        (None, None) => None,
    }
}

fn anchor_at(doc: &Document, point: Point) -> Option<ElementId> {
    let id = match layout::hit(&doc.diagram, point, 2.0 / doc.zoom)? {
        Hit::Field(table, _) => table,
        hit => hit.id(),
    };
    let kind = &doc.diagram.get(id)?.kind;
    (!kind.is_connector()).then_some(id)
}

fn stored(doc: &Document, point: Point, element: Option<ElementId>) -> [f32; 2] {
    let tenth = |v: f32| (v * 10.0).round() / 10.0;
    match element
        .and_then(|id| doc.diagram.get(id))
        .map(layout::drawn_bounds)
    {
        Some(bounds) => [tenth(point.x - bounds.x), tenth(point.y - bounds.y)],
        None => [tenth(point.x), tenth(point.y)],
    }
}

/// Display name of an element for comment headers: its text with line breaks flattened, or its kind label when the text is blank.
pub fn element_label(doc: &Document, id: ElementId) -> Option<String> {
    doc.diagram.get(id).map(|e| match e.text.trim() {
        "" => e.kind.label().to_string(),
        s => s.replace('\n', " "),
    })
}

/// First letters of the first and last word of `name`, uppercased, for the avatar. A single word gives one letter and an empty name gives `?`.
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().and_then(|w| w.chars().next());
    let last = words.last().and_then(|w| w.chars().next());
    match (first, last) {
        (Some(first), Some(second)) => format!("{first}{second}").to_uppercase(),
        (Some(first), None) => first.to_uppercase().to_string(),
        _ => "?".into(),
    }
}

fn author_name(comment: &Comment) -> String {
    match comment.author.trim() {
        "" => tr!("canvas.anonymous").into(),
        a => a.to_string(),
    }
}

fn avatar(tokens: &Tokens, name: &str, size: f32) -> impl IntoElement {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(tokens.accent)
        .text_color(tokens.on_accent)
        .text_size(px(size * 0.42))
        .font_weight(FontWeight::SEMIBOLD)
        .child(SharedString::from(initials(name)))
}

fn card_shadow(tokens: &Tokens) -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow {
        color: tokens.shadow,
        offset: gpui::point(px(0.0), px(6.0)),
        blur_radius: px(18.0),
        spread_radius: px(0.0),
        inset: false,
    }]
}

fn card_origin(x: f32, y: f32, w: f32, h: f32, card_h: f32) -> (f32, f32) {
    let right = x + PIN + 8.0;
    let left = if right + CARD_W > w - 8.0 {
        (x - CARD_W - 8.0).max(8.0)
    } else {
        right
    };
    let top = (y - PIN).min(h - card_h - 8.0).max(8.0);
    (left, top)
}

impl Workspace {
    /// Starts a new comment at `point`, anchored to the shape under it unless that is a line or cardinality label (a table field anchors to its table). Opens the composer.
    pub(crate) fn place_pin(&mut self, point: Point, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let element = anchor_at(doc, point);
        self.pins.draft = Some(Draft {
            tip: point,
            element,
        });
        self.pins.open = None;
        self.focus_pin_input(window, cx);
        cx.notify();
    }

    // Deferred: the click that opened the card would hand focus back to the canvas.
    fn focus_pin_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panes
            .pin_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.defer_in(window, |this, window, cx| {
            this.panes.pin_input.update(cx, |s, cx| s.focus(window, cx));
        });
    }

    /// Closes the open card and any draft. Returns whether something was open, so Escape can tell if it was consumed.
    pub(crate) fn close_pins(&mut self, cx: &mut Context<Self>) -> bool {
        let had = self.pins.draft.is_some() || self.pins.open.is_some();
        self.pins.draft = None;
        self.pins.open = None;
        cx.notify();
        had
    }

    /// Opens the thread `id`, panning the canvas to bring its pin into view when it is near the edge or off screen.
    pub(crate) fn show_pin(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let bounds = self.canvas_bounds.get();
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let Some(doc) = self.doc_mut() else { return };
        let Some(point) = doc
            .project_ref()
            .comments
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| tip(doc, c))
        else {
            return;
        };
        let (x, y) = (doc.ox + point.x * doc.zoom, doc.oy + point.y * doc.zoom);
        if x < 40.0 || y < 60.0 || x > w - CARD_W - 60.0 || y > h - 40.0 {
            doc.ox = w / 3.0 - point.x * doc.zoom;
            doc.oy = h / 3.0 - point.y * doc.zoom;
        }
        self.pins.draft = None;
        self.pins.open = Some(id);
        self.focus_pin_input(window, cx);
        cx.notify();
    }

    /// Posts the composer's text, as a reply when a thread is open or as a new thread for a draft. Does nothing for blank text.
    ///
    /// The author comes from the saved author name, and the anchor offset is rounded to tenths of a unit.
    pub(crate) fn pin_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.panes.pin_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        let author = self.sign_comment(cx);
        let (draft, open) = (self.pins.draft.take(), self.pins.open);
        let Some(doc) = self.doc_mut() else { return };
        let (element, reply_to, at) = match (draft, open) {
            (Some(draft), _) => (
                draft.element,
                None,
                Some(stored(doc, draft.tip, draft.element)),
            ),
            (None, Some(thread)) => (None, Some(thread), None),
            (None, None) => return,
        };
        let model = doc.active_model.clone();
        let mut posted = None;
        doc.edit_project(|project| {
            let id = project.next_comment_id();
            project.comments.push(Comment {
                id,
                model,
                element,
                block: None,
                author,
                text,
                created: rfc3339(now_secs()),
                resolved: false,
                reply_to,
                at,
            });
            posted = Some(id);
        });
        self.pins.open = reply_to.or(posted);
        self.panes
            .pin_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    fn grab_pin(&mut self, id: u32, pos: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(from) = doc
            .project_ref()
            .comments
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| tip(doc, c))
        else {
            return;
        };
        let grab = self.to_diagram(pos);
        self.drag = Drag::Pin {
            id,
            grab,
            from,
            cur: from,
            moved: false,
        };
        cx.notify();
    }

    /// Moves the dragged pin to follow the pointer and marks it as really moved once it travels more than 3 pixels.
    pub(crate) fn drag_pin(&mut self, point: Point, cx: &mut Context<Self>) {
        let zoom = self.doc().map_or(1.0, |d| d.zoom);
        if let Drag::Pin {
            grab,
            from,
            cur,
            moved,
            ..
        } = &mut self.drag
        {
            *cur = Point::new(from.x + point.x - grab.x, from.y + point.y - grab.y);
            let travel = ((point.x - grab.x).powi(2) + (point.y - grab.y).powi(2)).sqrt() * zoom;
            *moved = *moved || travel > DRAG_SLOP;
            cx.notify();
        }
    }

    /// Ends a pin drag. A drag that never exceeded the slop counts as a click and toggles the thread card; otherwise the pin is re-anchored at the drop point, to the shape beneath it if any.
    pub(crate) fn drop_pin(
        &mut self,
        id: u32,
        cur: Point,
        moved: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !moved {
            let reopen = self.pins.open != Some(id);
            self.pins.draft = None;
            self.pins.open = reopen.then_some(id);
            if reopen {
                self.focus_pin_input(window, cx);
            }
            cx.notify();
            return;
        }
        let Some(doc) = self.doc_mut() else { return };
        let element = anchor_at(doc, cur);
        let at = stored(doc, cur, element);
        doc.edit_project(|project| {
            if let Some(comment) = project.comments.iter_mut().find(|c| c.id == id) {
                comment.element = element;
                comment.at = Some(at);
            }
        });
        cx.notify();
    }
}
