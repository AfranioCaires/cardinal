//! Builds logical elements: tables with fields and constraints, and the lines for foreign keys and links.

use super::*;

/// Resolves column references of `table` to field indices, reporting unknown names. `#n` references are taken as is.
fn resolve_cols(b: &mut B, table: ElementId, cols: &[ColRef]) -> Vec<usize> {
    let tname = b
        .diagram
        .get(table)
        .map(|e| e.text.clone())
        .unwrap_or_default();
    let fields: Vec<(String, bool)> = b
        .diagram
        .get(table)
        .and_then(|e| e.table())
        .map(|t| {
            t.fields
                .iter()
                .map(|f| (f.name.clone(), f.separator))
                .collect()
        })
        .unwrap_or_default();
    let mut out = Vec::new();
    for c in cols {
        match c {
            ColRef::Index(i) => out.push(*i),
            ColRef::Name(n) => match fields.iter().position(|(f, sep)| !sep && *f == n.text) {
                Some(i) => out.push(i),
                None => b.err(
                    n.pos,
                    tr!("interop.dsl.no_such_field", field = n.text, table = tname),
                ),
            },
        }
    }
    out
}

/// Creates tables, then their constraints and the lines that draw foreign keys, then free `link`s.
///
/// Constraints implied by field flags (`pk`, `unique`) come from [`derived_constraints`]
/// unless the block is marked `explicit constraints;`.
pub(super) fn build_logical(b: &mut B, model: &Model) {
    let mut ids: Vec<Option<ElementId>> = Vec::new();
    for (decl, _) in &model.decls {
        let id = match decl {
            Decl::Table {
                name,
                clauses,
                fields,
                ..
            } => {
                let fs: Vec<Field> = fields
                    .iter()
                    .map(|f| {
                        if f.separator {
                            Field {
                                separator: true,
                                ..Field::default()
                            }
                        } else {
                            Field {
                                name: f.name.text.clone(),
                                data_type: f.ty.clone().unwrap_or_default(),
                                complement: f.complement.clone().unwrap_or_default(),
                                primary_key: f.pk,
                                foreign_key: f.fk,
                                unique: f.unique,
                                separator: false,
                                notes: f.clauses.notes.clone().unwrap_or_default(),
                                dictionary: f.clauses.dictionary.clone().unwrap_or_default(),
                                depth: 0,
                                collapsed: false,
                            }
                        }
                    })
                    .collect();
                let id = edit::create(
                    &mut b.diagram,
                    ElementKind::Table(Table {
                        fields: fs,
                        constraints: Vec::new(),
                        show_constraints: true,
                    }),
                    Point::default(),
                );
                if let Some(element) = b.diagram.get_mut(id) {
                    element.text = name.text.clone();
                }
                b.describe(id, clauses);
                b.tables.entry(name.text.clone()).or_insert(id);
                Some(id)
            }
            _ => None,
        };
        ids.push(id);
    }
    let mut fk_lines: Vec<(ElementId, usize, ElementId, LineSpec)> = Vec::new();
    for (i, (decl, _)) in model.decls.iter().enumerate() {
        let Decl::Table { cons, exact, .. } = decl else {
            continue;
        };
        let Some(id) = ids[i] else { continue };
        let constraints = match cons {
            None => {
                let fields = b
                    .diagram
                    .get(id)
                    .and_then(|e| e.table())
                    .map(|t| t.fields.clone())
                    .unwrap_or_default();
                derived_constraints(&fields)
            }
            Some(list) => {
                let mut out = Vec::new();
                for c in list {
                    let fields = resolve_cols(b, id, &c.cols);
                    let mut constraint = Constraint {
                        kind: match c.kind {
                            ConsKind::Pk => ConstraintKind::PrimaryKey,
                            ConsKind::Unique => ConstraintKind::Unique,
                            ConsKind::Fk => ConstraintKind::ForeignKey,
                        },
                        name: c.name.clone().unwrap_or_default(),
                        fields,
                        on_delete: c.on_delete.clone().unwrap_or_default(),
                        on_update: c.on_update.clone().unwrap_or_default(),
                        ..Default::default()
                    };
                    if let Some((t, rc)) = &c.target {
                        if let Some(p) = b.table(t) {
                            constraint.references = Some(p);
                            if let Some(rc) = rc {
                                constraint.referenced_fields = resolve_cols(b, p, rc);
                            }
                            if p != id && c.line != LineSpec::NoLine {
                                fk_lines.push((id, out.len(), p, c.line.clone()));
                            }
                        }
                    }
                    out.push(constraint);
                }
                // Flags not covered by a line of their kind still count: `Number: INT pk;` next to an `fk (...)` line keeps its key.
                let fields = b
                    .diagram
                    .get(id)
                    .and_then(|e| e.table())
                    .map(|t| t.fields.clone())
                    .unwrap_or_default();
                let derived = if *exact {
                    Vec::new()
                } else {
                    derived_constraints(&fields)
                };
                let mut extra = Vec::new();
                for dc in derived {
                    let covered = match dc.kind {
                        ConstraintKind::PrimaryKey => {
                            out.iter().any(|c| c.kind == ConstraintKind::PrimaryKey)
                        }
                        _ => out.iter().any(|c| {
                            c.kind == ConstraintKind::Unique && c.fields.contains(&dc.fields[0])
                        }),
                    };
                    if !covered {
                        extra.push(dc);
                    }
                }
                let shift = extra.len();
                for fl in fk_lines.iter_mut().filter(|fl| fl.0 == id) {
                    fl.1 += shift;
                }
                extra.extend(out);
                extra
            }
        };
        if let Some(ElementKind::Table(t)) = b.diagram.get_mut(id).map(|e| &mut e.kind) {
            for c in &constraints {
                for &f in &c.fields {
                    if let Some(field) = t.fields.get_mut(f) {
                        match c.kind {
                            ConstraintKind::PrimaryKey => field.primary_key = true,
                            ConstraintKind::Unique => field.unique = true,
                            ConstraintKind::ForeignKey => field.foreign_key = true,
                        }
                    }
                }
            }
            t.constraints = constraints;
        }
    }
    let pks: std::collections::HashMap<ElementId, Vec<usize>> = b
        .diagram
        .elements
        .iter()
        .filter_map(|e| {
            let table = e.table()?;
            let pk = table
                .constraints
                .iter()
                .find(|c| c.kind == ConstraintKind::PrimaryKey)?;
            Some((e.id, pk.fields.clone()))
        })
        .collect();
    for e in b.diagram.elements.iter_mut() {
        if let ElementKind::Table(t) = &mut e.kind {
            for c in t
                .constraints
                .iter_mut()
                .filter(|c| c.kind == ConstraintKind::ForeignKey && c.referenced_fields.is_empty())
            {
                if let Some(pk) = c.references.and_then(|r| pks.get(&r)) {
                    c.referenced_fields = pk.clone();
                }
            }
        }
    }
    for (child, ci, parent, spec) in fk_lines {
        let saved = b.diagram.get(child).and_then(|e| e.table()).cloned();
        let made = edit::connect_tables(&mut b.diagram, child, parent);
        if let (Some(saved), Some(ElementKind::Table(t))) =
            (saved, b.diagram.get_mut(child).map(|e| &mut e.kind))
        {
            *t = saved;
        }
        let Ok(made) = made else { continue };
        let (line, c_child, c_parent) = (made[0], made[1], made[2]);
        let (a, p) = match spec {
            LineSpec::Cards(a, card) => (a, card),
            _ => (Card::ZeroMany, Card::OneOne),
        };
        b.set_card(c_child, a, "");
        b.set_card(c_parent, p, "");
        if let Some(ElementKind::Table(table)) = b.diagram.get_mut(child).map(|e| &mut e.kind) {
            if let Some(constraint) = table.constraints.get_mut(ci) {
                constraint.line = Some(line);
            }
        }
    }
    for (decl, _) in &model.decls {
        if let Decl::Link {
            a: name,
            b: bn,
            cards,
        } = decl
        {
            let (Some(x), Some(y)) = (b.table(name), b.table(bn)) else {
                continue;
            };
            let element_id = add_line(&mut b.diagram, x, y, true);
            if let Some((ca, cb)) = cards {
                add_card(&mut b.diagram, element_id, *ca, false);
                add_card(&mut b.diagram, element_id, *cb, true);
            }
        }
    }
}
