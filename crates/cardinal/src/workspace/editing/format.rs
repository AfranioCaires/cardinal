use super::*;
use cardinal_i18n::tr;
use std::ops::Range;

use cardinal_core::{Color, ElementId, Flag, TextAlign};
use cardinal_editor::format::{self, Format};
use gpui::{App, Context};

pub(crate) use cardinal_editor::format::TextLook;

impl Workspace {
    /// The elements whose text the formatting controls change, each with a byte range of its text: the stretch
    /// selected in the name box when one element is selected, or else the whole text of every selected element.
    fn format_targets(&self, cx: &App) -> Vec<(ElementId, Range<usize>)> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let stretch = match doc.selection.as_slice() {
            [id] => doc
                .diagram
                .get(*id)
                .and_then(|element| self.inspector.name_selection(&element.text, cx)),
            _ => None,
        };
        format::targets(&doc.diagram, &doc.selection, stretch)
    }

    /// The look the formatting controls show, or `None` when nothing selected has text to format.
    pub(crate) fn text_look(&self, cx: &App) -> Option<TextLook> {
        let targets = self.format_targets(cx);
        format::look(&self.doc()?.diagram, &targets)
    }

    fn format_with(&mut self, cx: &mut Context<Self>, how: Format) {
        let targets = self.format_targets(cx);
        if targets.is_empty() {
            return;
        }
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("workspace.edit.format"), |diagram| {
            format::apply(diagram, &targets, how)
        });
        cx.notify();
    }

    /// Turns `flag` on for the targets, or off when every target already has it.
    pub(crate) fn toggle_format(&mut self, flag: Flag, cx: &mut Context<Self>) {
        self.format_with(cx, Format::Toggle(flag));
    }

    /// Gives the targets text color `color`, or with `highlight` a background behind them; `None` takes it off.
    pub(crate) fn format_color(
        &mut self,
        color: Option<Color>,
        highlight: bool,
        cx: &mut Context<Self>,
    ) {
        let how = if highlight {
            Format::Highlight(color)
        } else {
            Format::Color(color)
        };
        self.format_with(cx, how);
    }

    /// Takes every stretch style off the targets.
    pub(crate) fn clear_format(&mut self, cx: &mut Context<Self>) {
        self.format_with(cx, Format::Clear);
    }

    /// Makes the whole text of the selected elements one size step bigger, or smaller unless `up`.
    pub(crate) fn step_font_size(&mut self, up: bool, cx: &mut Context<Self>) {
        self.format_with(cx, Format::Size(up));
    }

    /// Sets how the label lines of the selected shapes and text boxes sit across them.
    pub(crate) fn set_text_align(&mut self, text_align: TextAlign, cx: &mut Context<Self>) {
        self.format_with(cx, Format::Align(text_align));
    }

    /// Turns wrapping of the labels of the selected shapes and text boxes on or off.
    pub(crate) fn set_text_wrap(&mut self, wrap: bool, cx: &mut Context<Self>) {
        self.format_with(cx, Format::Wrap(wrap));
    }
}
