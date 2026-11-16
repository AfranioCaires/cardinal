//! Builds logical elements: tables with fields and constraints, and the lines for foreign keys and links.

use super::*;

/// Resolves column references of `table` to field indices, reporting unknown names. `#n` references are taken as is.
fn resolve_cols(builder: &mut B, table: ElementId, cols: &[ColRef]) -> Vec<usize> {
    let tname = builder
        .diagram
        .get(table)
        .map(|e| e.text.clone())
        .unwrap_or_default();
    let fields: Vec<(String, bool)> = builder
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
    for column in cols {
        match column {
            ColRef::Index(i) => out.push(*i),
            ColRef::Name(name) => {
                match fields.iter().position(|(f, sep)| !sep && *f == name.text) {
                    Some(i) => out.push(i),
                    None => builder.err(
                        name.pos,
                        tr!(
                            "interop.dsl.no_such_field",
                            field = name.text,
                            table = tname
                        ),
                    ),
                }
            }
        }
    }
    out
}

/// Creates tables, then their constraints and the lines that draw foreign keys, then free `link`s.
///
/// Constraints implied by field flags (`pk`, `unique`) come from [`derived_constraints`]
/// unless the block is marked `explicit constraints;`.
pub(super) fn build_logical(builder: &mut B, model: &Model) {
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
                    .map(|field| {
                        if field.separator {
                            Field {
                                separator: true,
                                ..Field::default()
                            }
                        } else {
                            Field {
                                name: field.name.text.clone(),
                                data_type: field.ty.clone().unwrap_or_default(),
                                complement: field.complement.clone().unwrap_or_default(),
                                primary_key: field.pk,
                                foreign_key: field.fk,
                                unique: field.unique,
                                separator: false,
                                notes: field.clauses.notes.clone().unwrap_or_default(),
                                dictionary: field.clauses.dictionary.clone().unwrap_or_default(),
                                depth: 0,
                                collapsed: false,
                            }
                        }
                    })
                    .collect();
                let id = edit::create(
                    &mut builder.diagram,
                    ElementKind::Table(Table {
                        fields: fs,
                        constraints: Vec::new(),
                        show_constraints: true,
                    }),
                    Point::default(),
                );
                if let Some(element) = builder.diagram.get_mut(id) {
                    element.text = name.text.clone();
                }
                builder.describe(id, clauses);
                builder.tables.entry(name.text.clone()).or_insert(id);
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
                let fields = builder
                    .diagram
                    .get(id)
                    .and_then(|e| e.table())
                    .map(|t| t.fields.clone())
                    .unwrap_or_default();
                derived_constraints(&fields)
            }
            Some(list) => {
                let mut out = Vec::new();
                for declared in list {
                    let fields = resolve_cols(builder, id, &declared.cols);
                    let mut constraint = Constraint {
                        kind: match declared.kind {
                            ConsKind::Pk => ConstraintKind::PrimaryKey,
                            ConsKind::Unique => ConstraintKind::Unique,
                            ConsKind::Fk => ConstraintKind::ForeignKey,
                        },
                        name: declared.name.clone().unwrap_or_default(),
                        fields,
                        on_delete: declared.on_delete.clone().unwrap_or_default(),
                        on_update: declared.on_update.clone().unwrap_or_default(),
                        ..Default::default()
                    };
                    if let Some((target, rc)) = &declared.target {
                        if let Some(referenced) = builder.table(target) {
                            constraint.references = Some(referenced);
                            if let Some(rc) = rc {
                                constraint.referenced_fields =
                                    resolve_cols(builder, referenced, rc);
                            }
                            if referenced != id && declared.line != LineSpec::NoLine {
                                fk_lines.push((id, out.len(), referenced, declared.line.clone()));
                            }
                        }
                    }
                    out.push(constraint);
                }
                // Flags not covered by a line of their kind still count: `Number: INT pk;` next to an `fk (...)` line keeps its key.
                let fields = builder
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
        if let Some(ElementKind::Table(table)) = builder.diagram.get_mut(id).map(|e| &mut e.kind) {
            for constraint in &constraints {
                for &index in &constraint.fields {
                    if let Some(field) = table.fields.get_mut(index) {
                        match constraint.kind {
                            ConstraintKind::PrimaryKey => field.primary_key = true,
                            ConstraintKind::Unique => field.unique = true,
                            ConstraintKind::ForeignKey => field.foreign_key = true,
                        }
                    }
                }
            }
            table.constraints = constraints;
        }
    }
    let pks: std::collections::HashMap<ElementId, Vec<usize>> = builder
        .diagram
        .elements
        .iter()
        .filter_map(|element| {
            let table = element.table()?;
            let pk = table
                .constraints
                .iter()
                .find(|c| c.kind == ConstraintKind::PrimaryKey)?;
            Some((element.id, pk.fields.clone()))
        })
        .collect();
    for element in builder.diagram.elements.iter_mut() {
        if let ElementKind::Table(table) = &mut element.kind {
            for constraint in table
                .constraints
                .iter_mut()
                .filter(|c| c.kind == ConstraintKind::ForeignKey && c.referenced_fields.is_empty())
            {
                if let Some(pk) = constraint.references.and_then(|r| pks.get(&r)) {
                    constraint.referenced_fields = pk.clone();
                }
            }
        }
    }
    for (child, ci, parent, spec) in fk_lines {
        let saved = builder.diagram.get(child).and_then(|e| e.table()).cloned();
        let made = edit::connect_tables(&mut builder.diagram, child, parent);
        if let (Some(saved), Some(ElementKind::Table(table))) =
            (saved, builder.diagram.get_mut(child).map(|e| &mut e.kind))
        {
            *table = saved;
        }
        let Ok(made) = made else { continue };
        let (line, c_child, c_parent) = (made[0], made[1], made[2]);
        let (child_card, parent_card) = match spec {
            LineSpec::Cards(child_card, parent_card) => (child_card, parent_card),
            _ => (Card::ZeroMany, Card::OneOne),
        };
        builder.set_card(c_child, child_card, "");
        builder.set_card(c_parent, parent_card, "");
        if let Some(ElementKind::Table(table)) = builder.diagram.get_mut(child).map(|e| &mut e.kind)
        {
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
            let (Some(from), Some(to)) = (builder.table(name), builder.table(bn)) else {
                continue;
            };
            let element_id = add_line(&mut builder.diagram, from, to, true);
            if let Some((ca, cb)) = cards {
                add_card(&mut builder.diagram, element_id, *ca, false);
                add_card(&mut builder.diagram, element_id, *cb, true);
            }
        }
    }
}
