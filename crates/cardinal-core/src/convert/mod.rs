//! Conceptual to logical conversion (Heuser, *Projeto de Banco de Dados*, ch. 5).
//!
//! [`convert`] builds a work-in-progress set of tables and links in a private context, then
//! turns it into a logical [`Diagram`]. Each construct has a rule module:
//! `attributes` (composite and multivalued attributes, hidden attributes),
//! `relationships` (1:1, 1:n, n:m, n-ary, self and associative entities) and
//! `specializations` (generalization and union). Whenever a construct has more than one
//! valid translation the conversion records a [`Decision`], using the choice found in
//! [`Options`] or else the recommended option. Every rule that fires also appends a
//! [`Step`], which gives the review UI its explanation and gives [`crate::sync`] a trace
//! from each logical table back to its conceptual sources. Problems never abort the
//! run: they are collected in [`Conversion::errors`] and a best-effort diagram is still
//! returned.
//!
//! The rules compare cardinalities with [`card_ordinal`] and keep legacy brModelo 3
//! behavior (naming, `FK_` prefixes, referential actions), so changing one alters generated
//! SQL for existing users.

use cardinal_i18n::tr;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::geom::{Point, Rect};
use crate::model::*;

/// Stable identity of a [`Decision`], persisted in a project's model link so a choice survives re-conversion.
///
/// Variants that carry an [`ElementId`] refer to the conceptual element the question
/// is about.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKey {
    /// Whether special characters in names are replaced by underscores.
    Naming,
    Attribute(ElementId),
    Specialization(ElementId),
    Union(ElementId),
    SelfRelationship(ElementId),
    Relationship(ElementId),
    /// Whether free texts and legends are copied to the logical model.
    Accessories,
}

/// One answer to a [`Decision`].
#[derive(Clone, Debug)]
pub struct DecisionOption {
    pub label: String,
    /// `false` when the option is invalid for this construct, for example an inline layout for an unbounded multivalued attribute.
    pub enabled: bool,
}

/// A question the conversion raised because the construct has several valid logical forms.
///
/// `chosen` is what was applied, and equals `recommended` unless [`Options`] holds a valid
/// different index.
#[derive(Clone, Debug)]
pub struct Decision {
    pub key: DecisionKey,
    pub title: String,
    pub detail: String,
    pub options: Vec<DecisionOption>,
    /// Index into `options` of the option Heuser's rules suggest.
    pub recommended: usize,
    /// Index into `options` that the conversion applied.
    pub chosen: usize,
    /// Conceptual elements the decision concerns, for highlighting.
    pub sources: Vec<ElementId>,
}

/// One rule application, in the order it ran.
#[derive(Clone, Debug)]
pub struct Step {
    /// Localized sentence describing what was done.
    pub rule: String,
    pub sources: Vec<ElementId>,
    /// Logical tables produced or touched, as ids in [`Conversion::logical`].
    pub results: Vec<ElementId>,
    /// The decision that picked this rule, or `None` when the rule was forced.
    pub decision: Option<DecisionKey>,
}

/// User answers to conversion [`Decision`]s.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Chosen option index per decision. Missing, out-of-range or disabled entries fall back to the recommendation.
    pub choices: BTreeMap<DecisionKey, usize>,
}

/// Everything [`convert`] produces.
pub struct Conversion {
    /// The generated logical diagram. Table ids are assigned from 1 in creation order.
    pub logical: Diagram,
    /// Every question asked, including those answered by default.
    pub decisions: Vec<Decision>,
    /// Explanation trace, one entry per rule application.
    pub steps: Vec<Step>,
    /// Localized problems such as an entity without identifier. Non-empty does not mean `logical` is unusable.
    pub errors: Vec<String>,
}

mod attributes;
mod build;
mod ctx;
mod relationships;
mod specializations;

use attributes::*;
use build::*;
use ctx::*;
use relationships::*;
use specializations::*;

/// Rank of a cardinality in brModelo 3's `TiposCard` order, `(1,1)` < `(0,1)` < `(1,n)` < `(0,n)`, which the relationship rules use to pick which end is the "one" side.
pub fn card_ordinal(c: Card) -> u8 {
    // Legacy TiposCard order; the conversion rules compare these ordinals.
    match c {
        Card::OneOne => 0,
        Card::ZeroOne => 1,
        Card::OneMany => 2,
        Card::ZeroMany => 3,
    }
}

/// Turns a conceptual name into a SQL-safe identifier the way brModelo 3 does.
///
/// Accents are removed, `!` is dropped, any other character outside `[A-Za-z0-9_]`
/// becomes `_`, and runs of `_` collapse into one. Leading and trailing whitespace
/// is trimmed first, so a trailing symbol leaves a trailing `_`.
///
/// # Examples
///
/// ```
/// use cardinal_core::convert::sanitize;
///
/// assert_eq!(sanitize("Customer Addréss"), "Customer_Address");
/// assert_eq!(sanitize("Price (USD)"), "Price_USD_");
/// ```
pub fn sanitize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_us = false;
    for ch in s.trim().chars() {
        let mapped = match crate::text::base_letter(ch) {
            '!' => None,
            c if c.is_ascii_alphanumeric() || c == '_' => Some(c),
            _ => Some('_'),
        };
        if let Some(m) = mapped {
            if m == '_' {
                if !last_us {
                    out.push('_');
                }
                last_us = true;
            } else {
                out.push(m);
                last_us = false;
            }
        }
    }
    out
}

fn is_upper(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic()) && !s.chars().any(|c| c.is_lowercase())
}

/// Converts a conceptual diagram into a logical one.
///
/// The order matters: entities become tables first, then attributes, then
/// specializations and unions, associative entities, relationships and finally
/// accessories; foreign keys are renamed last, once every table is final.
/// `src` is not modified. Calling it again with the same `opts` is deterministic.
pub fn convert(src: &Diagram, opts: &Options) -> Conversion {
    let mut cx = Ctx {
        src,
        opts,
        rename: false,
        tables: Vec::new(),
        links: Vec::new(),
        of_entity: HashMap::new(),
        decisions: Vec::new(),
        steps: Vec::new(),
        errors: Vec::new(),
    };

    let naming = cx.decide(
        DecisionKey::Naming,
        tr!("convert.naming.title").into(),
        tr!("convert.naming.detail").into(),
        vec![
            opt(tr!("convert.naming.replace")),
            opt(tr!("convert.naming.keep")),
        ],
        0,
        vec![],
    );
    cx.rename = naming == 0;

    let entities: Vec<&Element> = src.elements.iter().filter(|e| is_entity(&e.kind)).collect();
    for e in &entities {
        let t = cx.new_table(
            cx.name(&e.text),
            Point::new(e.bounds.x, e.bounds.y),
            vec![e.id],
        );
        cx.of_entity.insert(e.id, vec![t]);
        cx.step(
            tr!(
                "convert.step.entity",
                entity = e.text,
                table = cx.tables[t].name
            ),
            vec![e.id],
            vec![t],
            None,
        );
    }
    for e in &entities {
        let t = cx.table_of(e.id).unwrap();
        let mut seen = HashSet::new();
        let tree = attr_tree(src, e.id, &mut seen);
        convert_attributes(&mut cx, e, t, &tree);
        hidden_attributes(&mut cx, e, t);
        if cx.keys(t).is_empty()
            && !matches!(e.kind, ElementKind::AssociativeEntity)
            && !is_specialized_child(src, e.id)
        {
            cx.errors
                .push(tr!("convert.error.no_identifier", entity = e.text));
        }
    }

    convert_specializations(&mut cx);
    convert_unions(&mut cx);
    convert_associative(&mut cx);
    let rels: Vec<&Element> = src
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
        .collect();
    for r in &rels {
        convert_relationship(&mut cx, r);
    }

    let accessories: Vec<&Element> = src
        .elements
        .iter()
        .filter(|e| {
            matches!(e.kind, ElementKind::Text | ElementKind::Legend { .. }) && e.parent.is_none()
        })
        .collect();
    let copy_acc = if accessories.is_empty() {
        false
    } else {
        cx.decide(
            DecisionKey::Accessories,
            tr!("convert.accessories.title").into(),
            tr!("convert.accessories.detail", count = accessories.len()),
            vec![
                opt(tr!("convert.accessories.copy")),
                opt(tr!("convert.accessories.skip")),
            ],
            0,
            accessories.iter().map(|e| e.id).collect(),
        ) == 0
    };

    rename_fks(&mut cx);

    let logical = build(&cx, src, if copy_acc { &accessories } else { &[] });
    let table_ids = logical.1;
    let steps = cx
        .steps
        .iter()
        .map(|(rule, sources, tables, decision)| Step {
            rule: rule.clone(),
            sources: sources.clone(),
            results: tables
                .iter()
                .filter_map(|t| table_ids.get(t).copied())
                .collect(),
            decision: *decision,
        })
        .collect();
    Conversion {
        logical: logical.0,
        decisions: cx.decisions,
        steps,
        errors: cx.errors,
    }
}

/// Height of one field row in a logical table, in diagram units.
pub const ROW_H: f32 = 22.0;
/// Height of a logical table's title bar, in diagram units.
pub const HEADER_H: f32 = 30.0;

/// Width and height a table needs for `name` and `fields`, in diagram units.
///
/// Width follows the longest of the name and each `field type` pair at about 7.2
/// units per character with a floor of 150; an empty table still reserves one row.
pub fn estimate_table_size(name: &str, fields: &[Field]) -> (f32, f32) {
    let chars = fields
        .iter()
        .map(|f| f.name.chars().count() + f.data_type.chars().count() + 3 + f.depth as usize * 2)
        .chain(std::iter::once(name.chars().count()))
        .max()
        .unwrap_or(8);
    let w = (chars as f32 * 7.2 + 48.0).max(150.0);
    let rows = crate::model::visible_rows(fields).len();
    let h = HEADER_H + ROW_H * rows.max(1) as f32 + 8.0;
    (w, h)
}

#[cfg(test)]
mod tests;
