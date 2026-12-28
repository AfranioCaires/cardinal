//! Elements: the single record type every diagram is made of.
//!
//! An [`Element`] pairs the data common to all shapes (id, bounds, text, style,
//! parent) with an [`ElementKind`] that selects the notation symbol and carries
//! its kind-specific payload. Serialization flattens the kind into the element with
//! a `type` tag, so renaming a variant or changing `rename_all` breaks saved files.

use std::collections::BTreeMap;

use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

use super::{
    Attribute, CardLabel, ElementId, LayerId, Mark, RichText, Specialization, Style, Table,
};
use crate::geom::{Color, Point, Rect};

/// One end of a [`Line`]: the element it is glued to (if any), its decoration and its label.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LineEnd {
    /// `None` leaves the end free at the matching point of [`Line::points`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<ElementId>,
    #[serde(default)]
    pub arrow: bool,
    /// UML decoration drawn at this end. When it is not [`Marker::None`] it replaces the arrowhead.
    #[serde(default, skip_serializing_if = "Marker::is_none")]
    pub marker: Marker,
    /// Text drawn next to this end, such as a UML multiplicity (`0..*`) or role name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

/// How a line runs between its ends and bends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinePath {
    /// Straight segments through the stored points.
    #[default]
    Straight,
    /// Horizontal and vertical segments only, with elbows added between the stored points.
    Orthogonal,
}

impl LinePath {
    pub fn is_straight(&self) -> bool {
        *self == LinePath::Straight
    }
}

/// How a line is drawn through its bends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bends {
    #[default]
    Sharp,
    /// Corners rounded off with a small arc.
    Rounded,
    /// A smooth curve that uses the bends as control points.
    Curved,
}

impl Bends {
    pub fn is_sharp(&self) -> bool {
        *self == Bends::Sharp
    }
}

/// Decoration at one end of a line: the UML class diagram markers and the crow's-foot cardinalities of free ER sketches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Marker {
    #[default]
    None,
    /// Hollow triangle: generalization and realization, at the end of the parent.
    Triangle,
    /// Hollow diamond: aggregation, at the end of the whole.
    Diamond,
    /// Filled diamond: composition, at the end of the whole.
    FilledDiamond,
    /// Crow's foot: one bar across the line.
    One,
    /// Crow's foot: two bars, exactly one.
    MandatoryOne,
    /// Crow's foot: a fork, many.
    Many,
    /// Crow's foot: a fork and a bar, one or many.
    OneOrMany,
    /// Crow's foot: a fork and a circle, zero or many.
    ZeroOrMany,
    /// Crow's foot: a bar and a circle, zero or one.
    ZeroOrOne,
}

impl Marker {
    pub fn is_none(&self) -> bool {
        *self == Marker::None
    }
}

/// A connector, possibly bent.
///
/// `points` holds the stored polyline; when the line is attached and `smart` is set,
/// the drawn path is recomputed by [`crate::layout::route`] and `points` is only a hint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub a: LineEnd,
    pub line_end: LineEnd,
    /// Polyline in diagram units, first point at end `a`. Fewer than two points means "straight between the anchors".
    pub points: Vec<Point>,
    #[serde(default)]
    pub dashed: bool,
    /// Stroke width in diagram units. Defaults to `1.0`.
    #[serde(default = "super::one")]
    pub width: f32,
    /// Arrowheads are drawn open (two strokes) instead of filled. Defaults to `true`.
    #[serde(default = "super::yes")]
    pub open_arrow: bool,
    /// Let the router choose the path. Defaults to `true`.
    #[serde(default = "super::yes")]
    pub smart: bool,
    #[serde(default, skip_serializing_if = "LinePath::is_straight")]
    pub path: LinePath,
    #[serde(default, skip_serializing_if = "Bends::is_sharp")]
    pub bends: Bends,
    /// Hops over the lines drawn before it where they cross.
    #[serde(default, skip_serializing_if = "is_false")]
    pub jumps: bool,
}

impl Default for Line {
    fn default() -> Self {
        Self {
            a: LineEnd::default(),
            line_end: LineEnd::default(),
            points: Vec::new(),
            dashed: false,
            width: 1.0,
            open_arrow: true,
            smart: true,
            path: LinePath::Straight,
            bends: Bends::Sharp,
            jumps: false,
        }
    }
}

impl Line {
    /// Swaps the two ends, with their arrowheads, markers and labels, and reverses the stored route.
    pub fn reverse(&mut self) {
        std::mem::swap(&mut self.a, &mut self.line_end);
        self.points.reverse();
    }

    /// How the line runs between its ends, of the three ways offered as one choice.
    pub fn course(&self) -> Course {
        match (self.path, self.bends) {
            (LinePath::Orthogonal, _) => Course::Elbow,
            (LinePath::Straight, Bends::Curved) => Course::Curved,
            (LinePath::Straight, _) => Course::Straight,
        }
    }

    /// Makes the line run as `course` says. An elbow drops the bends made by hand, so the router finds its corners.
    pub fn set_course(&mut self, course: Course) {
        (self.path, self.bends) = match course {
            Course::Straight => (LinePath::Straight, Bends::Sharp),
            Course::Curved => (LinePath::Straight, Bends::Curved),
            Course::Elbow => (LinePath::Orthogonal, Bends::Sharp),
        };
        if course == Course::Elbow {
            self.points.truncate(2);
            self.smart = true;
        }
    }
}

/// The ways a line runs offered as one choice: [`LinePath`] and [`Bends`] together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Course {
    Straight,
    Curved,
    Elbow,
}

impl Course {
    pub const ALL: [Course; 3] = [Course::Straight, Course::Curved, Course::Elbow];
}

/// What an element is and the data specific to it.
///
/// The first group is the conceptual (Heuser) vocabulary, then logical tables, then
/// generic diagramming kinds. Serialized with an internal `type` tag in snake case.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ElementKind {
    Entity,
    AssociativeEntity,
    Relationship,
    Attribute(Attribute),
    Specialization(Specialization),
    Union(Specialization),
    Cardinality(CardLabel),
    Table(Table),
    Line(Line),
    Text,
    Legend {
        items: Vec<LegendItem>,
    },
    /// An invisible frame around the elements it owns, which are picked and moved as one. Its bounds follow its members.
    Group,
    /// A named glyph from the [`crate::shapes`] catalogue, used by flowchart, activity, WBS and free diagrams.
    Shape {
        /// Catalogue id.
        shape: String,
    },
}

/// One row of a legend element: a label and an optional color swatch.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LegendItem {
    /// Visible label: the entity name, attribute name, table name and so on.
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// Draws the swatch as a sample of a connection instead of a colored square.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<LineSample>,
    /// Draws the swatch as this shape, filled with `color` when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<LegendShape>,
    /// Whether a person wrote or changed this entry, so that refreshing the legend from the diagram keeps it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
}

/// The shapes a legend entry can show as its swatch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegendShape {
    #[default]
    Rectangle,
    Ellipse,
    Diamond,
}

/// How a connection of a diagram is drawn: what a legend shows to explain it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineSample {
    #[serde(default)]
    pub dashed: bool,
    /// An arrowhead at the first end.
    #[serde(default)]
    pub start_arrow: bool,
    /// An arrowhead at the last end.
    #[serde(default)]
    pub end_arrow: bool,
}

impl ElementKind {
    pub fn is_line(&self) -> bool {
        matches!(self, ElementKind::Line(_))
    }
    /// Whether this is a plain or associative entity, the two kinds that own attributes and join relationships.
    pub fn is_entity(&self) -> bool {
        matches!(self, ElementKind::Entity | ElementKind::AssociativeEntity)
    }
    /// Whether attributes can hang on an element of this kind: entities, relationships and (composite) attributes.
    pub fn takes_attributes(&self) -> bool {
        self.is_entity() || matches!(self, ElementKind::Relationship | ElementKind::Attribute(_))
    }
    /// Whether this is a line or a cardinality label riding on one, whose place comes from what the line joins.
    pub fn is_connector(&self) -> bool {
        matches!(self, ElementKind::Line(_) | ElementKind::Cardinality(_))
    }
    /// Whether this is drawn as a box of its own: not a connector and not a group. Only boxes are resized,
    /// snapped to and made containers.
    pub fn is_box(&self) -> bool {
        !self.is_connector() && !matches!(self, ElementKind::Group)
    }
    /// Localized display name of the kind, or the shape's own label for [`ElementKind::Shape`].
    pub fn label(&self) -> &str {
        match self {
            ElementKind::Entity => tr!("core.element_kind.entity"),
            ElementKind::AssociativeEntity => tr!("core.element_kind.associative_entity"),
            ElementKind::Relationship => tr!("core.element_kind.relationship"),
            ElementKind::Attribute(_) => tr!("core.element_kind.attribute"),
            ElementKind::Specialization(_) => tr!("core.element_kind.specialization"),
            ElementKind::Union(_) => tr!("core.element_kind.union"),
            ElementKind::Cardinality(_) => tr!("core.element_kind.cardinality"),
            ElementKind::Table(_) => tr!("core.element_kind.table"),
            ElementKind::Line(_) => tr!("core.element_kind.line"),
            ElementKind::Text => tr!("core.element_kind.text"),
            ElementKind::Legend { .. } => tr!("core.element_kind.legend"),
            ElementKind::Group => tr!("core.element_kind.group"),
            ElementKind::Shape { shape } => {
                crate::shapes::def(shape).map_or(shape.as_str(), |d| d.label())
            }
        }
    }
}

/// One drawn object: kind payload, geometry, text and styling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: ElementId,
    #[serde(flatten)]
    pub kind: ElementKind,
    /// Position and size in diagram units. Tables and lines may be drawn with different geometry; see [`crate::layout::drawn_bounds`].
    #[serde(default)]
    pub bounds: Rect,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Data-dictionary description, exported with the model documentation.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dictionary: String,
    #[serde(default, skip_serializing_if = "is_default_style")]
    pub style: Style,
    /// Bold, italic and colored stretches of `text`, kept from rich labels of imported files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rich: Option<RichText>,
    /// Owning element, such as the entity an attribute belongs to. Removing or moving the parent affects this element too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ElementId>,
    /// Group or container that holds this element: moving, copying or deleting the holder takes it along.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<ElementId>,
    /// Elements dropped inside a container become owned by it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub container: bool,
    /// Layer the element is drawn on; `None` is the diagram's first layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<LayerId>,
    /// Locked elements are drawn as usual but cannot be picked, moved or selected on the canvas until unlocked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Where clicking the element's link badge leads: a web address, or `data:page/id,<page>` for another diagram of the project.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// Free-form settings keyed by [`crate::extra`] constants.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
    /// The image the element shows, for the image shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<super::Picture>,
    /// Clockwise turn about the center of the bounds, in degrees. Only the kinds of [`crate::layout::turns`] are
    /// drawn turned; the others keep the value so a file read with it writes it back.
    #[serde(default, skip_serializing_if = "is_upright")]
    pub rotation: f32,
    /// The part of [`Element::picture`] shown, or `None` for all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<super::Crop>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_upright(rotation: &f32) -> bool {
    *rotation == 0.0
}

fn is_default_style(style: &Style) -> bool {
    *style == Style::default()
}

impl Element {
    /// Whether this is a box at the top level, not inside another element: what snapping and routing steer around.
    pub fn is_top_box(&self) -> bool {
        self.kind.is_box() && self.parent.is_none()
    }
    /// Creates an element with default style, no parent and empty notes.
    pub fn new(id: ElementId, kind: ElementKind, bounds: Rect, text: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            bounds,
            text: text.into(),
            notes: String::new(),
            dictionary: String::new(),
            style: Style::default(),
            rich: None,
            parent: None,
            owner: None,
            container: false,
            layer: None,
            locked: false,
            link: String::new(),
            extra: BTreeMap::new(),
            picture: None,
            rotation: 0.0,
            crop: None,
        }
    }

    pub fn line(&self) -> Option<&Line> {
        match &self.kind {
            ElementKind::Line(line) => Some(line),
            _ => None,
        }
    }
    pub fn line_mut(&mut self) -> Option<&mut Line> {
        match &mut self.kind {
            ElementKind::Line(line) => Some(line),
            _ => None,
        }
    }
    /// The dash of the outline, or of the stroke of a line.
    pub fn stroke_dash(&self) -> super::extra::StrokeStyle {
        match super::extra::StrokeStyle::of(&self.extra) {
            super::extra::StrokeStyle::Solid if self.line().is_some_and(|l| l.dashed) => {
                super::extra::StrokeStyle::Dashed
            }
            dash => dash,
        }
    }
    /// Sets the outline dash, keeping a line's own dashed flag in step.
    pub fn set_stroke_dash(&mut self, dash: super::extra::StrokeStyle) {
        dash.store(&mut self.extra);
        if let Some(line) = self.line_mut() {
            line.dashed = dash != super::extra::StrokeStyle::Solid;
        }
    }
    /// The width of the outline, or of the stroke of a line, in diagram units.
    pub fn stroke_width(&self) -> f32 {
        match self.line() {
            Some(line) => line.width,
            None => super::extra::stroke_width(&self.extra).unwrap_or(1.0),
        }
    }
    pub fn set_stroke_width(&mut self, width: f32) {
        match self.line_mut() {
            Some(line) => line.width = width,
            None => {
                self.extra
                    .insert(super::extra::STROKE_WIDTH.into(), width.to_string());
            }
        }
    }
    /// The catalogue entry of a shape, or `None` for other elements and unknown shape ids.
    pub fn shape_def(&self) -> Option<&'static crate::shapes::ShapeDef> {
        match &self.kind {
            ElementKind::Shape { shape } => crate::shapes::def(shape),
            _ => None,
        }
    }
    /// The glyph a shape is drawn with ([`crate::shapes::glyph`], a rectangle for unknown ids), or `None` when this is
    /// not a shape.
    pub fn glyph(&self) -> Option<crate::shapes::Glyph> {
        match &self.kind {
            ElementKind::Shape { shape } => Some(crate::shapes::glyph(shape)),
            _ => None,
        }
    }
    pub fn table(&self) -> Option<&Table> {
        match &self.kind {
            ElementKind::Table(table) => Some(table),
            _ => None,
        }
    }

    /// Replaces the text, carrying its styled stretches along.
    pub fn set_text(&mut self, text: String) {
        if let Some(rich_text) = self.rich.as_mut().filter(|r| r.text == self.text) {
            rich_text.rebase(&text);
        }
        self.text = text;
        if self.rich.as_ref().is_some_and(|r| r.spans.is_empty()) {
            self.rich = None;
        }
    }

    /// Applies `mark` to the bytes of `range` of the text, or with `None` takes their stretch styles off.
    pub fn format(&mut self, range: std::ops::Range<usize>, mark: Option<Mark>) {
        let rich_text = self.rich.get_or_insert_with(|| RichText::new(&self.text));
        if rich_text.text != self.text {
            *rich_text = RichText::new(&self.text);
        }
        match mark {
            Some(mark) => rich_text.mark(range, mark),
            None => rich_text.clear(range),
        }
        if rich_text.spans.is_empty() {
            self.rich = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extra::StrokeStyle;

    #[test]
    fn a_dashed_stroke_keeps_a_lines_own_flag_in_step_and_a_shape_stores_its_width() {
        let mut line = Element::new(
            ElementId(1),
            ElementKind::Line(Line::default()),
            Rect::new(0.0, 0.0, 10.0, 10.0),
            "",
        );
        line.set_stroke_dash(StrokeStyle::Dotted);
        assert!(line.line().is_some_and(|l| l.dashed));
        assert_eq!(line.stroke_dash(), StrokeStyle::Dotted);
        line.set_stroke_dash(StrokeStyle::Solid);
        assert!(line.line().is_some_and(|l| !l.dashed));

        let mut shape = Element::new(
            ElementId(2),
            ElementKind::Shape {
                shape: "rectangle".into(),
            },
            Rect::new(0.0, 0.0, 10.0, 10.0),
            "",
        );
        assert_eq!(shape.stroke_width(), 1.0);
        shape.set_stroke_width(2.5);
        assert_eq!(shape.stroke_width(), 2.5);
    }
}
