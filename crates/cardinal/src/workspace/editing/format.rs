use super::*;
use cardinal_i18n::tr;
use std::ops::Range;

use cardinal_core::{Color, Element, ElementId, ElementKind, Flag, Font, Mark, TextAlign};
use gpui::{App, Context};

use crate::render::scene::label_is_bold;

/// Font sizes the size buttons step through, within what the canvas draws.
const SIZES: [f32; 14] = [
    8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0,
];

/// What the formatting controls show: the look of the text they would change, read from the first target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextLook {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<Color>,
    pub size: f32,
    pub align: Option<TextAlign>,
    /// Whether every shape and text box targeted wraps its label to its width.
    pub wrap: bool,
    /// Whether the controls act on a stretch picked in the name box rather than on whole texts.
    pub stretch: bool,
    /// Whether the alignment buttons apply, see [`alignable`].
    pub alignable: bool,
}

/// Whether the text of `element` can be formatted: anything drawn with a label of its own, which leaves out
/// cardinalities, groups, tables, legends and class boxes, whose text is laid out in parts.
pub(crate) fn formattable(element: &Element) -> bool {
    match &element.kind {
        ElementKind::Cardinality(_)
        | ElementKind::Group
        | ElementKind::Table(_)
        | ElementKind::Legend { .. }
        | ElementKind::Specialization(_)
        | ElementKind::Union(_) => false,
        ElementKind::Line(_) => !element.text.is_empty(),
        _ => !cardinal_core::uml::is_class_box(element),
    }
}

/// Whether the alignment buttons apply to `element`: free shapes and text boxes.
pub(crate) fn alignable(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Text | ElementKind::Shape { .. })
}

fn flag_base(element: &Element, flag: Flag) -> bool {
    match flag {
        Flag::Bold => label_is_bold(element),
        Flag::Italic => element.style.font.as_ref().is_some_and(|f| f.italic),
        Flag::Underline | Flag::Strike => false,
    }
}

fn has(element: &Element, range: Range<usize>, flag: Flag) -> bool {
    let base = flag_base(element, flag);
    match &element.rich {
        Some(rich) if rich.text == element.text => rich.has(range, flag, base),
        _ => base,
    }
}

fn size_of(element: &Element) -> f32 {
    element.style.font.as_ref().map_or(12.0, |f| f.size)
}

impl Workspace {
    /// The elements whose text the formatting controls change, each with a byte range of its text: the stretch
    /// selected in the name box when one element is selected, or else the whole text of every selected element.
    fn format_targets(&self, cx: &App) -> Vec<(ElementId, Range<usize>)> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let found: Vec<&Element> = doc
            .selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .filter(|e| formattable(e) && !e.locked)
            .collect();
        if let [element] = found[..] {
            if let Some(range) = self.inspector.name_selection(&element.text, cx) {
                return vec![(element.id, range)];
            }
        }
        found.iter().map(|e| (e.id, 0..e.text.len())).collect()
    }

    /// The look the formatting controls show, or `None` when nothing selected has text to format.
    pub(crate) fn text_look(&self, cx: &App) -> Option<TextLook> {
        let targets = self.format_targets(cx);
        let (id, range) = targets.first()?.clone();
        let diagram = &self.doc()?.diagram;
        let element = diagram.get(id)?;
        let wrap = targets
            .iter()
            .filter_map(|(id, _)| diagram.get(*id))
            .filter(|e| alignable(e))
            .all(|e| e.style.wrap != Some(false));
        let color = match &element.rich {
            Some(rich) if rich.text == element.text && !range.is_empty() => {
                rich.color(range.clone())
            }
            _ => None,
        };
        Some(TextLook {
            bold: has(element, range.clone(), Flag::Bold),
            italic: has(element, range.clone(), Flag::Italic),
            underline: has(element, range.clone(), Flag::Underline),
            strike: has(element, range.clone(), Flag::Strike),
            color: color.or(element.style.text_color),
            size: size_of(element),
            align: element.style.align,
            wrap,
            stretch: targets.len() == 1 && range.len() < element.text.len(),
            alignable: alignable(element),
        })
    }

    fn format_with(&mut self, cx: &mut Context<Self>, apply: impl Fn(&mut Element, Range<usize>)) {
        let targets = self.format_targets(cx);
        if targets.is_empty() {
            return;
        }
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("workspace.edit.format"), |diagram| {
            for (id, range) in &targets {
                if let Some(element) = diagram.get_mut(*id) {
                    apply(element, range.clone());
                }
            }
        });
        cx.notify();
    }

    /// Turns `flag` on for the targets, or off when every target already has it.
    pub(crate) fn toggle_format(&mut self, flag: Flag, cx: &mut Context<Self>) {
        let targets = self.format_targets(cx);
        let Some(doc) = self.doc() else { return };
        let all = targets.iter().all(|(id, r)| {
            doc.diagram
                .get(*id)
                .is_some_and(|e| has(e, r.clone(), flag))
        });
        self.format_with(cx, |e, r| e.format(r, Some(Mark::Set(flag, !all))));
    }

    /// Gives the targets text color `color`, or with `highlight` a background behind them; `None` takes it off.
    pub(crate) fn format_color(
        &mut self,
        color: Option<Color>,
        highlight: bool,
        cx: &mut Context<Self>,
    ) {
        let mark = [Mark::Color(color), Mark::Highlight(color)][highlight as usize];
        self.format_with(cx, |element, r| {
            element.format(r, Some(mark));
            if !highlight && color.is_none() {
                element.style.text_color = None;
            }
        });
    }

    /// Takes every stretch style off the targets.
    pub(crate) fn clear_format(&mut self, cx: &mut Context<Self>) {
        self.format_with(cx, |e, r| e.format(r, None));
    }

    /// Makes the whole text of the selected elements one size step bigger, or smaller unless `up`.
    pub(crate) fn step_font_size(&mut self, up: bool, cx: &mut Context<Self>) {
        self.format_with(cx, |element, _| {
            let now = size_of(element);
            let next = if up {
                SIZES.iter().copied().find(|s| *s > now + 0.1)
            } else {
                SIZES.iter().rev().copied().find(|s| *s < now - 0.1)
            };
            let Some(size) = next else { return };
            let bold = label_is_bold(element);
            element
                .style
                .font
                .get_or_insert_with(|| Font {
                    family: Font::default().family,
                    size,
                    bold,
                    italic: false,
                })
                .size = size;
        });
    }

    /// Sets how the label lines of the selected shapes and text boxes sit across them.
    pub(crate) fn set_text_align(&mut self, text_align: TextAlign, cx: &mut Context<Self>) {
        self.format_with(cx, |element, _| {
            if alignable(element) {
                element.style.align = Some(text_align);
            }
        });
    }

    /// Turns wrapping of the labels of the selected shapes and text boxes on or off.
    pub(crate) fn set_text_wrap(&mut self, wrap: bool, cx: &mut Context<Self>) {
        self.format_with(cx, |element, _| {
            if alignable(element) {
                element.style.wrap = (!wrap).then_some(false);
            }
        });
    }
}
