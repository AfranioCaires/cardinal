//! Elements: the single record type every diagram is made of.
//!
//! An [`Element`] pairs the data common to all shapes (id, bounds, text, style,
//! parent) with an [`ElementKind`] that selects the notation symbol and carries
//! its kind-specific payload. Serialization flattens the kind into the element with
//! a `type` tag, so renaming a variant or changing `rename_all` breaks saved files.

use std::collections::BTreeMap;

use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

use super::{Attribute, CardLabel, ElementId, Specialization, Style, Table};
use crate::geom::{Color, Point, Rect};

/// One end of a [`Line`]: the element it is glued to (if any) and whether it has an arrowhead.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LineEnd {
    /// `None` leaves the end free at the matching point of [`Line::points`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<ElementId>,
    #[serde(default)]
    pub arrow: bool,
}

/// A connector, possibly bent.
///
/// `points` holds the stored polyline; when the line is attached and `smart` is set,
/// the drawn path is recomputed by [`crate::layout::route`] and `points` is only a hint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub a: LineEnd,
    pub b: LineEnd,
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
}

impl Default for Line {
    fn default() -> Self {
        Self {
            a: LineEnd::default(),
            b: LineEnd::default(),
            points: Vec::new(),
            dashed: false,
            width: 1.0,
            open_arrow: true,
            smart: true,
        }
    }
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
    /// A named glyph from the [`crate::shapes`] catalogue, used by flowchart, activity, WBS and free diagrams.
    Shape {
        /// Catalogue id. Legacy ids are normalized by [`crate::shapes::deserialize_id`] on load.
        #[serde(deserialize_with = "crate::shapes::deserialize_id")]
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
}

impl ElementKind {
    /// Whether this is [`ElementKind::Line`].
    pub fn is_line(&self) -> bool {
        matches!(self, ElementKind::Line(_))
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
    /// Owning element, such as the entity an attribute belongs to. Removing or moving the parent affects this element too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ElementId>,
    /// Free-form settings keyed by [`crate::extra`] constants.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "super::extra::deserialize"
    )]
    pub extra: BTreeMap<String, String>,
}

fn is_default_style(s: &Style) -> bool {
    *s == Style::default()
}

impl Element {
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
            parent: None,
            extra: BTreeMap::new(),
        }
    }

    /// The [`Line`] payload when this is a line.
    pub fn line(&self) -> Option<&Line> {
        match &self.kind {
            ElementKind::Line(l) => Some(l),
            _ => None,
        }
    }
    pub fn line_mut(&mut self) -> Option<&mut Line> {
        match &mut self.kind {
            ElementKind::Line(l) => Some(l),
            _ => None,
        }
    }
    /// The table data when this element is a table, or `None` for any other kind.
    pub fn table(&self) -> Option<&Table> {
        match &self.kind {
            ElementKind::Table(t) => Some(t),
            _ => None,
        }
    }
}
