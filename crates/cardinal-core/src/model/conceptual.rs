//! Conceptual-model payloads carried by [`ElementKind`](super::ElementKind) variants.
//!
//! [`Card`] is the Heuser cardinality pair, [`Attribute`] and [`Specialization`] hold
//! the per-kind data of those elements, and [`CardLabel`] is the text box that shows a
//! [`Card`] next to a relationship line. [`SqlHints`] carries the column options an
//! attribute asks for when the conceptual model is converted to the logical one.

use serde::{Deserialize, Serialize};

use super::ElementId;

/// Minimum and maximum cardinality of one relationship end, in Heuser's `(min,max)` notation.
///
/// Only the four combinations of min `0|1` and max `1|n` exist; other bounds are
/// written as text in [`Attribute::card_min`] and [`Attribute::card_max`] instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Card {
    ZeroOne,
    #[default]
    OneOne,
    ZeroMany,
    OneMany,
}

impl Card {
    /// Every cardinality, in the order the editor lists them.
    pub const ALL: [Card; 4] = [Card::ZeroOne, Card::OneOne, Card::ZeroMany, Card::OneMany];

    /// Text drawn on the diagram, such as `"(0,n)"`. The letter `n` is part of the notation and is not translated.
    pub fn label(self) -> &'static str {
        match self {
            Card::ZeroOne => "(0,1)",
            Card::OneOne => "(1,1)",
            Card::ZeroMany => "(0,n)",
            Card::OneMany => "(1,n)",
        }
    }
    /// Minimum bound: `0` for optional participation, `1` for mandatory.
    pub fn min(self) -> u8 {
        matches!(self, Card::OneOne | Card::OneMany) as u8
    }
    /// Whether the maximum bound is `n` instead of `1`.
    pub fn is_many(self) -> bool {
        matches!(self, Card::ZeroMany | Card::OneMany)
    }
    /// Inverse of [`Card::min`] and [`Card::is_many`]: `min_zero` selects a minimum of `0`, `many` a maximum of `n`.
    pub fn from_min_max(min_zero: bool, many: bool) -> Card {
        [
            [Card::OneOne, Card::OneMany],
            [Card::ZeroOne, Card::ZeroMany],
        ][usize::from(min_zero)][usize::from(many)]
    }
}

/// Data of an attribute element in a conceptual diagram.
///
/// Cardinality is stored as free text so a diagram can say `(1,3)`; the converter
/// only distinguishes optional and multivalued attributes through the booleans.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attribute {
    pub identifier: bool,
    pub optional: bool,
    pub multivalued: bool,
    /// Lower bound shown for a multivalued attribute. Defaults to `"1"`.
    pub card_min: String,
    /// Upper bound shown for a multivalued attribute. Defaults to `"n"`.
    pub card_max: String,
    pub data_type: String,
    /// Which end of the owner the attribute circle sits on: `0` the left end of its bounds, any other value the right end (see [`crate::layout::attribute_circle`]).
    pub direction: u8,
    /// Column options applied when the logical model is generated. Omitted from saved files when empty.
    #[serde(default, skip_serializing_if = "SqlHints::is_empty")]
    pub sql: SqlHints,
}

/// Extra column options an attribute carries into the generated table field.
///
/// Every field defaults to off or empty, and saved files omit the ones that are.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SqlHints {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_null: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unique: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_increment: bool,
    /// Raw SQL default expression, without the `DEFAULT` keyword. Blank means no default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub default: String,
}

impl SqlHints {
    /// Whether no option is set, so the hints need not be serialized.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// SQL column suffix for these hints, such as `NOT NULL DEFAULT 0`.
    ///
    /// The order is `NOT NULL`, `DEFAULT`, `AUTO_INCREMENT`; the result is empty when nothing is set.
    pub fn complement(&self) -> String {
        super::Complement {
            not_null: self.not_null.then_some(true),
            default: Some(self.default.clone()),
            auto_increment: self.auto_increment,
            rest: Vec::new(),
        }
        .write()
    }
}

impl Attribute {
    /// Whether the attribute holds several values: flagged multivalued, with a maximum of `n` or above one. A
    /// maximum that is not a number counts as one. Such attributes become a table of their own.
    pub fn is_multivalued(&self) -> bool {
        let max = self.card_max.trim();
        self.multivalued
            && (max.eq_ignore_ascii_case("n") || max.parse::<usize>().is_ok_and(|k| k > 1))
    }
}

impl Default for Attribute {
    fn default() -> Self {
        Self {
            identifier: false,
            optional: false,
            multivalued: false,
            card_min: "1".into(),
            card_max: "n".into(),
            data_type: String::new(),
            direction: 0,
            sql: SqlHints::default(),
        }
    }
}

/// Data shared by specialization (triangle) and union elements.
///
/// A specialization is the Heuser generalization/specialization triangle; a union
/// reuses the same data and drawing with different conversion rules.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Specialization {
    /// Total participation: every instance of the general entity belongs to some specialization.
    pub total: bool,
    /// Exclusive (disjoint) specialization. Files written before this flag existed read as `true`.
    #[serde(default = "super::yes")]
    pub exclusive: bool,
    /// The entity the triangle apex attaches to. `None` means it is inferred from the
    /// nearest connected line (see [`Diagram::triangle_general`](super::Diagram::triangle_general)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub general: Option<ElementId>,
    /// Where the apex points: `0` up, `1` right, `2` down, `3` left (see [`crate::layout::triangle`]).
    #[serde(default)]
    pub direction: u8,
}

/// Text box that displays a [`Card`] next to one end of a relationship line.
///
/// The label is its own element so it can be selected and, when [`CardLabel::manual`]
/// is set, dragged away from its automatic position.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CardLabel {
    pub card: Card,
    /// Optional role name appended after the cardinality, as in `(1,n) works for`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    /// The line this label belongs to. `None` for a detached label, which is not positioned automatically.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<ElementId>,
    /// The user dragged the label, so layout keeps `bounds` instead of recomputing the position.
    #[serde(default)]
    pub manual: bool,
    /// Whether the label sits at the line's `b` end. Only read in logical diagrams; conceptual ones derive the end from which side is an entity.
    #[serde(default)]
    pub at_b: bool,
}
