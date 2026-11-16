//! Read-only queries over a [`Diagram`] shared by the exporters.
//!
//! The conceptual helpers ([`attr_tree`], [`legs`], [`triangle_members`]) recover entities,
//! attributes, relationship ends and specializations from the line graph. The logical
//! helpers ([`tables`], [`pk_fields`], [`fk_cards`], [`not_null`]) interpret table fields and
//! constraints. Keeping them here means every output format agrees on what a key or a
//! cardinality is.

use std::collections::HashSet;

use cardinal_core::*;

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
pub(crate) fn attr_tree<'a>(
    diagram: &'a Diagram,
    owner: ElementId,
    seen: &mut HashSet<ElementId>,
) -> Vec<AttrNode<'a>> {
    seen.insert(owner);
    let mut out = Vec::new();
    for neighbor in diagram.neighbors(owner) {
        if seen.contains(&neighbor) {
            continue;
        }
        let Some(el) = diagram.get(neighbor) else {
            continue;
        };
        if let ElementKind::Attribute(attribute) = &el.kind {
            seen.insert(neighbor);
            let children = attr_tree(diagram, neighbor, seen);
            out.push(AttrNode {
                el,
                attr: attribute,
                children,
            });
        }
    }
    out
}

/// Flattens `attr_node` into its leaf attributes, paired with their dotted path (`address.street`). `prefix` is the path of the parent.
pub(crate) fn leaves<'a, 'b>(
    attr_node: &'b AttrNode<'a>,
    prefix: &str,
    out: &mut Vec<(String, &'b AttrNode<'a>)>,
) {
    let path = if prefix.is_empty() {
        attr_node.el.text.clone()
    } else {
        format!("{prefix}.{}", attr_node.el.text)
    };
    if attr_node.children.is_empty() {
        out.push((path, attr_node));
    } else {
        for child in &attr_node.children {
            leaves(child, &path, out);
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
pub(crate) fn legs(diagram: &Diagram, rel: ElementId) -> Vec<Leg> {
    diagram
        .lines_of(rel)
        .filter_map(|le| {
            let line = le.line()?;
            let other = if line.a.element == Some(rel) {
                line.line_end.element?
            } else {
                line.a.element?
            };
            if other == rel || !diagram.get(other)?.kind.is_entity() {
                return None;
            }
            let (card, role) = match diagram.card_of_line(le.id).map(|c| &c.kind) {
                Some(ElementKind::Cardinality(label)) => {
                    (label.card, label.role.trim().to_string())
                }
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
pub(crate) fn triangle_members(
    diagram: &Diagram,
    element_id: ElementId,
) -> (Option<ElementId>, Vec<ElementId>) {
    let general = diagram.triangle_general(element_id);
    let mut children = Vec::new();
    for le in diagram.lines_of(element_id) {
        let Some(line) = le.line() else { continue };
        let other = if line.a.element == Some(element_id) {
            line.line_end.element
        } else {
            line.a.element
        };
        let Some(element_id) = other else { continue };
        if Some(element_id) == general {
            continue;
        }
        if diagram.get(element_id).is_some_and(|x| x.kind.is_entity())
            && !children.contains(&element_id)
        {
            children.push(element_id);
        }
    }
    (general, children)
}

/// Cardinalities on the two ends of `line`, as `(at child, at the other end)`.
///
/// Either is `None` when the end has no label. When both ends touch `child`, the `b` end counts as the child's.
pub(crate) fn line_cards(
    diagram: &Diagram,
    line: ElementId,
    child: ElementId,
) -> (Option<Card>, Option<Card>) {
    let Some(edge) = diagram.get(line).and_then(|e| e.line()) else {
        return (None, None);
    };
    let child_at_b = edge.line_end.element == Some(child) && edge.a.element != Some(child);
    let mut mine = None;
    let mut other = None;
    for element in &diagram.elements {
        if let ElementKind::Cardinality(card_label) = &element.kind {
            if card_label.line == Some(line) {
                if card_label.at_b == child_at_b {
                    mine = mine.or(Some(card_label.card));
                } else {
                    other = other.or(Some(card_label.card));
                }
            }
        }
    }
    (mine, other)
}

/// Cardinalities of a foreign key as `(child side, parent side)`.
///
/// Falls back to `0..N` for the child and `1..1` for the parent when the originating line has no labels.
pub(crate) fn fk_cards(
    diagram: &Diagram,
    child: ElementId,
    constraint: &Constraint,
) -> (Card, Card) {
    let (mine, other) = constraint
        .line
        .map(|l| line_cards(diagram, l, child))
        .unwrap_or((None, None));
    (
        mine.unwrap_or(Card::ZeroMany),
        other.unwrap_or(Card::OneOne),
    )
}

/// Iterates the elements that are logical tables, with their table data.
pub(crate) fn tables(diagram: &Diagram) -> impl Iterator<Item = (&Element, &Table)> {
    diagram
        .elements
        .iter()
        .filter_map(|e| e.table().map(|t| (e, t)))
}

/// Names of the fields at `idx`. An index outside the table renders as `#i` rather than failing.
pub(crate) fn col_names(table: &Table, idx: &[usize]) -> Vec<String> {
    idx.iter()
        .map(|&i| {
            table
                .fields
                .get(i)
                .map(|f| f.name.clone())
                .unwrap_or_else(|| format!("#{i}"))
        })
        .collect()
}

/// True when field `i` cannot be null: it is a primary key (flag or constraint) or its complement contains `NOT NULL`.
///
/// An out-of-range index returns false.
pub(crate) fn not_null(table: &Table, i: usize) -> bool {
    let Some(field) = table.fields.get(i) else {
        return false;
    };
    field.primary_key
        || in_pk(table, i)
        || field
            .complement
            .to_uppercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .any(|w| w == ["NOT", "NULL"])
}

/// True when a primary-key constraint lists field `i`.
pub(crate) fn in_pk(table: &Table, i: usize) -> bool {
    table
        .constraints
        .iter()
        .any(|c| c.kind == ConstraintKind::PrimaryKey && c.fields.contains(&i))
}

/// Indices of the primary-key fields.
///
/// A primary-key constraint wins; otherwise the fields flagged `primary_key` are used, skipping separators.
pub(crate) fn pk_fields(table: &Table) -> Vec<usize> {
    if let Some(constraint) = table
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::PrimaryKey && !c.fields.is_empty())
    {
        return constraint.fields.clone();
    }
    table
        .fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.primary_key && !f.separator)
        .map(|(i, _)| i)
        .collect()
}

/// True when field `i` is unique on its own, via its flag or a single-column unique constraint.
pub(crate) fn is_unique_col(table: &Table, i: usize) -> bool {
    table.fields.get(i).is_some_and(|f| f.unique)
        || table
            .constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::Unique && c.fields == [i])
}

/// Joins the dictionary text and the notes with a newline, dropping whichever is blank.
pub(crate) fn describe(dictionary: &str, notes: &str) -> String {
    match (dictionary.trim(), notes.trim()) {
        ("", notes) => notes.to_string(),
        (dictionary, "") => dictionary.to_string(),
        (dictionary, notes) => format!("{dictionary}\n{notes}"),
    }
}

/// Iterates specialization triangles; the flag is true for a union (category) and false for a plain specialization.
pub(crate) fn triangles(
    diagram: &Diagram,
) -> impl Iterator<Item = (&Element, &Specialization, bool)> {
    diagram.elements.iter().filter_map(|e| match &e.kind {
        ElementKind::Specialization(specialization) => Some((e, specialization, false)),
        ElementKind::Union(specialization) => Some((e, specialization, true)),
        _ => None,
    })
}

/// Text of element `id`, or an empty string when it does not exist.
pub(crate) fn name_of(diagram: &Diagram, id: ElementId) -> String {
    diagram.get(id).map(|e| e.text.clone()).unwrap_or_default()
}
