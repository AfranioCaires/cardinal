//! Writing on a slide: the title and the blocks of its text columns are edited in place, Enter and Backspace work
//! across blocks as in a document, and the notes are written in the box under the slide or in the inspector.

use std::ops::Range;

use cardinal_core::model::{Flag, Mark};
use cardinal_core::paper::{edit as blocks, BlockId, BlockKind};
use cardinal_core::presentation::edit::{self, SlideRegion};
use cardinal_core::presentation::{Presentation, Slide, SlideId};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{Context, Window};

use crate::workspace::Workspace;

/// What text of a slide is being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Title,
    Block(SlideRegion, BlockId),
    Notes,
}

/// The text being written and the presentation as it was when writing started, which its undo step returns to.
pub(crate) struct Writing {
    pub doc: u64,
    pub presentation: ModelId,
    pub slide: SlideId,
    pub target: Target,
    pub before: Presentation,
}

/// The blocks of `region` of `slide`.
pub(crate) fn region_blocks(slide: &Slide, region: SlideRegion) -> &[cardinal_core::paper::Block] {
    match region {
        SlideRegion::Body => &slide.body,
        SlideRegion::Aside => &slide.aside,
    }
}

/// The text of `target` on `slide`, when it has text.
fn text_of(slide: &Slide, target: Target) -> Option<String> {
    match target {
        Target::Title => Some(slide.title.text.clone()),
        Target::Notes => Some(slide.notes.clone()),
        Target::Block(region, block) => region_blocks(slide, region)
            .iter()
            .find(|b| b.id == block)
            .and_then(|b| b.kind.text())
            .map(str::to_string),
    }
}

impl Workspace {
    /// The slide being written, when the writing belongs to the open presentation.
    fn writing_slide(&self) -> Option<(SlideId, Target)> {
        let writing = self.slides.writing.as_ref()?;
        let doc = self.doc()?;
        (doc.id == writing.doc && doc.active_presentation.as_ref() == Some(&writing.presentation))
            .then_some((writing.slide, writing.target))
    }

    /// The target being written in place on the slide shown, if any.
    pub(crate) fn writing_target(&self) -> Option<Target> {
        self.writing_slide()
            .filter(|(slide, target)| Some(*slide) == self.slide_id() && *target != Target::Notes)
            .map(|(_, target)| target)
    }

    /// Starts writing `target` of the slide shown with the caret at byte `caret`, or at its end.
    pub(crate) fn slides_write(
        &mut self,
        target: Target,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.slides_commit(cx);
        let Some(slide) = self.slide_id() else { return };
        let Some(doc) = self.doc() else { return };
        let Some(presentation) = doc.presentation() else {
            return;
        };
        let Some(text) = presentation.slide(slide).and_then(|s| text_of(s, target)) else {
            return;
        };
        let caret = caret.unwrap_or(text.len()).min(text.len());
        let (doc_id, presentation_id, before) =
            (doc.id, presentation.id.clone(), presentation.clone());
        self.slides.selected = Some(slide);
        self.slides.writing = Some(Writing {
            doc: doc_id,
            presentation: presentation_id,
            slide,
            target,
            before,
        });
        match target {
            Target::Title => self.slides.title_input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.set_selected_range(caret..caret, cx);
            }),
            Target::Block(..) => self.slides.block_input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.set_selected_range(caret..caret, cx);
            }),
            Target::Notes => {}
        }
        // Deferred: the click that opened the box would take the focus back.
        cx.defer_in(window, move |this, window, cx| match target {
            Target::Title => this
                .slides
                .title_input
                .update(cx, |state, cx| state.focus(window, cx)),
            Target::Block(..) => this
                .slides
                .block_input
                .update(cx, |state, cx| state.focus(window, cx)),
            Target::Notes => {}
        });
        cx.notify();
    }

    /// Closes the text being written and makes what was written since it opened one undo step.
    pub(crate) fn slides_commit(&mut self, cx: &mut Context<Self>) {
        let Some(writing) = self.slides.writing.take() else {
            return;
        };
        let range = match writing.target {
            Target::Title => self.slides.title_input.read(cx).selected_range(),
            Target::Block(..) => self.slides.block_input.read(cx).selected_range(),
            Target::Notes => 0..0,
        };
        self.slides.last_selection = Some((writing.target, range));
        let label = match writing.target {
            Target::Notes => tr!("slides.edit.notes"),
            Target::Title | Target::Block(..) => tr!("slides.edit.text"),
        };
        if let Some(doc) = self.docs.iter_mut().find(|d| d.id == writing.doc) {
            if doc.active_presentation.as_ref() == Some(&writing.presentation) {
                doc.record_presentation(label, writing.before);
            }
        }
        cx.notify();
    }

    /// Copies the box being written into the slide as it changes.
    pub(crate) fn slides_text_changed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some((slide, target)) = self.writing_slide() else {
            return;
        };
        let value = match target {
            Target::Title => self.slides.title_input.read(cx).value(),
            Target::Block(..) => self.slides.block_input.read(cx).value(),
            Target::Notes => return,
        }
        .to_string();
        let current = self
            .presentation()
            .and_then(|p| p.slide(slide))
            .and_then(|s| text_of(s, target));
        if current.as_deref() == Some(value.as_str()) {
            return;
        }
        let Some(doc) = self.doc_mut() else { return };
        doc.presentation_live(|presentation| match target {
            Target::Title => edit::set_title_text(presentation, slide, &value),
            Target::Block(region, block) => {
                edit::edit_blocks(presentation, slide, region, |list| {
                    blocks::set_text(list, block, &value)
                })
                .unwrap_or(false)
            }
            Target::Notes => false,
        });
        cx.notify();
    }

    /// Copies one of the two notes boxes, the one in the inspector when `side`, into the slide shown and into the
    /// other box. The first change opens an undo step that closes when the box loses the focus.
    pub(crate) fn slides_notes_changed(
        &mut self,
        side: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (source, other) = if side {
            (&self.slides.side_notes_input, &self.slides.notes_input)
        } else {
            (&self.slides.notes_input, &self.slides.side_notes_input)
        };
        let (value, other) = (source.read(cx).value().to_string(), other.clone());
        let Some(slide) = self.slide_id() else { return };
        let current = self
            .presentation()
            .and_then(|p| p.slide(slide))
            .map(|s| s.notes.clone());
        if current.as_deref() == Some(value.as_str()) {
            return;
        }
        if self.writing_slide() != Some((slide, Target::Notes)) {
            self.slides_commit(cx);
            let Some(doc) = self.doc() else { return };
            let Some(presentation) = doc.presentation() else {
                return;
            };
            self.slides.writing = Some(Writing {
                doc: doc.id,
                presentation: presentation.id.clone(),
                slide,
                target: Target::Notes,
                before: presentation.clone(),
            });
        }
        if let Some(doc) = self.doc_mut() {
            doc.presentation_live(|presentation| edit::set_notes(presentation, slide, &value));
        }
        other.update(cx, |state, cx| state.set_value(value, window, cx));
        cx.notify();
    }

    /// Enter in a block: splits it at the caret and goes on writing the new one. A code block keeps the line break.
    /// Returns whether Enter was used.
    pub(crate) fn slides_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((slide, Target::Block(region, block))) = self.writing_slide() else {
            return false;
        };
        let code = self
            .presentation()
            .and_then(|p| p.slide(slide))
            .and_then(|s| region_blocks(s, region).iter().find(|b| b.id == block))
            .is_some_and(|b| matches!(b.kind, BlockKind::Code { .. }));
        if code {
            return false;
        }
        let caret = self.slides.block_input.read(cx).cursor();
        let next = self
            .slides_step(tr!("slides.edit.split"), |presentation| {
                edit::edit_blocks(presentation, slide, region, |list| {
                    blocks::split(list, block, caret)
                })
            })
            .flatten()
            .flatten();
        if let Some(next) = next {
            self.slides_write(Target::Block(region, next), Some(0), window, cx);
        }
        true
    }

    /// Backspace at the start of a block joins it to the block before it. Returns whether Backspace was used.
    pub(crate) fn slides_backspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((slide, Target::Block(region, block))) = self.writing_slide() else {
            return false;
        };
        if self.slides.block_input.read(cx).selected_range() != (0..0) {
            return false;
        }
        let joined = self
            .slides_step(tr!("slides.edit.merge"), |presentation| {
                edit::edit_blocks(presentation, slide, region, |list| {
                    blocks::merge_with_previous(list, block)
                })
            })
            .flatten()
            .flatten();
        match joined {
            Some((previous, caret)) => {
                self.slides_write(Target::Block(region, previous), Some(caret), window, cx)
            }
            // Nothing to join: keep writing the same block.
            None => self.slides_write(Target::Block(region, block), Some(0), window, cx),
        }
        true
    }

    /// Starts writing in text column `region` of the slide shown: its last block, or a new paragraph when it has
    /// none.
    pub(crate) fn slides_write_region(
        &mut self,
        region: SlideRegion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(slide) = self.slide_id() else { return };
        let last = self
            .presentation()
            .and_then(|p| p.slide(slide))
            .and_then(|s| region_blocks(s, region).last())
            .filter(|b| b.kind.is_text())
            .map(|b| b.id);
        let block = match last {
            Some(block) => Some(block),
            None => self
                .slides_step(tr!("slides.edit.text"), |presentation| {
                    edit::edit_blocks(presentation, slide, region, |list| {
                        let after = list.last().map(|b| b.id);
                        blocks::insert_block(list, after, BlockKind::paragraph(""))
                    })
                })
                .flatten(),
        };
        if let Some(block) = block {
            self.slides_write(Target::Block(region, block), None, window, cx);
        }
    }

    /// Turns `flag` on or off over the text selected in the title or block being written, or last written.
    pub(crate) fn slides_mark(&mut self, flag: Flag, cx: &mut Context<Self>) {
        self.slides_commit(cx);
        let Some(slide) = self.slide_id() else { return };
        let Some((target, range)) = self.slides.last_selection.clone() else {
            return;
        };
        if range.is_empty() {
            return;
        }
        let Some(on) = self.marked(slide, target, range.clone(), flag) else {
            return;
        };
        let mark = Mark::Set(flag, !on);
        self.slides_step(tr!("slides.edit.style"), |presentation| match target {
            Target::Title => edit::mark_title(presentation, slide, range, mark),
            Target::Block(region, block) => {
                edit::edit_blocks(presentation, slide, region, |list| {
                    blocks::mark(list, block, range, mark)
                })
                .unwrap_or(false)
            }
            Target::Notes => false,
        });
        cx.notify();
    }

    /// Whether the text the toolbar's marks apply to has `flag` all over: the selection in the box being written,
    /// else the one last written.
    pub(crate) fn slides_mark_on(&self, flag: Flag, cx: &gpui::App) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        let selection = match self.writing_target() {
            Some(Target::Title) => Some((
                Target::Title,
                self.slides.title_input.read(cx).selected_range(),
            )),
            Some(target @ Target::Block(..)) => {
                Some((target, self.slides.block_input.read(cx).selected_range()))
            }
            Some(Target::Notes) | None => self.slides.last_selection.clone(),
        };
        let Some((target, range)) = selection else {
            return false;
        };
        self.marked(slide, target, range, flag).unwrap_or(false)
    }

    /// Whether all of `range` of `target` already has `flag`.
    fn marked(
        &self,
        slide: SlideId,
        target: Target,
        range: Range<usize>,
        flag: Flag,
    ) -> Option<bool> {
        let slide = self.presentation()?.slide(slide)?;
        let text = match target {
            Target::Title => &slide.title,
            Target::Block(region, block) => region_blocks(slide, region)
                .iter()
                .find(|b| b.id == block)?
                .kind
                .rich()?,
            Target::Notes => return None,
        };
        Some(text.has(range, flag, false))
    }
}
