//! The slide editor, drawn in place of the canvas when the open document shows a presentation: the filmstrip of
//! numbered thumbnails on the left ([`filmstrip`]), the selected slide at fit zoom with its notes under it
//! ([`stage`]), and the inspector with the Slide, Notes and Transition tabs in the side panel ([`inspector`]).
//!
//! Every slide is laid out by `cardinal_core::presentation::place`, the same regions the PDF and the PowerPoint file
//! use ([`export`]). Text is written in place ([`text`]): typing changes the presentation through
//! `Document::presentation_live` and becomes one undo step when the text is left; every other change is one step of
//! `Document::edit_presentation`. "Present" shows the slides one by one over the whole window ([`show`]), and
//! presenter mode adds the presenter's view and the audience's screen ([`presenter`]).

mod export;
mod filmstrip;
mod inspector;
mod presenter;
mod show;
mod stage;
#[cfg(test)]
mod tests;
mod text;

use crate::theme::tokens::{inset, space};
use crate::ui;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use cardinal_core::presentation::{edit, Presentation, SlideId, SlideLayout};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Bounds, Context, Entity, FocusHandle, Pixels, SharedString,
    Size, Subscription, Window,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};

use crate::theme::Tokens;
use crate::workspace::{Tone, Workspace};

/// Room left at the toolbar's right end for the hidden side area's reopen button.
const SIDE_REOPEN_ROOM: f32 = 40.0;

pub(crate) use export::{slides_markup_on_screen, SlidesFormat};
pub(crate) use show::Show;

/// The tabs of the inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Slide,
    Notes,
    Transition,
}

/// Editor state of the slide view, kept on the workspace so it survives tab switches.
pub struct SlidesState {
    /// The slide shown large; the first one when it names none of the open presentation.
    pub(crate) selected: Option<SlideId>,
    /// The reveal step previewed: the parts of the later steps are drawn faded.
    pub(crate) step: Option<usize>,
    pub(crate) tab: Tab,
    /// The text being written in place, and the presentation as it was when writing started.
    pub(crate) writing: Option<text::Writing>,
    /// The text last written and the selection in it when its box closed, which the toolbar's marks apply to.
    pub(crate) last_selection: Option<(text::Target, std::ops::Range<usize>)>,
    pub(crate) title_input: Entity<InputState>,
    pub(crate) block_input: Entity<TextareaState>,
    /// The notes under the slide and in the Notes tab: two boxes over the same text.
    pub(crate) notes_input: Entity<TextareaState>,
    pub(crate) side_notes_input: Entity<TextareaState>,
    pub(crate) side_title_input: Entity<InputState>,
    pub(crate) duration_input: Entity<InputState>,
    /// The document, presentation and slide the inspector's boxes were filled from.
    pub(crate) synced: Option<(u64, ModelId, SlideId)>,
    /// Where a dragged thumbnail would land, as a position in showing order.
    pub(crate) drop_at: Option<usize>,
    /// Whether the grid of layouts under the filmstrip's "+" is open.
    pub(crate) layout_picker: bool,
    /// The slide whose thumbnail is being dragged.
    pub(crate) dragging: Option<SlideId>,
    /// Where each thumbnail was drawn in the last frame, for finding where a dragged one lands.
    pub(crate) thumb_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    /// The size of the area the slide is fitted in, from the last frame.
    pub(crate) stage_size: Rc<Cell<Size<Pixels>>>,
    /// The area of the diagram being chosen on the slide, while the inspector's "chosen area" is on.
    pub(crate) cropping: Option<stage::Cropping>,
    /// The diagrams drawn for the slides of the current revision.
    pub(crate) art: stage::ArtCache,
    pub(crate) show: Option<Show>,
    pub(crate) export: Option<export::ExportJob>,
    /// Focus of the slide view when no text is being written, so undo reaches the presentation.
    pub focus: FocusHandle,
    pub(crate) show_focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl SlidesState {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let title_input = cx.new(|cx| InputState::new(window, cx));
        let block_input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 40));
        let notes_input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8));
        let side_notes_input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(12, 24));
        let side_title_input = cx.new(|cx| InputState::new(window, cx));
        let duration_input = cx.new(|cx| InputState::new(window, cx).placeholder("0:00"));
        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(
            &title_input,
            window,
            |this: &mut Workspace, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.slides_text_changed(window, cx),
                InputEvent::PressEnter { .. } | InputEvent::Blur => this.slides_commit(cx),
                _ => {}
            },
        ));
        subs.push(cx.subscribe_in(
            &block_input,
            window,
            |this: &mut Workspace, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.slides_text_changed(window, cx),
                InputEvent::Blur => this.slides_commit(cx),
                _ => {}
            },
        ));
        for (input, side) in [(&notes_input, false), (&side_notes_input, true)] {
            subs.push(cx.subscribe_in(
                input,
                window,
                move |this: &mut Workspace, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.slides_notes_changed(side, window, cx),
                    InputEvent::Blur => this.slides_commit(cx),
                    _ => {}
                },
            ));
        }
        for (input, field) in [
            (&side_title_input, inspector::Field::Title),
            (&duration_input, inspector::Field::Duration),
        ] {
            subs.push(cx.subscribe(
                input,
                move |this: &mut Workspace, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        this.slides_field_done(field, cx);
                    }
                },
            ));
        }
        Self {
            selected: None,
            step: None,
            tab: Tab::default(),
            writing: None,
            last_selection: None,
            title_input,
            block_input,
            notes_input,
            side_notes_input,
            side_title_input,
            duration_input,
            synced: None,
            drop_at: None,
            layout_picker: false,
            dragging: None,
            thumb_bounds: Rc::default(),
            stage_size: Rc::default(),
            cropping: None,
            art: stage::ArtCache::default(),
            show: None,
            export: None,
            focus: cx.focus_handle(),
            show_focus: cx.focus_handle(),
            _subs: subs,
        }
    }
}

/// The slide of `presentation` named `selected`, or its first one when `selected` names none.
pub(crate) fn shown_slide(
    presentation: &Presentation,
    selected: Option<SlideId>,
) -> Option<SlideId> {
    selected
        .filter(|id| presentation.slide(*id).is_some())
        .or_else(|| presentation.slides.first().map(|s| s.id))
}

impl Workspace {
    /// Whether the editor shows a presentation instead of the canvas.
    pub(crate) fn slides_open(&self) -> bool {
        self.doc().is_some_and(|d| d.active_presentation.is_some())
    }

    /// The open presentation.
    pub(crate) fn presentation(&self) -> Option<&Presentation> {
        self.doc()?.presentation()
    }

    /// The slide shown large, by id.
    pub(crate) fn slide_id(&self) -> Option<SlideId> {
        shown_slide(self.presentation()?, self.slides.selected)
    }

    /// The position of the slide shown large.
    pub(crate) fn slide_index(&self) -> Option<usize> {
        self.presentation()?.index_of(self.slide_id()?)
    }

    /// Opens presentation `id` of the active document in the editor.
    pub fn open_presentation(&mut self, id: &ModelId, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        self.paper_commit(cx);
        self.slides_commit(cx);
        let Some(doc) = self.doc_mut() else { return };
        if doc.open_presentation(id) {
            self.slides_reset();
            self.after_switch(cx);
        }
    }

    /// Adds an empty presentation with one title slide to the active document's project and opens it.
    pub fn add_presentation(&mut self, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        self.paper_commit(cx);
        self.slides_commit(cx);
        let Some(doc) = self.doc_mut() else { return };
        let mut presentation = Presentation::new(ModelId::default(), tr!("slides.untitled"));
        edit::add_slide(&mut presentation, 0, SlideLayout::Title);
        doc.add_presentation(presentation);
        self.slides_reset();
        self.say(crate::workspace::said!(tr!("slides.added")), Tone::Info);
        self.after_switch(cx);
    }

    /// Forgets the selection and the views tied to the presentation that was open.
    fn slides_reset(&mut self) {
        self.slides.selected = None;
        self.slides.step = None;
        self.slides.synced = None;
        self.slides.cropping = None;
        self.slides.drop_at = None;
    }

    /// Asks for confirmation, then removes the open presentation; the last thing in a project stays.
    pub(crate) fn remove_open_presentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(presentation) = doc.presentation() else {
            return;
        };
        let project = doc.project_ref();
        if project.models.len() + project.papers.len() + project.presentations.len() < 2 {
            self.say(crate::workspace::said!(tr!("paper.last")), Tone::Info);
            cx.notify();
            return;
        }
        let (id, name) = (presentation.id.clone(), presentation.name.clone());
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("shell.model_remove_title", name = name),
            tr!("slides.remove_detail").to_string(),
            vec![
                (tr!("shell.remove"), crate::ui::Kind::Danger),
                (tr!("shell.cancel"), crate::ui::Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice != 0 {
                    return;
                }
                this.slides_commit(cx);
                if let Some(doc) = this.doc_mut() {
                    doc.remove_presentation(&id);
                }
                this.slides_reset();
                this.say(
                    crate::workspace::said!(tr!("shell.model_removed", name = name)),
                    Tone::Ok,
                );
                this.after_switch(cx);
            },
        );
        self.ask(confirm, window, cx);
    }

    /// Applies one change to the open presentation as one undo step that also holds the text being written.
    pub(crate) fn slides_step<R>(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut Presentation) -> R,
    ) -> Option<R> {
        let before = self.slides.writing.take().map(|w| w.before);
        let doc = self.doc_mut()?;
        match before {
            Some(before) => {
                let result = doc.presentation_live(change)?;
                doc.record_presentation(label, before);
                Some(result)
            }
            None => doc.edit_presentation(label, change),
        }
    }

    /// Selects slide `slide`, closing the text being written.
    pub(crate) fn select_slide(&mut self, slide: SlideId, cx: &mut Context<Self>) {
        self.slides_commit(cx);
        if self.slides.selected != Some(slide) {
            self.slides.step = None;
            self.slides.cropping = None;
        }
        self.slides.selected = Some(slide);
        cx.notify();
    }

    /// Adds a slide of `layout` after the one shown, selects it and shows it.
    pub(crate) fn add_slide(&mut self, layout: SlideLayout, cx: &mut Context<Self>) {
        let at = self.slide_index().map_or(usize::MAX, |index| index + 1);
        let added = self.slides_step(tr!("slides.edit.add"), |presentation| {
            edit::add_slide(presentation, at, layout)
        });
        if let Some(slide) = added {
            self.select_slide(slide, cx);
        }
    }

    /// Puts a copy of the slide shown right after it and shows the copy.
    pub(crate) fn duplicate_slide(&mut self, cx: &mut Context<Self>) {
        let Some(slide) = self.slide_id() else { return };
        let copy = self
            .slides_step(tr!("slides.edit.duplicate"), |presentation| {
                edit::duplicate_slide(presentation, slide)
            })
            .flatten();
        if let Some(copy) = copy {
            self.select_slide(copy, cx);
        }
    }

    /// Removes the slide shown and shows the one that took its place.
    pub(crate) fn remove_slide(&mut self, cx: &mut Context<Self>) {
        let (Some(slide), Some(index)) = (self.slide_id(), self.slide_index()) else {
            return;
        };
        self.slides_step(tr!("slides.edit.remove"), |presentation| {
            edit::remove_slide(presentation, slide)
        });
        let next = self.presentation().and_then(|p| {
            p.slides
                .get(index)
                .or_else(|| p.slides.last())
                .map(|s| s.id)
        });
        self.slides.selected = next;
        self.slides.step = None;
        cx.notify();
    }

    /// Moves slide `slide` to position `to` in showing order, counted before the move.
    pub(crate) fn move_slide(&mut self, slide: SlideId, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.presentation().and_then(|p| p.index_of(slide)) else {
            return;
        };
        let target = if to > from { to - 1 } else { to };
        if target != from {
            self.slides_step(tr!("slides.edit.move"), |presentation| {
                edit::move_slide(presentation, slide, target)
            });
        }
        self.slides.drop_at = None;
        self.select_slide(slide, cx);
    }

    /// The slide view: the toolbar row over the filmstrip and the slide with its notes.
    pub(crate) fn render_slides(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.slides_sync(window, cx);
        let toolbar = self.render_slides_toolbar(tokens, cx);
        let filmstrip = self.render_filmstrip(tokens, window, cx);
        let stage = self.render_stage(tokens, cx);
        div()
            .id("slides")
            .key_context("Slides")
            .track_focus(&self.slides.focus)
            .relative()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .child(filmstrip)
                    .child(stage),
            )
            .into_any_element()
    }

    /// The toolbar row over the slide: the layout of the slide shown, then bold, italic and underline for the text
    /// being written, pressed where it already has them, and the zoom on the right.
    fn render_slides_toolbar(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        use crate::paper::toolbar::{divider, dropdown, tool};
        use cardinal_core::model::Flag;
        use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
        use gpui_component::Disableable as _;
        use gpui_kit_assets::IconName;

        let current = self
            .presentation()
            .zip(self.slide_id())
            .and_then(|(p, id)| p.slide(id))
            .map(|s| s.layout);
        let workspace = cx.entity().downgrade();
        let layout = dropdown(
            tokens,
            "slides-toolbar-layout",
            tr!("slides.layout.label"),
            div()
                .text_color(tokens.text)
                .child(current.map_or("", SlideLayout::label))
                .into_any_element(),
        )
        .disabled(current.is_none())
        .dropdown_menu(move |menu, _, _| {
            SlideLayout::ALL.into_iter().fold(menu, |menu, layout| {
                let workspace = workspace.clone();
                menu.item(
                    PopupMenuItem::new(layout.label())
                        .checked(Some(layout) == current)
                        .on_click(move |_, _, cx| {
                            if let Some(workspace) = workspace.upgrade() {
                                workspace.update(cx, |this, cx| this.slides_set_layout(layout, cx));
                            }
                        }),
                )
            })
        });
        let marking = self.writing_target().is_some() || self.slides.last_selection.is_some();
        let flags = [
            (Flag::Bold, IconName::Bold, tr!("paper.mark.bold")),
            (Flag::Italic, IconName::Italic, tr!("paper.mark.italic")),
            (
                Flag::Underline,
                IconName::Underline,
                tr!("paper.mark.underline"),
            ),
        ]
        .map(|(flag, icon, name)| {
            tool(
                tokens,
                SharedString::from(format!("slides-{name}")),
                icon,
                marking && self.slides_mark_on(flag, cx),
            )
            .disabled(!marking)
            .tooltip(name)
            .on_click(cx.listener(move |this, _, _, cx| this.slides_mark(flag, cx)))
        });
        div()
            .id("slides-toolbar")
            .h(px(40.0))
            .flex_none()
            .pl(px(inset::CONTROL))
            // A hidden side area leaves its reopen button over the right end of this row.
            .pr(px(if self.settings.side_hidden {
                SIDE_REOPEN_ROOM
            } else {
                inset::CONTROL
            }))
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .bg(tokens.chrome)
            .border_b_1()
            .border_color(tokens.hairline)
            .overflow_hidden()
            .child(layout)
            .child(divider(tokens))
            .children(flags)
            .child(div().flex_1())
            .child(
                div()
                    .pr(px(inset::CONTROL))
                    .font_family(crate::theme::MONO_FONT)
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(format!(
                        "{:.0}%",
                        self.stage_zoom() * 100.0
                    ))),
            )
            .into_any_element()
    }
}
