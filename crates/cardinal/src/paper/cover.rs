//! The cover's texts changed right where the page draws them: a click on the title, the code, the version, the date
//! or the figure opens a box over it, and a click on the status opens its choices there.

use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use cardinal_paper::{CoverField, CoverKey};
use gpui::{div, prelude::*, px, AnyElement, Context, MouseButton, SharedString, Styled, Window};
use gpui_component::input::Escape;
use gpui_component::menu::DropdownMenu as _;

use super::props::Field;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Room around a cover text that still takes its click, in screen pixels.
const PAD: f32 = 4.0;
/// The narrowest box a cover text is typed in, so a short code still has room to grow.
const EDITOR_MIN_W: f32 = 160.0;
/// The smallest type a cover text is typed in, in points, for a text whose size the cover did not give.
const MIN_SIZE: f32 = 9.0;
/// Line height of the typed text, as a fraction of its size: about what the looks set a wrapped title in.
const LEADING: f32 = 1.2;

/// The cover text being typed over: which one, where the cover draws it, and in which paper.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CoverEdit {
    pub key: CoverKey,
    /// The field's place among the layout's cover fields.
    pub at: usize,
    doc: u64,
    paper: ModelId,
}

/// The paper property a cover text is, or `None` for the status, which is picked rather than typed.
fn field_of(key: CoverKey) -> Option<Field> {
    match key {
        CoverKey::Title => Some(Field::Name),
        CoverKey::Code => Some(Field::Code),
        CoverKey::Version => Some(Field::Version),
        CoverKey::Date => Some(Field::Date),
        CoverKey::Highlight => Some(Field::Highlight),
        CoverKey::Status => None,
    }
}

/// What the box over cover text `key` reads in words, for a screen reader.
fn label_of(key: CoverKey) -> SharedString {
    SharedString::from(match key {
        CoverKey::Title => tr!("paper.props.name"),
        CoverKey::Code => tr!("paper.props.code"),
        CoverKey::Version => tr!("paper.props.version"),
        CoverKey::Date => tr!("paper.props.date"),
        CoverKey::Status => tr!("paper.props.status"),
        CoverKey::Highlight => tr!("paper.props.highlight"),
    })
}

impl Workspace {
    /// What cover text `key` shows now: the paper's own value, or what the cover prints in its place when it has none.
    fn cover_text(&self, key: CoverKey) -> String {
        let Some(paper) = self.doc().and_then(|d| d.paper()) else {
            return String::new();
        };
        let props = &paper.props;
        let first = |texts: &[&String]| {
            texts
                .iter()
                .map(|text| text.trim())
                .find(|text| !text.is_empty())
                .unwrap_or_default()
                .to_string()
        };
        match key {
            CoverKey::Title => paper.name.clone(),
            CoverKey::Code => props.code.clone(),
            CoverKey::Version => props.version.clone(),
            CoverKey::Date if props.date.is_empty() => super::today_label(),
            CoverKey::Date => props.date.clone(),
            CoverKey::Highlight => first(&[&props.highlight, &props.code, &paper.name]),
            CoverKey::Status => super::status_label(props.status).to_string(),
        }
    }

    /// Opens the box over the cover's field `at`, holding what it shows, with the text selected.
    pub(crate) fn paper_cover_edit(
        &mut self,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self
            .current_layout()
            .and_then(|l| l.covers.get(at))
            .copied()
        else {
            return;
        };
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.active_paper.clone() else {
            return;
        };
        if field_of(field.key).is_none() {
            return;
        }
        let edit = CoverEdit {
            key: field.key,
            at,
            doc: doc.id,
            paper,
        };
        self.paper_commit(cx);
        let value = self.cover_text(field.key);
        self.paper.cover_edit = Some(edit);
        self.paper.cover_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        cx.notify();
    }

    /// Takes what was typed over the cover into the paper, as one undo step when it changed.
    pub(crate) fn paper_cover_done(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.paper.cover_edit.take() else {
            return;
        };
        cx.notify();
        let same_paper = self
            .doc()
            .is_some_and(|d| d.id == edit.doc && d.active_paper.as_ref() == Some(&edit.paper));
        let Some(field) = field_of(edit.key).filter(|_| same_paper) else {
            return;
        };
        let typed = self.paper.cover_input.read(cx).value().to_string();
        let value = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        if value == self.cover_text(edit.key) {
            return;
        }
        self.set_paper_field(field, value, cx);
    }

    /// Closes the box over the cover and leaves the paper as it was.
    pub(crate) fn paper_cover_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paper.cover_edit = None;
        self.paper.focus.focus(window, cx);
        cx.notify();
    }

    /// The cover texts drawn on page `page`, `page_w` points wide, at `scale` screen pixels per point, each taking its
    /// click, and the box of the one being typed over.
    pub(super) fn render_cover_fields(
        &self,
        page: usize,
        page_w: f32,
        scale: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(layout) = self.current_layout() else {
            return Vec::new();
        };
        let status = self
            .doc()
            .and_then(|d| d.paper())
            .map(|p| p.props.status)
            .unwrap_or_default();
        let editing = self.paper.cover_edit.as_ref().map(|e| e.at);
        let right = layout.text_right(page).unwrap_or(page_w);
        layout
            .covers
            .iter()
            .enumerate()
            .filter(|(_, field)| field.page == page)
            .map(|(at, field)| {
                if editing == Some(at) {
                    return self.render_cover_editor(field, (right, page_w), scale, tokens, cx);
                }
                let (left, top) = (field.x * scale - PAD, field.y * scale - PAD);
                let (w, h) = (field.w * scale + 2.0 * PAD, field.h * scale + 2.0 * PAD);
                let id = SharedString::from(format!("paper-cover-{}-{at}", field.key.slug()));
                let button = ui::card_button(id, tokens, cx)
                    .size_full()
                    .p_0()
                    .accessibility_label(label_of(field.key));
                let button = if field.key == CoverKey::Status {
                    let workspace = cx.entity().downgrade();
                    button
                        .dropdown_menu(move |popup, _, _| {
                            super::props::status_menu(popup, status, workspace.clone())
                        })
                        .into_any_element()
                } else {
                    button
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.paper_cover_edit(at, window, cx)
                        }))
                        .into_any_element()
                };
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(w))
                    .h(px(h))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(button)
                    .into_any_element()
            })
            .collect()
    }

    /// The box a cover text is typed in, over the text and in its size, reaching the right edge of the text column
    /// (`right`, in points, on a page `page_w` wide) so it wraps where the page would, and kept on the page.
    fn render_cover_editor(
        &self,
        field: &CoverField,
        (right, page_w): (f32, f32),
        scale: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let w = (field.w.max(right - field.x) * scale + 2.0 * PAD).max(EDITOR_MIN_W);
        let left = (field.x * scale - PAD).min(page_w * scale - w).max(0.0);
        let strong = matches!(field.key, CoverKey::Title | CoverKey::Highlight);
        let size = field.size.max(MIN_SIZE) * scale;
        div()
            .absolute()
            .left(px(left))
            .top(px(field.y * scale - PAD))
            .w(px(w))
            .min_h(px(field.h * scale + 2.0 * PAD))
            .px(px(PAD))
            .flex()
            .items_center()
            .rounded(ui::radius(ui::Component::Chip))
            .bg(super::sheet(tokens))
            .border_1()
            .border_color(tokens.accent)
            .text_color(tokens.text)
            .when(strong, |editor| {
                editor.font_weight(gpui::FontWeight::SEMIBOLD)
            })
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.paper_cover_cancel(window, cx);
                cx.stop_propagation();
            }))
            .child(
                ui::inline_textarea_sized(&self.paper.cover_input, size, LEADING)
                    .w_full()
                    .aria_label(label_of(field.key)),
            )
            .into_any_element()
    }
}
