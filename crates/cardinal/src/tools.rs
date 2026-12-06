//! The tools on the rail: what can be placed or done with a click on the canvas.
//!
//! [`Tool`] lists them; [`Tool::for_kind`] picks the set that makes sense for a
//! diagram kind, so conceptual models offer entities and relationships, logical models
//! tables and fields, and free-form kinds the shapes registered in `cardinal_core::shapes`.
//! [`paint_glyph`] draws each tool's icon with paths instead of bitmaps so it follows theme colors.

use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{point, px, App, Bounds, PathBuilder, Pixels, Rgba, Window};

/// An editing tool. `Select` and `Hand` are modes; the rest create an element of that kind when the canvas is clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Hand,
    Entity,
    Relationship,
    Attribute,
    Identifier,
    Associative,
    Specialization,
    Union,
    Link,
    /// A note: text in a box.
    Text,
    /// Bare text written where the user clicks, as Excalidraw's text tool.
    FreeText,
    Table,
    /// A collection of a document diagram: a table with nested fields.
    Collection,
    Field,
    KeyField,
    Comment,
    /// Draws freehand strokes.
    Pen,
    /// Removes what it is dragged over.
    Eraser,
    /// Selects what a freehand loop surrounds.
    Lasso,
    /// Drags an arrow from anywhere to anywhere, glued to the shapes under its ends.
    Arrow,
    /// Like [`Tool::Arrow`], without the arrowhead.
    Line,
    /// A free-form shape, indexed into `cardinal_core::shapes::SHAPES`.
    Shape(u8),
}

/// The tools that join shapes in diagrams of kind `kind`: drawn arrows and lines on free boards, links elsewhere.
fn links(kind: DiagramKind) -> &'static [Tool] {
    [&[Tool::Link][..], &[Tool::Arrow, Tool::Line]][kind.spec().free_lines as usize]
}

/// Indexes into [`cardinal_core::shapes::SHAPES`] of the shapes the tool rail offers for diagrams of kind `kind`, in
/// rail order, which the digit shortcuts follow: every shape of the kind but the image and bare service icon, placed
/// another way, and the DFD bubble, which the process stands for.
fn rail_shapes(kind: DiagramKind) -> impl Iterator<Item = u8> {
    use cardinal_core::shapes::{Dfd, Glyph, SHAPES};
    SHAPES
        .iter()
        .enumerate()
        .filter(move |(_, d)| {
            d.kind == kind && d.glyph != Glyph::Service && d.glyph != Glyph::Dfd(Dfd::Bubble)
        })
        .map(|(i, _)| i as u8)
}

const DIGITS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

impl Tool {
    /// Tools available for diagrams of kind `kind`, in rail order. `Select` and `Hand` always come first.
    pub fn for_kind(kind: DiagramKind) -> Vec<Tool> {
        match kind {
            DiagramKind::Conceptual => vec![
                Tool::Select,
                Tool::Hand,
                Tool::Entity,
                Tool::Relationship,
                Tool::Attribute,
                Tool::Identifier,
                Tool::Associative,
                Tool::Specialization,
                Tool::Union,
                Tool::Link,
                Tool::FreeText,
                Tool::Text,
                Tool::Comment,
            ],
            DiagramKind::Document => vec![
                Tool::Select,
                Tool::Hand,
                Tool::Collection,
                Tool::Field,
                Tool::Link,
                Tool::Text,
                Tool::Comment,
            ],
            DiagramKind::Logical => vec![
                Tool::Select,
                Tool::Hand,
                Tool::Table,
                Tool::Field,
                Tool::KeyField,
                Tool::Link,
                Tool::Text,
                Tool::Comment,
            ],
            _ => {
                let shapes = rail_shapes(kind).map(Tool::Shape);
                let spec = kind.spec();
                let sketching = spec.pen;
                [Tool::Select, Tool::Hand]
                    .into_iter()
                    .chain(sketching.then_some(Tool::Lasso))
                    .chain(shapes)
                    .chain(links(kind).iter().copied())
                    .chain([Tool::FreeText])
                    .chain((!spec.whiteboard).then_some(Tool::Text))
                    .chain((!spec.whiteboard).then_some(Tool::Comment))
                    .chain(sketching.then_some(Tool::Pen))
                    .chain(sketching.then_some(Tool::Eraser))
                    .collect()
            }
        }
    }

    /// The shape definition behind a `Shape` tool, or `None` for every other tool.
    pub fn shape(self) -> Option<&'static cardinal_core::shapes::ShapeDef> {
        match self {
            Tool::Shape(i) => cardinal_core::shapes::SHAPES.get(i as usize),
            _ => None,
        }
    }

    /// Single-key shortcut shown on the rail, or an empty string if there is none.
    ///
    /// Shape tools use the digits 1 to 9, numbered by their position among the shapes of their own
    /// diagram kind; shapes beyond the ninth have no shortcut.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Select => "V",
            Tool::Hand => "H",
            Tool::Entity => "E",
            Tool::Relationship => "R",
            Tool::Attribute => "A",
            Tool::Identifier => "I",
            Tool::Associative => "G",
            Tool::Specialization => "S",
            Tool::Union => "U",
            Tool::Link => "L",
            Tool::Text => "N",
            Tool::FreeText => "T",
            Tool::Table | Tool::Collection => "T",
            Tool::Field => "F",
            Tool::KeyField => "K",
            Tool::Comment => "C",
            Tool::Pen => "P",
            Tool::Eraser => "E",
            Tool::Lasso => "Q",
            Tool::Arrow => "A",
            Tool::Line => "L",
            Tool::Shape(i) => cardinal_core::shapes::SHAPES
                .get(i as usize)
                .and_then(|d| rail_shapes(d.kind).position(|o| o == i))
                .and_then(|n| DIGITS.get(n).copied())
                .unwrap_or(""),
        }
    }

    /// Localized tool name.
    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => tr!("tools.label.select"),
            Tool::Hand => tr!("tools.label.hand"),
            Tool::Entity => tr!("tools.label.entity"),
            Tool::Relationship => tr!("tools.label.relationship"),
            Tool::Attribute => tr!("tools.label.attribute"),
            Tool::Identifier => tr!("tools.label.identifier"),
            Tool::Associative => tr!("tools.label.associative"),
            Tool::Specialization => tr!("tools.label.specialization"),
            Tool::Union => tr!("tools.label.union"),
            Tool::Link => tr!("tools.label.link"),
            Tool::Text => tr!("tools.label.text"),
            Tool::FreeText => tr!("tools.label.free_text"),
            Tool::Table => tr!("tools.label.table"),
            Tool::Collection => tr!("tools.label.collection"),
            Tool::Field => tr!("tools.label.field"),
            Tool::KeyField => tr!("tools.label.key_field"),
            Tool::Comment => tr!("tools.label.comment"),
            Tool::Pen => tr!("tools.label.pen"),
            Tool::Eraser => tr!("tools.label.eraser"),
            Tool::Lasso => tr!("tools.label.lasso"),
            Tool::Arrow => tr!("tools.label.arrow"),
            Tool::Line => tr!("tools.label.line"),
            Tool::Shape(_) => self.shape().map_or(tr!("tools.label.shape"), |d| d.label()),
        }
    }

    /// Localized one-line instruction shown in the status bar while the tool is active.
    pub fn hint(self) -> &'static str {
        match self {
            Tool::Select => tr!("tools.hint.select"),
            Tool::Hand => tr!("tools.hint.hand"),
            Tool::Entity => tr!("tools.hint.entity"),
            Tool::Relationship => tr!("tools.hint.relationship"),
            Tool::Attribute | Tool::Identifier => {
                tr!("tools.hint.attribute")
            }
            Tool::Associative => tr!("tools.hint.associative"),
            Tool::Specialization => tr!("tools.hint.specialization"),
            Tool::Union => tr!("tools.hint.union"),
            Tool::Link => {
                tr!("tools.hint.link")
            }
            Tool::Text => tr!("tools.hint.text"),
            Tool::FreeText => tr!("tools.hint.free_text"),
            Tool::Table => tr!("tools.hint.table"),
            Tool::Collection => tr!("tools.hint.collection"),
            Tool::Field | Tool::KeyField => tr!("tools.hint.field"),
            Tool::Shape(_) => tr!("tools.hint.shape"),
            Tool::Comment => tr!("tools.hint.comment"),
            Tool::Pen => tr!("tools.hint.pen"),
            Tool::Eraser => tr!("tools.hint.eraser"),
            Tool::Lasso => tr!("tools.hint.lasso"),
            Tool::Arrow => tr!("tools.hint.arrow"),
            Tool::Line => tr!("tools.hint.line"),
        }
    }

    /// Finds the tool of diagram kind `kind` whose shortcut is `key`, ignoring case. Returns `None` if no tool matches.
    pub fn from_key(kind: DiagramKind, key: &str) -> Option<Tool> {
        Self::for_kind(kind)
            .into_iter()
            .find(|t| !t.key().is_empty() && t.key().eq_ignore_ascii_case(key))
    }
}

/// Paints the tool's icon with `color` on an 18x18 design grid scaled to fit and centered in `bounds`.
///
/// Shapes are drawn as 1.5 pixel strokes, with fills for the cursor and the filled dots. `Shape` tools
/// reuse the glyph of the shape itself.
pub fn paint_glyph(
    tool: Tool,
    bounds: Bounds<Pixels>,
    color: Rgba,
    window: &mut Window,
    _cx: &mut App,
) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let scale = w.min(h) / 18.0;
    let x0 = f32::from(bounds.origin.x) + (w - 18.0 * scale) / 2.0;
    let y0 = f32::from(bounds.origin.y) + (h - 18.0 * scale) / 2.0;
    let at = |x: f32, y: f32| point(px(x0 + x * scale), px(y0 + y * scale));
    let stroke = |pts: &[(f32, f32)], closed: bool, window: &mut Window| {
        let mut pb = PathBuilder::stroke(px(1.5));
        pb.move_to(at(pts[0].0, pts[0].1));
        for corner in &pts[1..] {
            pb.line_to(at(corner.0, corner.1));
        }
        if closed {
            pb.close();
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    };
    let fill = |pts: &[(f32, f32)], window: &mut Window| {
        let mut pb = PathBuilder::fill();
        pb.move_to(at(pts[0].0, pts[0].1));
        for corner in &pts[1..] {
            pb.line_to(at(corner.0, corner.1));
        }
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    };
    let circle = |cx: f32, cy: f32, radius: f32, filled: bool, window: &mut Window| {
        let pts: Vec<(f32, f32)> = (0..20)
            .map(|i| {
                let angle = i as f32 / 20.0 * std::f32::consts::TAU;
                (cx + radius * angle.cos(), cy + radius * angle.sin())
            })
            .collect();
        if filled {
            fill(&pts, window);
        }
        stroke(&pts, true, window);
    };
    match tool {
        Tool::Hand => {
            for (x, top) in [(6.0, 4.5), (8.75, 2.5), (11.5, 3.0), (14.25, 5.0)] {
                stroke(&[(x, 10.0), (x, top)], false, window);
            }
            stroke(
                &[
                    (14.25, 8.0),
                    (14.25, 12.0),
                    (12.0, 16.0),
                    (7.0, 16.0),
                    (3.0, 11.0),
                    (3.5, 9.5),
                    (6.0, 11.5),
                ],
                false,
                window,
            );
        }
        Tool::Select => fill(
            &[
                (4.0, 2.5),
                (14.5, 10.5),
                (9.5, 11.0),
                (12.5, 16.0),
                (10.5, 17.0),
                (7.5, 12.0),
                (4.0, 15.5),
            ],
            window,
        ),
        Tool::Entity => stroke(
            &[(2.0, 4.5), (16.0, 4.5), (16.0, 13.5), (2.0, 13.5)],
            true,
            window,
        ),
        Tool::Relationship => stroke(
            &[(9.0, 3.5), (16.5, 9.0), (9.0, 14.5), (1.5, 9.0)],
            true,
            window,
        ),
        Tool::Attribute => {
            circle(5.0, 9.0, 3.2, false, window);
            stroke(&[(8.5, 9.0), (16.0, 9.0)], false, window);
        }
        Tool::Identifier => {
            circle(5.0, 9.0, 3.2, true, window);
            stroke(&[(8.5, 9.0), (16.0, 9.0)], false, window);
        }
        Tool::Associative => {
            stroke(
                &[(1.5, 3.5), (16.5, 3.5), (16.5, 14.5), (1.5, 14.5)],
                true,
                window,
            );
            stroke(
                &[(9.0, 5.5), (14.0, 9.0), (9.0, 12.5), (4.0, 9.0)],
                true,
                window,
            );
        }
        Tool::Specialization => {
            stroke(&[(9.0, 3.0), (15.5, 14.5), (2.5, 14.5)], true, window);
        }
        Tool::Union => {
            stroke(&[(9.0, 15.0), (15.5, 3.5), (2.5, 3.5)], true, window);
        }
        Tool::Link => {
            stroke(&[(3.0, 15.0), (15.0, 3.0)], false, window);
            circle(3.0, 15.0, 1.6, true, window);
            circle(15.0, 3.0, 1.6, true, window);
        }
        Tool::Text => {
            stroke(
                &[
                    (3.0, 3.0),
                    (15.0, 3.0),
                    (15.0, 11.0),
                    (11.0, 15.0),
                    (3.0, 15.0),
                ],
                true,
                window,
            );
            stroke(&[(6.0, 7.0), (12.0, 7.0)], false, window);
            stroke(&[(6.0, 10.5), (10.0, 10.5)], false, window);
        }
        Tool::FreeText => {
            stroke(&[(4.0, 4.0), (14.0, 4.0)], false, window);
            stroke(&[(9.0, 4.0), (9.0, 15.0)], false, window);
            stroke(&[(7.0, 15.0), (11.0, 15.0)], false, window);
        }
        Tool::Table | Tool::Collection => {
            stroke(
                &[(2.0, 2.5), (16.0, 2.5), (16.0, 15.5), (2.0, 15.5)],
                true,
                window,
            );
            stroke(&[(2.0, 6.5), (16.0, 6.5)], false, window);
            stroke(&[(5.0, 10.0), (13.0, 10.0)], false, window);
            stroke(&[(5.0, 13.0), (11.0, 13.0)], false, window);
        }
        Tool::Field => {
            stroke(
                &[(2.0, 5.0), (16.0, 5.0), (16.0, 13.0), (2.0, 13.0)],
                true,
                window,
            );
            stroke(&[(5.0, 9.0), (13.0, 9.0)], false, window);
        }
        Tool::Arrow => {
            stroke(&[(3.0, 15.0), (15.0, 3.0)], false, window);
            stroke(&[(8.5, 3.0), (15.0, 3.0), (15.0, 9.5)], false, window);
        }
        Tool::Line => {
            stroke(&[(3.0, 15.0), (15.0, 3.0)], false, window);
        }
        Tool::Pen => {
            stroke(
                &[
                    (12.5, 2.5),
                    (15.5, 5.5),
                    (6.5, 14.5),
                    (2.5, 15.5),
                    (3.5, 11.5),
                    (12.5, 2.5),
                ],
                false,
                window,
            );
            stroke(&[(10.5, 4.5), (13.5, 7.5)], false, window);
        }
        Tool::Eraser => {
            stroke(
                &[
                    (10.0, 2.5),
                    (15.5, 8.0),
                    (8.5, 15.0),
                    (5.0, 15.0),
                    (2.5, 12.5),
                    (10.0, 2.5),
                ],
                false,
                window,
            );
            stroke(&[(6.0, 7.0), (11.5, 12.5)], false, window);
            stroke(&[(8.5, 15.5), (16.0, 15.5)], false, window);
        }
        Tool::Lasso => {
            stroke(
                &[
                    (9.0, 3.0),
                    (14.0, 4.0),
                    (16.0, 7.0),
                    (14.0, 10.0),
                    (9.0, 11.0),
                    (4.0, 10.0),
                    (2.0, 7.0),
                    (4.0, 4.0),
                    (9.0, 3.0),
                ],
                false,
                window,
            );
            stroke(
                &[(6.0, 10.5), (5.0, 13.0), (7.0, 15.0), (6.0, 17.0)],
                false,
                window,
            );
        }
        Tool::KeyField => {
            circle(6.0, 9.0, 3.5, false, window);
            stroke(&[(9.5, 9.0), (16.0, 9.0), (16.0, 12.0)], false, window);
            stroke(&[(13.0, 9.0), (13.0, 11.5)], false, window);
        }
        Tool::Comment => {
            stroke(
                &[
                    (3.0, 14.5),
                    (3.0, 8.0),
                    (4.5, 4.5),
                    (8.0, 3.0),
                    (11.0, 3.0),
                    (14.5, 4.5),
                    (16.0, 8.0),
                    (14.5, 11.5),
                    (11.0, 13.0),
                    (6.5, 13.0),
                ],
                true,
                window,
            );
        }
        Tool::Shape(_) => {
            let Some(shape) = tool.shape() else { return };
            let paper = match shape.glyph {
                cardinal_core::shapes::Glyph::Sticky(sticky) => Some(
                    crate::inspector::colors::rgba(cardinal_core::storm::color(sticky)),
                ),
                _ => None,
            };
            let rect = crate::render::glyphs::icon_rect(shape.glyph);
            for part in crate::render::glyphs::parts(shape.glyph, rect) {
                let pts: Vec<(f32, f32)> = part.pts.iter().map(|q| (q.x, q.y)).collect();
                if let (Some(paper), Some((first, rest))) =
                    (paper.filter(|_| part.closed), pts.split_first())
                {
                    let mut pb = PathBuilder::fill();
                    pb.move_to(at(first.0, first.1));
                    for corner in rest {
                        pb.line_to(at(corner.0, corner.1));
                    }
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, paper);
                    }
                }
                if part.solid {
                    fill(&pts, window);
                }
                stroke(&pts, part.closed, window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_digits_count_the_shapes_on_the_rail() {
        for kind in [
            DiagramKind::SystemDesign,
            DiagramKind::Dfd,
            DiagramKind::Flowchart,
        ] {
            let keys: Vec<&str> = Tool::for_kind(kind)
                .into_iter()
                .filter(|t| matches!(t, Tool::Shape(_)))
                .map(Tool::key)
                .collect();
            for (index, key) in keys.iter().enumerate().take(DIGITS.len()) {
                assert_eq!(*key, DIGITS[index], "{kind:?}");
            }
        }
    }

    #[test]
    fn free_boards_draw_arrows_and_lines_instead_of_linking() {
        for kind in [DiagramKind::Free, DiagramKind::Excalidraw] {
            let tools = Tool::for_kind(kind);
            assert!(tools.contains(&Tool::Arrow) && tools.contains(&Tool::Line));
            assert!(!tools.contains(&Tool::Link), "{kind:?}");
            assert_eq!(Tool::from_key(kind, "a"), Some(Tool::Arrow));
        }
        let flow = Tool::for_kind(DiagramKind::Flowchart);
        assert!(flow.contains(&Tool::Link) && !flow.contains(&Tool::Arrow));
    }
}
