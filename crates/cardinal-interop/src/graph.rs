//! Read-only queries over a [`Diagram`] shared by the exporters.
//!
//! The conceptual helpers ([`attr_tree`], [`legs`], [`triangle_members`]) recover entities,
//! attributes, relationship ends and specializations from the line graph. The logical
//! helpers ([`tables`], [`pk_fields`], [`fk_cards`], [`not_null`]) interpret table fields and
//! constraints. Keeping them here means every output format agrees on what a key or a
//! cardinality is.

use std::collections::HashSet;

use cardinal_core::*;

/// True for plain and associative entities, the two kinds that can own attributes and join relationships.
pub(crate) fn is_entity(k: &ElementKind) -> bool {
    matches!(k, ElementKind::Entity | ElementKind::AssociativeEntity)
}

/// An attribute and its sub-attributes, as found by [`attr_tree`].
pub(crate) struct AttrNode<'a> {
    pub el: &'a Element,
    pub attr: &'a Attribute,
    pub children: Vec<AttrNode<'a>>,
}

impl AttrNode<'_> {
    /// True when the attribute has sub-attributes.
    pub fn is_composite(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Collects the attributes attached to `owner`, recursing into composite attributes.
///
/// `seen` is shared across owners: an attribute linked to two owners is listed once, under the first one walked.
// `seen` is shared across owners: an attribute linked to two owners is listed once, under the first one walked.
pub(crate) fn attr_tree<'a>(
    d: &'a Diagram,
    owner: ElementId,
    seen: &mut HashSet<ElementId>,
) -> Vec<AttrNode<'a>> {
    seen.insert(owner);
    let mut out = Vec::new();
    for n in d.neighbors(owner) {
        if seen.contains(&n) {
            continue;
        }
        let Some(el) = d.get(n) else { continue };
        if let ElementKind::Attribute(a) = &el.kind {
            seen.insert(n);
            let children = attr_tree(d, n, seen);
            out.push(AttrNode {
                el,
                attr: a,
                children,
            });
        }
    }
    out
}

/// Flattens `n` into its leaf attributes, paired with their dotted path (`address.street`). `prefix` is the path of the parent.
pub(crate) fn leaves<'a, 'b>(
    n: &'b AttrNode<'a>,
    prefix: &str,
    out: &mut Vec<(String, &'b AttrNode<'a>)>,
) {
    let path = if prefix.is_empty() {
        n.el.text.clone()
    } else {
        format!("{prefix}.{}", n.el.text)
    };
    if n.children.is_empty() {
        out.push((path, n));
    } else {
        for c in &n.children {
            leaves(c, &path, out);
        }
    }
}

/// One entity taking part in a relationship.
#[derive(Clone, Debug)]
pub(crate) struct Leg {
    pub entity: ElementId,
    pub card: Card,
    /// Role name typed on the cardinality label, trimmed. Empty when none.
    pub role: String,
}

/// Lists the entities joined to relationship `rel`, one [`Leg`] per line.
///
/// The card is the label on the line, which sits at the entity end (Heuser: how many instances of that entity relate to one instance of the other side). Lines without a label count as `0..N`.
// The card is the label on the line, which sits at the entity end (Heuser: how many instances of that entity relate to one instance of the other side).
pub(crate) fn legs(d: &Diagram, rel: ElementId) -> Vec<Leg> {
    d.lines_of(rel)
        .filter_map(|le| {
            let l = le.line()?;
            let other = if l.a.element == Some(rel) {
                l.b.element?
            } else {
                l.a.element?
            };
            if other == rel || !is_entity(&d.get(other)?.kind) {
                return None;
            }
            let (card, role) = match d.card_of_line(le.id).map(|c| &c.kind) {
                Some(ElementKind::Cardinality(c)) => (c.card, c.role.trim().to_string()),
                _ => (Card::ZeroMany, String::new()),
            };
            Some(Leg {
                entity: other,
                card,
                role,
            })
        })
        .collect()
}

/// Returns the general entity of a specialization triangle and its specialized (child) entities, without duplicates.
///
/// The general entity is `None` when the triangle is not connected to one.
pub(crate) fn triangle_members(d: &Diagram, t: ElementId) -> (Option<ElementId>, Vec<ElementId>) {
    let general = d.triangle_general(t);
    let mut children = Vec::new();
    for le in d.lines_of(t) {
        let Some(l) = le.line() else { continue };
        let other = if l.a.element == Some(t) {
            l.b.element
        } else {
            l.a.element
        };
        let Some(o) = other else { continue };
        if Some(o) == general {
            continue;
        }
        if d.get(o)
            .is_some_and(|x| matches!(x.kind, ElementKind::Entity | ElementKind::AssociativeEntity))
            && !children.contains(&o)
        {
            children.push(o);
        }
    }
    (general, children)
}

/// Cardinalities on the two ends of `line`, as `(at child, at the other end)`.
///
/// Either is `None` when the end has no label. When both ends touch `child`, the `b` end counts as the child's.
pub(crate) fn line_cards(
    d: &Diagram,
    line: ElementId,
    child: ElementId,
) -> (Option<Card>, Option<Card>) {
    let Some(l) = d.get(line).and_then(|e| e.line()) else {
        return (None, None);
    };
    let child_at_b = l.b.element == Some(child) && l.a.element != Some(child);
    let mut mine = None;
    let mut other = None;
    for e in &d.elements {
        if let ElementKind::Cardinality(c) = &e.kind {
            if c.line == Some(line) {
                if c.at_b == child_at_b {
                    mine = mine.or(Some(c.card));
                } else {
                    other = other.or(Some(c.card));
                }
            }
        }
    }
    (mine, other)
}

/// Cardinalities of a foreign key as `(child side, parent side)`.
///
/// Falls back to `0..N` for the child and `1..1` for the parent when the originating line has no labels.
pub(crate) fn fk_cards(d: &Diagram, child: ElementId, c: &Constraint) -> (Card, Card) {
    let (mine, other) = c
        .line
        .map(|l| line_cards(d, l, child))
        .unwrap_or((None, None));
    (
        mine.unwrap_or(Card::ZeroMany),
        other.unwrap_or(Card::OneOne),
    )
}

/// Iterates the elements that are logical tables, with their table data.
pub(crate) fn tables(d: &Diagram) -> impl Iterator<Item = (&Element, &Table)> {
    d.elements.iter().filter_map(|e| e.table().map(|t| (e, t)))
}

/// Names of the fields at `idx`. An index outside the table renders as `#i` rather than failing.
pub(crate) fn col_names(t: &Table, idx: &[usize]) -> Vec<String> {
    idx.iter()
        .map(|&i| {
            t.fields
                .get(i)
                .map(|f| f.name.clone())
                .unwrap_or_else(|| format!("#{i}"))
        })
        .collect()
}

/// True when field `i` cannot be null: it is a primary key (flag or constraint) or its complement contains `NOT NULL`.
///
/// An out-of-range index returns false.
pub(crate) fn not_null(t: &Table, i: usize) -> bool {
    let Some(f) = t.fields.get(i) else {
        return false;
    };
    f.primary_key
        || in_pk(t, i)
        || f.complement
            .to_uppercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .any(|w| w == ["NOT", "NULL"])
}

/// True when a primary-key constraint lists field `i`.
pub(crate) fn in_pk(t: &Table, i: usize) -> bool {
    t.constraints
        .iter()
        .any(|c| c.kind == ConstraintKind::PrimaryKey && c.fields.contains(&i))
}

/// Indices of the primary-key fields.
///
/// A primary-key constraint wins; otherwise the fields flagged `primary_key` are used, skipping separators.
pub(crate) fn pk_fields(t: &Table) -> Vec<usize> {
    if let Some(c) = t
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::PrimaryKey && !c.fields.is_empty())
    {
        return c.fields.clone();
    }
    t.fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.primary_key && !f.separator)
        .map(|(i, _)| i)
        .collect()
}

/// True when field `i` is unique on its own, via its flag or a single-column unique constraint.
pub(crate) fn is_unique_col(t: &Table, i: usize) -> bool {
    t.fields.get(i).is_some_and(|f| f.unique)
        || t.constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::Unique && c.fields == [i])
}

/// Joins the dictionary text and the notes with a newline, dropping whichever is blank.
pub(crate) fn describe(dictionary: &str, notes: &str) -> String {
    match (dictionary.trim(), notes.trim()) {
        ("", n) => n.to_string(),
        (d, "") => d.to_string(),
        (d, n) => format!("{d}\n{n}"),
    }
}

/// Iterates specialization triangles; the flag is true for a union (category) and false for a plain specialization.
pub(crate) fn triangles(d: &Diagram) -> impl Iterator<Item = (&Element, &Specialization, bool)> {
    d.elements.iter().filter_map(|e| match &e.kind {
        ElementKind::Specialization(s) => Some((e, s, false)),
        ElementKind::Union(s) => Some((e, s, true)),
        _ => None,
    })
}

/// Text of element `id`, or an empty string when it does not exist.
pub(crate) fn name_of(d: &Diagram, id: ElementId) -> String {
    d.get(id).map(|e| e.text.clone()).unwrap_or_default()
}
