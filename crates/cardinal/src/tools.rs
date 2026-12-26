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

/// Whether `shape` is a wide ellipse on a rail that also holds a round one, so its icon must show the oval to tell
/// the two apart.
fn is_wide_beside_round(shape: &cardinal_core::shapes::ShapeDef) -> bool {
    use cardinal_core::shapes::{Glyph, SHAPES};
    let round = |d: &cardinal_core::shapes::ShapeDef| {
        d.glyph == Glyph::Ellipse && d.size.0 <= d.size.1 * 1.2
    };
    shape.glyph == Glyph::Ellipse
        && !round(shape)
        && rail_shapes(shape.kind)
            .filter_map(|i| SHAPES.get(i as usize))
            .any(round)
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

    /// The letters written on a sticky note's icon, so the kinds do not rest on color alone, or `None` for a tool
    /// that is not a sticky note.
    pub fn cue(self) -> Option<&'static str> {
        use cardinal_core::shapes::{Glyph, Sticky};
        let Glyph::Sticky(sticky) = self.shape()?.glyph else {
            return None;
        };
        Some(match sticky {
            Sticky::Event => "E",
            Sticky::Command => "C",
            Sticky::Actor => "A",
            Sticky::Aggregate => "Ag",
            Sticky::Policy => "P",
            Sticky::ReadModel => "R",
            Sticky::External => "X",
            Sticky::Hotspot => "!",
        })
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
                .and_then(|d| {
                    // F draws a frame, the letter Eraser and Excalidraw give it.
                    if d.glyph == cardinal_core::shapes::Glyph::Frame {
                        return Some("F");
                    }
                    rail_shapes(d.kind)
                        .position(|o| o == i)
                        .and_then(|n| DIGITS.get(n).copied())
                })
                .unwrap_or(""),
        }
    }

    /// The key of the tool's glyph in the table of [`crate::assets::optics`].
    pub fn optics_key(self) -> String {
        match self.shape() {
            Some(shape) => format!("tools/shape/{}", shape.id),
            None => format!("tools/{self:?}").to_lowercase(),
        }
    }

    /// What one tap with the tool makes on its own, centred on a point: a shape, an entity, a relationship, a table or
    /// a note. `None` for the tools that attach to something, join two things, draw or only select.
    fn element_kind(self) -> Option<cardinal_core::ElementKind> {
        use cardinal_core::ElementKind;
        match self {
            Tool::Entity => Some(ElementKind::Entity),
            Tool::Relationship => Some(ElementKind::Relationship),
            Tool::Associative => Some(ElementKind::AssociativeEntity),
            Tool::Union => Some(ElementKind::Union(Default::default())),
            Tool::Table | Tool::Collection => Some(ElementKind::Table(Default::default())),
            Tool::Text => Some(ElementKind::Text),
            _ => None,
        }
    }

    /// Whether [`Tool::place`] makes an element with this tool.
    pub fn places(self) -> bool {
        self.shape().is_some() || self.element_kind().is_some()
    }

    /// The undo step's name for what [`Tool::place`] makes.
    pub fn place_label(self) -> String {
        let kind = match (self.shape(), self.element_kind()) {
            (Some(def), _) => def.label().to_lowercase(),
            (None, Some(kind)) => kind.label().to_lowercase(),
            (None, None) => self.label().to_lowercase(),
        };
        tr!("canvas.edit.create", kind = kind)
    }

    /// Makes the tool's element centred on `at`, as one tap on the canvas does, and returns it. `None` when the tool
    /// does not make one on its own (see [`Tool::places`]).
    pub fn place(
        self,
        diagram: &mut cardinal_core::Diagram,
        at: cardinal_core::Point,
    ) -> Option<cardinal_core::ElementId> {
        use cardinal_core::edit;
        if let Some(def) = self.shape() {
            return Some(edit::create_shape(diagram, def, at));
        }
        Some(edit::create(diagram, self.element_kind()?, at))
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

    /// Finds the tool of diagram kind `kind` whose shortcut is `key`, ignoring case. Returns `None` if no tool matches.
    pub fn from_key(kind: DiagramKind, key: &str) -> Option<Tool> {
        Self::for_kind(kind)
            .into_iter()
            .find(|t| !t.key().is_empty() && t.key().eq_ignore_ascii_case(key))
    }
}

/// Ink of the writing on sticky notes, dark on the paper in both themes.
pub const STICKY_PEN: Rgba = Rgba {
    r: 0.13,
    g: 0.14,
    b: 0.16,
    a: 1.0,
};

/// How a [`Mark`] is painted.
#[derive(Clone, Copy, Debug)]
pub enum Paint {
    /// A 1.5 pixel line in the glyph's color.
    Stroke,
    /// Filled with the glyph's color.
    Fill,
}

/// One line or area of a tool's glyph, on its 18x18 design grid.
#[derive(Clone, Debug)]
pub struct Mark {
    pub pts: Vec<(f32, f32)>,
    pub closed: bool,
    pub paint: Paint,
}

#[derive(Default)]
struct Marks(Vec<Mark>);

impl Marks {
    fn stroke(&mut self, pts: &[(f32, f32)], closed: bool) {
        self.0.push(Mark {
            pts: pts.to_vec(),
            closed,
            paint: Paint::Stroke,
        });
    }

    fn fill(&mut self, pts: &[(f32, f32)]) {
        self.0.push(Mark {
            pts: pts.to_vec(),
            closed: true,
            paint: Paint::Fill,
        });
    }

    fn circle(&mut self, cx: f32, cy: f32, radius: f32, filled: bool) {
        let pts: Vec<(f32, f32)> = (0..20)
            .map(|i| {
                let angle = i as f32 / 20.0 * std::f32::consts::TAU;
                (cx + radius * angle.cos(), cy + radius * angle.sin())
            })
            .collect();
        if filled {
            self.fill(&pts);
        }
        self.stroke(&pts, true);
    }
}

/// The lines and areas of the tool's icon on an 18x18 design grid, in painting order: lines are 1.5 pixel strokes,
/// with fills for the cursor and the filled dots. `Shape` tools reuse the glyph of the shape itself.
pub fn glyph_marks(tool: Tool) -> Vec<Mark> {
    let mut marks = Marks::default();
    match tool {
        Tool::Hand => {
            for (x, top) in [(6.0, 4.5), (8.75, 2.5), (11.5, 3.0), (14.25, 5.0)] {
                marks.stroke(&[(x, 10.0), (x, top)], false);
            }
            marks.stroke(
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
            );
        }
        Tool::Select => marks.fill(&[
            (4.0, 2.5),
            (14.5, 10.5),
            (9.5, 11.0),
            (12.5, 16.0),
            (10.5, 17.0),
            (7.5, 12.0),
            (4.0, 15.5),
        ]),
        Tool::Entity => marks.stroke(&[(2.0, 4.5), (16.0, 4.5), (16.0, 13.5), (2.0, 13.5)], true),
        Tool::Relationship => {
            marks.stroke(&[(9.0, 3.5), (16.5, 9.0), (9.0, 14.5), (1.5, 9.0)], true)
        }
        Tool::Attribute => {
            marks.circle(5.0, 9.0, 3.2, false);
            marks.stroke(&[(8.5, 9.0), (16.0, 9.0)], false);
        }
        Tool::Identifier => {
            marks.circle(5.0, 9.0, 3.2, true);
            marks.stroke(&[(8.5, 9.0), (16.0, 9.0)], false);
        }
        Tool::Associative => {
            marks.stroke(&[(1.5, 3.5), (16.5, 3.5), (16.5, 14.5), (1.5, 14.5)], true);
            marks.stroke(&[(9.0, 5.5), (14.0, 9.0), (9.0, 12.5), (4.0, 9.0)], true);
        }
        Tool::Specialization => {
            marks.stroke(&[(9.0, 3.0), (15.5, 14.5), (2.5, 14.5)], true);
        }
        Tool::Union => {
            marks.stroke(&[(9.0, 15.0), (15.5, 3.5), (2.5, 3.5)], true);
        }
        Tool::Link => {
            marks.stroke(&[(3.0, 15.0), (15.0, 3.0)], false);
            marks.circle(3.0, 15.0, 1.6, true);
            marks.circle(15.0, 3.0, 1.6, true);
        }
        Tool::Text => {
            marks.stroke(
                &[
                    (3.0, 3.0),
                    (15.0, 3.0),
                    (15.0, 11.0),
                    (11.0, 15.0),
                    (3.0, 15.0),
                ],
                true,
            );
            marks.stroke(&[(6.0, 7.0), (12.0, 7.0)], false);
            marks.stroke(&[(6.0, 10.5), (10.0, 10.5)], false);
        }
        Tool::FreeText => {
            marks.stroke(&[(4.0, 4.0), (14.0, 4.0)], false);
            marks.stroke(&[(9.0, 4.0), (9.0, 15.0)], false);
            marks.stroke(&[(7.0, 15.0), (11.0, 15.0)], false);
        }
        Tool::Table | Tool::Collection => {
            marks.stroke(&[(2.0, 2.5), (16.0, 2.5), (16.0, 15.5), (2.0, 15.5)], true);
            marks.stroke(&[(2.0, 6.5), (16.0, 6.5)], false);
            marks.stroke(&[(5.0, 10.0), (13.0, 10.0)], false);
            marks.stroke(&[(5.0, 13.0), (11.0, 13.0)], false);
        }
        Tool::Field => {
            marks.stroke(&[(2.0, 5.0), (16.0, 5.0), (16.0, 13.0), (2.0, 13.0)], true);
            marks.stroke(&[(5.0, 9.0), (13.0, 9.0)], false);
        }
        Tool::Arrow => {
            marks.stroke(&[(3.0, 15.0), (15.0, 3.0)], false);
            marks.stroke(&[(8.5, 3.0), (15.0, 3.0), (15.0, 9.5)], false);
        }
        Tool::Line => {
            marks.stroke(&[(3.0, 15.0), (15.0, 3.0)], false);
        }
        Tool::Pen => {
            marks.stroke(
                &[
                    (12.5, 2.5),
                    (15.5, 5.5),
                    (6.5, 14.5),
                    (2.5, 15.5),
                    (3.5, 11.5),
                    (12.5, 2.5),
                ],
                false,
            );
            marks.stroke(&[(10.5, 4.5), (13.5, 7.5)], false);
        }
        Tool::Eraser => {
            marks.stroke(
                &[
                    (10.0, 2.5),
                    (15.5, 8.0),
                    (8.5, 15.0),
                    (5.0, 15.0),
                    (2.5, 12.5),
                    (10.0, 2.5),
                ],
                false,
            );
            marks.stroke(&[(6.0, 7.0), (11.5, 12.5)], false);
            marks.stroke(&[(8.5, 15.5), (16.0, 15.5)], false);
        }
        Tool::Lasso => {
            marks.stroke(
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
            );
            marks.stroke(&[(6.0, 10.5), (5.0, 13.0), (7.0, 15.0), (6.0, 17.0)], false);
        }
        Tool::KeyField => {
            marks.circle(6.0, 9.0, 3.5, false);
            marks.stroke(&[(9.5, 9.0), (16.0, 9.0), (16.0, 12.0)], false);
            marks.stroke(&[(13.0, 9.0), (13.0, 11.5)], false);
        }
        Tool::Comment => {
            marks.stroke(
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
            );
        }
        Tool::Shape(_) => {
            let Some(shape) = tool.shape() else {
                return Vec::new();
            };
            let rect = if is_wide_beside_round(shape) {
                cardinal_core::Rect::new(1.5, 4.5, 15.0, 9.0)
            } else {
                crate::render::glyphs::icon_rect(shape.glyph)
            };
            for part in crate::render::glyphs::parts(shape.glyph, rect) {
                let pts: Vec<(f32, f32)> = part.pts.iter().map(|q| (q.x, q.y)).collect();
                if part.solid {
                    marks.fill(&pts);
                }
                marks.stroke(&pts, part.closed);
            }
        }
    }
    marks.0
}

/// Paints the tool's icon with `color`, its [`glyph_marks`] scaled to fit `bounds` and corrected by its
/// [`crate::assets::Optics`].
pub fn paint_glyph(
    tool: Tool,
    bounds: Bounds<Pixels>,
    color: Rgba,
    window: &mut Window,
    _cx: &mut App,
) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let fit = crate::assets::optics(&tool.optics_key()).fit(w.min(h));
    let scale = fit.side / 18.0;
    let x0 = f32::from(bounds.origin.x) + (w - fit.side) / 2.0 + fit.dx;
    let y0 = f32::from(bounds.origin.y) + (h - fit.side) / 2.0 + fit.dy;
    let at = |&(x, y): &(f32, f32)| point(px(x0 + x * scale), px(y0 + y * scale));
    for mark in glyph_marks(tool) {
        let Some((first, rest)) = mark.pts.split_first() else {
            continue;
        };
        let mut pb = match mark.paint {
            Paint::Stroke => PathBuilder::stroke(px(1.5)),
            Paint::Fill => PathBuilder::fill(),
        };
        pb.move_to(at(first));
        for corner in rest {
            pb.line_to(at(corner));
        }
        if mark.closed {
            pb.close();
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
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

    #[test]
    fn f_picks_the_frame_on_the_board_that_has_one() {
        let frame = Tool::from_key(DiagramKind::Excalidraw, "f").and_then(Tool::shape);
        assert_eq!(frame.map(|shape| shape.id), Some("sketch_frame"));
        let keys: Vec<&str> = Tool::for_kind(DiagramKind::Excalidraw)
            .into_iter()
            .map(Tool::key)
            .filter(|key| key.eq_ignore_ascii_case("f"))
            .collect();
        assert_eq!(keys.len(), 1);
    }
}
