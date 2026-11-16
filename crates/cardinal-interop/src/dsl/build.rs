//! Builds a [`cardinal_core::Diagram`] from the parsed syntax tree.
//!
//! `conceptual` and `logical` create the elements of each model kind and resolve names to ids; `layout_match` carries
//! positions over from an existing diagram when applying text, and `place` finds room for what is new.
//! Every created element goes through [`cardinal_core::edit`], so it has the same defaults as one made in the editor.

use std::collections::{HashMap, HashSet};

use cardinal_core::edit;
use cardinal_core::layout;
use cardinal_core::*;
use cardinal_i18n::tr;

use conceptual::build_conceptual;
use logical::build_logical;

use super::parse::*;
use super::print::{derived_constraints, walk};
use super::ParseError;
use crate::graph;

mod conceptual;
mod layout_match;
mod logical;
mod place;

pub(crate) use layout_match::keep_layout;
pub use place::place_new;

/// Builder state: the diagram under construction, collected errors, and the name-to-element indexes used to resolve references.
struct B {
    diagram: Diagram,
    errs: Vec<ParseError>,
    entities: HashMap<String, ElementId>,
    tables: HashMap<String, ElementId>,
}

impl B {
    fn err(&mut self, pos: Pos, msg: impl Into<String>) {
        self.errs.push(ParseError::new(pos.line, pos.col, msg));
    }
    /// Resolves an entity or associative entity by name, reporting an error if it is not declared.
    fn entity(&mut self, n: &Name) -> Option<ElementId> {
        let r = self.entities.get(&n.text).copied();
        if r.is_none() {
            self.err(n.pos, tr!("interop.dsl.entity_not_declared", name = n.text));
        }
        r
    }
    /// Resolves a table by name, reporting an error if it is not declared.
    fn table(&mut self, n: &Name) -> Option<ElementId> {
        let r = self.tables.get(&n.text).copied();
        if r.is_none() {
            self.err(n.pos, tr!("interop.dsl.table_not_declared", name = n.text));
        }
        r
    }
    /// Sets the notes and dictionary of `id` from its clauses, clearing them when the clause is absent.
    fn describe(&mut self, id: ElementId, clauses: &Clauses) {
        if let Some(element) = self.diagram.get_mut(id) {
            element.notes = clauses.notes.clone().unwrap_or_default();
            element.dictionary = clauses.dictionary.clone().unwrap_or_default();
        }
    }
    /// Sets the cardinality and role of an existing cardinality label.
    fn set_card(&mut self, id: ElementId, card: Card, role: &str) {
        if let Some(ElementKind::Cardinality(card_label)) =
            self.diagram.get_mut(id).map(|e| &mut e.kind)
        {
            card_label.card = card;
            card_label.role = role.to_string();
        }
    }
}

/// Adds a connector between two elements, anchored at their default points. `smart` enables automatic routing.
fn add_line(diagram: &mut Diagram, a: ElementId, element_id: ElementId, smart: bool) -> ElementId {
    let pa = diagram.get(a).map(layout::anchor).unwrap_or_default();
    let pb = diagram
        .get(element_id)
        .map(layout::anchor)
        .unwrap_or_default();
    diagram.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(a),
                arrow: false,
                ..Default::default()
            },
            line_end: LineEnd {
                element: Some(element_id),
                arrow: false,
                ..Default::default()
            },
            points: vec![pa, pb],
            smart,
            ..Line::default()
        }),
        Rect::default(),
        "",
    )
}

/// Adds a cardinality label to `line`, at its `b` end when `at_b`.
fn add_card(diagram: &mut Diagram, line: ElementId, card: Card, at_b: bool) -> ElementId {
    diagram.add(
        ElementKind::Cardinality(CardLabel {
            card,
            role: String::new(),
            line: Some(line),
            manual: false,
            at_b,
        }),
        Rect::new(0.0, 0.0, 35.0, 15.0),
        "",
    )
}

/// Creates the attribute `a` under `owner` (or free-standing when `None`), then its sub-attributes, recursively.
fn attach(b: &mut B, owner: Option<ElementId>, attr_decl: &AttrDecl) {
    let at = owner
        .and_then(|o| b.diagram.get(o))
        .map(|o| Point::new(o.bounds.right() + 60.0, o.bounds.center().y))
        .unwrap_or_default();
    let made = edit::attach_attribute(&mut b.diagram, owner, at, attr_decl.identifier);
    let id = made[0];
    if let Some(element) = b.diagram.get_mut(id) {
        element.text = attr_decl.name.text.clone();
        element.bounds.w = edit::attribute_width(&attr_decl.name.text);
        element.notes = attr_decl.clauses.notes.clone().unwrap_or_default();
        element.dictionary = attr_decl.clauses.dictionary.clone().unwrap_or_default();
        if let ElementKind::Attribute(attribute) = &mut element.kind {
            attribute.identifier = attr_decl.identifier;
            attribute.optional = attr_decl.optional;
            attribute.multivalued = attr_decl.card.is_some();
            if let Some((min, max)) = &attr_decl.card {
                attribute.card_min = min.clone();
                attribute.card_max = max.clone();
            }
            attribute.data_type = attr_decl.ty.clone().unwrap_or_default();
        }
    }
    for c in &attr_decl.children {
        attach(b, Some(id), c);
    }
}

/// Creates text notes and legends, which are valid in both model kinds.
fn build_accessories(b: &mut B, model: &Model) {
    for (decl, _) in &model.decls {
        match decl {
            Decl::Text {
                text,
                title,
                clauses,
            } => {
                let id = edit::create(&mut b.diagram, ElementKind::Text, Point::default());
                if let Some(element) = b.diagram.get_mut(id) {
                    element.text = text.clone();
                    let lines = text.lines().count().max(1) as f32;
                    element.bounds.h = element
                        .bounds
                        .h
                        .max(16.0 * lines + 12.0 + if title.is_some() { 19.0 } else { 0.0 });
                    if let Some(t) = title {
                        element
                            .extra
                            .insert(cardinal_core::extra::TITLE.into(), t.clone());
                    }
                }
                b.describe(id, clauses);
            }
            Decl::Legend {
                title,
                items,
                clauses,
            } => {
                let h =
                    12.0 + 18.0 * (items.len() as f32 + if title.is_empty() { 0.0 } else { 1.0 });
                let id = b.diagram.add(
                    ElementKind::Legend {
                        items: items
                            .iter()
                            .map(|(t, c)| LegendItem {
                                text: t.clone(),
                                color: *c,
                            })
                            .collect(),
                    },
                    Rect::new(0.0, 0.0, 150.0, h.max(30.0)),
                    title.clone(),
                );
                b.describe(id, clauses);
            }
            _ => {}
        }
    }
}

/// Turns a parsed [`Model`] into a diagram.
///
/// The kind comes from the header; without one, logical if there is any table, else `existing`'s kind, else conceptual.
/// Declarations of the wrong kind are errors. Name, author and notes fall back to `existing`, then to a default title.
/// Elements are created at the origin; [`place_new`] or [`keep_layout`] position them afterwards.
pub(crate) fn build(model: &Model, existing: Option<&Diagram>) -> Result<Diagram, Vec<ParseError>> {
    let mut errs = Vec::new();
    let has_logical = model.decls.iter().any(|(d, _)| d.is_logical());
    let kind = match &model.header.kind {
        Some((k, _)) => *k,
        None if has_logical => DiagramKind::Logical,
        None => existing
            .map(|e| e.kind)
            .filter(|k| matches!(k, DiagramKind::Conceptual | DiagramKind::Logical))
            .unwrap_or(DiagramKind::Conceptual),
    };
    for (decl, pos) in &model.decls {
        let wrong = match kind {
            DiagramKind::Logical => decl.is_conceptual(),
            _ => decl.is_logical(),
        };
        if wrong {
            let what = if kind == DiagramKind::Logical {
                tr!("interop.dsl.logical_only_tables")
            } else {
                tr!("interop.dsl.conceptual_no_tables")
            };
            errs.push(ParseError::new(pos.line, pos.col, what));
        }
    }
    let name = model
        .header
        .name
        .clone()
        .or_else(|| existing.map(|e| e.name.clone()))
        .unwrap_or_else(|| tr!("interop.untitled_model").into());
    let mut diagram = Diagram::new(kind, name);
    diagram.author = model.header.author.clone().unwrap_or_default();
    diagram.notes = model.header.notes.clone().unwrap_or_default();
    if let Some(e) = existing.filter(|e| e.kind == kind) {
        diagram.extra = e.extra.clone();
    }
    let mut b = B {
        diagram,
        errs,
        entities: HashMap::new(),
        tables: HashMap::new(),
    };
    if b.errs.is_empty() {
        match kind {
            DiagramKind::Logical => build_logical(&mut b, model),
            _ => build_conceptual(&mut b, model),
        }
        build_accessories(&mut b, model);
    }
    if b.errs.is_empty() {
        Ok(b.diagram)
    } else {
        b.errs.sort_by_key(|e| (e.line, e.col));
        Err(b.errs)
    }
}
