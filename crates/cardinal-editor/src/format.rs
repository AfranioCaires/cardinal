//! Formatting the text of elements, the same from the desktop's format bar and inspector and from the web's: bold,
//! italic, underline and strikethrough over a stretch or the whole text, its colour and highlight, size, alignment and
//! wrapping.

use std::ops::Range;

use cardinal_core::{Color, Diagram, Element, ElementId, ElementKind, Flag, Mark, TextAlign};
use cardinal_scene::scene::label_is_bold;

use crate::text_style::{alignable, font_size, step_font_size};

/// What the formatting controls show: the look of the text they would change, read from the first target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLook {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<Color>,
    pub size: f32,
    pub align: Option<TextAlign>,
    /// Whether every shape and text box targeted wraps its label to its width.
    pub wrap: bool,
    /// Whether the controls act on a stretch of the text rather than on whole texts.
    pub stretch: bool,
    /// Whether the alignment buttons apply, see [`alignable`].
    pub alignable: bool,
}

/// What a formatting control does to its targets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    /// Turns the flag on, or off when every target already has it.
    Toggle(Flag),
    /// Colours the text, or `None` back to the theme's.
    Color(Option<Color>),
    /// Paints behind the text, or `None` takes it off.
    Highlight(Option<Color>),
    /// Takes every stretch style off.
    Clear,
    /// One size step bigger, or smaller unless `true`.
    Size(bool),
    Align(TextAlign),
    Wrap(bool),
}

/// Whether the text of `element` can be formatted: anything drawn with a label of its own, which leaves out
/// cardinalities, groups, tables, legends and class boxes, whose text is laid out in parts.
pub fn formattable(element: &Element) -> bool {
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

fn flag_base(element: &Element, flag: Flag) -> bool {
    match flag {
        Flag::Bold => label_is_bold(element),
        Flag::Italic => element.style.font.as_ref().is_some_and(|f| f.italic),
        Flag::Underline | Flag::Strike => false,
    }
}

/// Whether the stretch `range` of the text of `element` has `flag`.
pub fn has(element: &Element, range: Range<usize>, flag: Flag) -> bool {
    let base = flag_base(element, flag);
    match &element.rich {
        Some(rich) if rich.text == element.text => rich.has(range, flag, base),
        _ => base,
    }
}

/// The elements of `ids` whose text the controls change, each with a byte range of its text: `stretch` of the one
/// element when exactly one is formattable and a stretch is given, or else the whole text of every one.
pub fn targets(
    diagram: &Diagram,
    ids: &[ElementId],
    stretch: Option<Range<usize>>,
) -> Vec<(ElementId, Range<usize>)> {
    let found: Vec<&Element> = ids
        .iter()
        .filter_map(|id| diagram.get(*id))
        .filter(|e| formattable(e) && !e.locked)
        .collect();
    if let ([element], Some(range)) = (&found[..], stretch) {
        if range.end <= element.text.len() && element.text.is_char_boundary(range.start) {
            return vec![(element.id, range)];
        }
    }
    found.iter().map(|e| (e.id, 0..e.text.len())).collect()
}

/// The look the controls show for `targets`, or `None` when there is nothing to format.
pub fn look(diagram: &Diagram, targets: &[(ElementId, Range<usize>)]) -> Option<TextLook> {
    let (id, range) = targets.first()?.clone();
    let element = diagram.get(id)?;
    let wrap = targets
        .iter()
        .filter_map(|(id, _)| diagram.get(*id))
        .filter(|e| alignable(e))
        .all(|e| e.style.wrap != Some(false));
    let color = match &element.rich {
        Some(rich) if rich.text == element.text && !range.is_empty() => rich.color(range.clone()),
        _ => None,
    };
    Some(TextLook {
        bold: has(element, range.clone(), Flag::Bold),
        italic: has(element, range.clone(), Flag::Italic),
        underline: has(element, range.clone(), Flag::Underline),
        strike: has(element, range.clone(), Flag::Strike),
        color: color.or(element.style.text_color),
        size: font_size(element),
        align: element.style.align,
        wrap,
        stretch: targets.len() == 1 && range.len() < element.text.len(),
        alignable: alignable(element),
    })
}

/// Applies `format` to `targets` in `diagram`.
pub fn apply(diagram: &mut Diagram, targets: &[(ElementId, Range<usize>)], format: Format) {
    let all = |flag: Flag, diagram: &Diagram| {
        targets
            .iter()
            .all(|(id, r)| diagram.get(*id).is_some_and(|e| has(e, r.clone(), flag)))
    };
    let on = match format {
        Format::Toggle(flag) => !all(flag, diagram),
        _ => false,
    };
    for (id, range) in targets {
        let Some(element) = diagram.get_mut(*id) else {
            continue;
        };
        let range = range.clone();
        match format {
            Format::Toggle(flag) => element.format(range, Some(Mark::Set(flag, on))),
            Format::Color(color) => {
                element.format(range, Some(Mark::Color(color)));
                if color.is_none() {
                    element.style.text_color = None;
                }
            }
            Format::Highlight(color) => element.format(range, Some(Mark::Highlight(color))),
            Format::Clear => element.format(range, None),
            Format::Size(up) => step_font_size(element, up),
            Format::Align(align) => {
                if alignable(element) {
                    element.style.align = Some(align);
                }
            }
            Format::Wrap(wrap) => {
                if alignable(element) {
                    element.style.wrap = (!wrap).then_some(false);
                }
            }
        }
    }
}

/// The name of style preset `preset`, as the appearance cards show it.
pub fn preset_label(preset: cardinal_core::extra::StylePreset) -> &'static str {
    use cardinal_core::extra::StylePreset;
    match preset {
        StylePreset::Standard => cardinal_i18n::tr!("tools.appearance_standard"),
        StylePreset::Pastel => cardinal_i18n::tr!("tools.appearance_pastel"),
        StylePreset::Bold => cardinal_i18n::tr!("tools.appearance_bold"),
        StylePreset::Outline => cardinal_i18n::tr!("tools.appearance_outline"),
        StylePreset::Shadow => cardinal_i18n::tr!("tools.appearance_shadow"),
        StylePreset::Watercolor => cardinal_i18n::tr!("tools.appearance_watercolor"),
    }
}

/// Draws the diagram in `preset`, as one undo step; false when it already is.
pub fn set_preset(
    doc: &mut crate::doc::Document,
    preset: cardinal_core::extra::StylePreset,
) -> bool {
    use cardinal_core::extra::{set_style_preset, style_preset};
    if style_preset(&doc.diagram.extra) == preset {
        return false;
    }
    doc.edit(cardinal_i18n::tr!("tools.edit_appearance"), |diagram| {
        set_style_preset(&mut diagram.extra, preset)
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{edit, DiagramKind, Point};

    #[test]
    fn toggling_a_flag_turns_it_on_then_off_again() {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "d");
        let id = edit::create(&mut diagram, ElementKind::Text, Point::new(0.0, 0.0));
        if let Some(element) = diagram.get_mut(id) {
            element.set_text("hello world".into());
        }
        let whole = targets(&diagram, &[id], None);
        apply(&mut diagram, &whole, Format::Toggle(Flag::Italic));
        assert!(look(&diagram, &whole).is_some_and(|l| l.italic));
        apply(&mut diagram, &whole, Format::Toggle(Flag::Italic));
        assert!(look(&diagram, &whole).is_some_and(|l| !l.italic));
        let stretch = targets(&diagram, &[id], Some(0..5));
        apply(&mut diagram, &stretch, Format::Toggle(Flag::Underline));
        assert!(look(&diagram, &stretch).is_some_and(|l| l.underline && l.stretch));
        assert!(look(&diagram, &whole).is_some_and(|l| !l.underline));
    }
}
