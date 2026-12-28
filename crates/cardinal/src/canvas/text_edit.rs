use crate::ui;
use cardinal_core::{edit, ElementId, ElementKind, Point, Rect};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, MouseButton, Styled, Window};
use gpui_component::input::Escape;

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Narrowest the editor gets on screen, in pixels, so there is room to start typing.
const MIN_EDITOR_W: f32 = 180.0;

/// Text being written on the canvas.
#[derive(Clone, Debug)]
pub(crate) struct TextDraft {
    /// The document the text belongs to, so a switch of tab or model never moves it elsewhere.
    pub doc: u64,
    /// The model of `doc` the text belongs to.
    pub model: cardinal_core::project::ModelId,
    /// Font size of the text in diagram units, so the editor matches it.
    pub size: f32,
    /// Top left corner of the text, in diagram units.
    pub at: Point,
    /// The text element being rewritten, or `None` for new text, made when the draft is committed.
    pub id: Option<ElementId>,
    /// Width of the box being rewritten in diagram units, so the editor covers its old text.
    pub width: f32,
}

/// Whether the label of `element` is written straight on the canvas by a double click: text, ER shapes, table names,
/// free shapes and the label in the middle of a line. Pictures, UML class boxes and the parts drawn from data (lines, labels, groups) are edited elsewhere.
pub(crate) fn editable_in_place(element: &cardinal_core::Element) -> bool {
    let kind = matches!(
        element.kind,
        ElementKind::Text
            | ElementKind::Entity
            | ElementKind::AssociativeEntity
            | ElementKind::Relationship
            | ElementKind::Attribute(_)
            | ElementKind::Table(_)
            | ElementKind::Shape { .. }
            | ElementKind::Line(_)
    );
    kind && element.picture.is_none() && !cardinal_core::uml::is_class_box(element)
}

/// The point halfway along polyline `pts`, where a line's label is drawn.
fn halfway(pts: &[Point]) -> Point {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total / 2.0;
    for w in pts.windows(2) {
        let len = w[0].distance(w[1]);
        if left <= len && len > 0.0 {
            let progress = left / len;
            return Point::new(
                w[0].x + (w[1].x - w[0].x) * progress,
                w[0].y + (w[1].y - w[0].y) * progress,
            );
        }
        left -= len;
    }
    pts.first().copied().unwrap_or_default()
}

/// Where the text of `element` is drawn, in diagram units: a line's label halfway along it, a table's name at its top
/// and any other text over the whole shape.
pub(crate) fn text_place(
    diagram: &cardinal_core::Diagram,
    element: &cardinal_core::Element,
) -> Rect {
    let bounds = element.bounds;
    match element.kind {
        ElementKind::Table(_) => Rect::new(
            bounds.x,
            bounds.y,
            bounds.w,
            cardinal_core::layout::HEADER_H.min(bounds.h),
        ),
        ElementKind::Line(_) => {
            let mid = halfway(&cardinal_core::layout::drawn_route(diagram, element));
            Rect::new(mid.x - 90.0, mid.y - 20.0, 180.0, 40.0)
        }
        _ => bounds,
    }
}

impl Workspace {
    /// Opens the canvas editor over `draft` holding `text`, and focuses it once the click that opened it is done.
    fn open_text(
        &mut self,
        draft: TextDraft,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.commit_text(cx);
        self.panes.text_draft = Some(draft);
        let text = text.to_string();
        self.panes
            .text_input
            .update(cx, |s, cx| s.set_value(text, window, cx));
        // Deferred: the click that opened the editor would hand focus back to the canvas.
        cx.defer_in(window, |this, window, cx| {
            this.panes
                .text_input
                .update(cx, |s, cx| s.focus(window, cx));
        });
        cx.notify();
    }

    /// Starts new bare text with its top left corner at `point`, as Excalidraw's text tool does.
    pub(crate) fn write_text_at(
        &mut self,
        point: Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc() else { return };
        let draft = TextDraft {
            doc: doc.id,
            model: doc.active_model.clone(),
            size: 12.0,
            at: point,
            id: None,
            width: 0.0,
        };
        self.open_text(draft, "", window, cx);
    }

    /// Opens the canvas editor over the label of element `id`. Returns false, doing nothing, when its text isn't
    /// written on the canvas (see [`editable_in_place`]).
    pub(crate) fn edit_text_of(
        &mut self,
        id: ElementId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(doc) = self.doc() else { return false };
        let Some(element) = doc
            .diagram
            .get(id)
            .filter(|e| editable_in_place(e) && !e.locked)
        else {
            return false;
        };
        let size = element.style.font.as_ref().map_or(12.0, |f| f.size);
        let bounds = element.bounds;
        let (at, width, size) = match element.kind {
            ElementKind::Text => (Point::new(bounds.x, bounds.y), bounds.w, size),
            ElementKind::Table(_) => (Point::new(bounds.x, bounds.y + 2.0), bounds.w, size),
            ElementKind::Line(_) => {
                let mid = halfway(&cardinal_core::layout::drawn_route(&doc.diagram, element));
                (Point::new(mid.x - 90.0, mid.y - 20.0), 180.0, 11.5)
            }
            _ => {
                let top = bounds.y + ((bounds.h - size * 1.5) / 2.0).max(0.0);
                (Point::new(bounds.x, top), bounds.w, size)
            }
        };
        let draft = TextDraft {
            doc: doc.id,
            model: doc.active_model.clone(),
            size,
            at,
            id: Some(id),
            width,
        };
        let text = element.text.clone();
        self.open_text(draft, &text, window, cx);
        true
    }

    /// Closes the canvas editor and keeps what was written, as one undo step.
    ///
    /// New text becomes a bare text element sized to fit, unless nothing was written. Rewritten bare text is resized to
    /// fit and removed when it was emptied; a note keeps its box.
    pub(crate) fn commit_text(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.panes.text_draft.take() else {
            return;
        };
        let text = self
            .panes
            .text_input
            .read(cx)
            .value()
            .trim_end()
            .to_string();
        let Some(doc) = self
            .docs
            .iter_mut()
            .find(|d| d.id == draft.doc && d.active_model == draft.model)
        else {
            return;
        };
        let layer = doc.layer.filter(|_| !doc.diagram.layers.is_empty());
        let blank = text.trim().is_empty();
        let fit = |element: &mut cardinal_core::Element| {
            let size = element.style.font.as_ref().map_or(12.0, |f| f.size);
            let (w, h) = edit::text_size(&element.text, size);
            element.bounds = Rect::new(element.bounds.x, element.bounds.y, w, h);
        };
        match draft.id {
            None if blank => {}
            None => {
                let mut made = None;
                doc.edit(tr!("canvas.edit.write_text"), |diagram| {
                    let id = edit::create(diagram, ElementKind::Text, draft.at);
                    if let Some(element) = diagram.get_mut(id) {
                        element.text = text.clone();
                        element.layer = layer;
                        element.bounds.x = draft.at.x;
                        element.bounds.y = draft.at.y;
                        cardinal_core::extra::TextBox::None.store(&mut element.extra);
                        fit(element);
                    }
                    diagram.adopt(&[id]);
                    made = Some(id);
                });
                doc.select(made.into_iter().collect());
            }
            Some(id) => {
                let Some(current) = doc.diagram.get(id) else {
                    return;
                };
                if current.text == text {
                    cx.notify();
                    return;
                }
                let bare = edit::bare_text(&doc.diagram, current);
                doc.edit(tr!("canvas.edit.write_text"), |diagram| {
                    if bare && blank {
                        edit::delete(diagram, &[id]);
                        return;
                    }
                    if let Some(element) = diagram.get_mut(id) {
                        element.set_text(text.clone());
                        if bare {
                            fit(element);
                        }
                    }
                });
            }
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// The editor of the text being written, over the canvas where the text goes; Escape or a click elsewhere keeps it.
    pub(crate) fn render_text_edit(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let draft = self.panes.text_draft.as_ref()?;
        let doc = self
            .doc()
            .filter(|d| d.id == draft.doc && d.active_model == draft.model)?;
        let zoom = doc.zoom;
        let (x, y) = (doc.ox + draft.at.x * zoom, doc.oy + draft.at.y * zoom);
        Some(
            crate::workspace::actions::shield_canvas_keys(div())
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px((draft.width * zoom).max(MIN_EDITOR_W)))
                .rounded(ui::radius(ui::Component::Chip))
                .bg(tokens.sheet)
                .border_1()
                .border_color(tokens.accent)
                .text_color(tokens.ink)
                .text_size(px(draft.size * zoom))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                    this.canvas_focus.focus(window, cx);
                    this.commit_text(cx);
                }))
                .child(
                    ui::inline_textarea(&self.panes.text_input).aria_label(tr!("canvas.text_edit")),
                )
                .into_any_element(),
        )
    }
}
