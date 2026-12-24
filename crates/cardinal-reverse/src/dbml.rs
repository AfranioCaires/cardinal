//! DBML importer (<https://dbml.dbdiagram.io/docs/>).
//!
//! `lex` and `parse` read the text into a plain description, and this module builds the logical diagram from it.
//! What the model has no place for (enums, sticky notes, plain indexes, checks) is kept in `extra` under `dbml.*`
//! keys, which the DBML writer puts back.

mod lex;
mod parse;

use cardinal_core::edit::add_foreign_key;
use cardinal_core::extra::{
    DBML_ALIAS, DBML_BLOCKS, DBML_CHECKS, DBML_DATABASE_TYPE, DBML_INDEXES, DBML_PROJECT,
};
use cardinal_core::geom::{Color, Rect};
use cardinal_core::model::*;
use cardinal_i18n::tr;
use cardinal_sql::Dialect;

use crate::{Imported, ReverseError};
use parse::{Document, Endpoint, Relation};

/// Imports the tables of a DBML file as a logical diagram, not yet laid out.
///
/// The diagram takes the `Project` name, and has none without one. Fails with [`ReverseError::Syntax`] for text
/// that is not valid DBML and [`ReverseError::NoTables`] when there is no `Table`.
pub fn import_dbml(text: &str) -> Result<Imported, ReverseError> {
    let mut document = parse::parse(text)?;
    if document.tables.is_empty() {
        return Err(ReverseError::NoTables);
    }
    let mut warnings = std::mem::take(&mut document.warnings);
    let diagram = build(document, &mut warnings);
    Ok(Imported { diagram, warnings })
}

/// The SQL dialect an imported DBML diagram names in its `database_type`, when Cardinal knows it.
pub fn dbml_dialect(diagram: &Diagram) -> Option<Dialect> {
    let name = diagram.extra.get(DBML_DATABASE_TYPE)?.to_ascii_lowercase();
    [
        ("postgres", Dialect::PostgreSql),
        ("mysql", Dialect::MySql),
        ("mariadb", Dialect::MySql),
        ("sqlite", Dialect::Sqlite),
        ("sql server", Dialect::SqlServer),
        ("sqlserver", Dialect::SqlServer),
        ("mssql", Dialect::SqlServer),
        ("oracle", Dialect::Oracle),
    ]
    .into_iter()
    .find_map(|(part, dialect)| name.contains(part).then_some(dialect))
}

/// A table already in the diagram, with the names it can be referred by.
struct Known {
    id: ElementId,
    name: String,
    alias: Option<String>,
}

/// Exact name, then alias, then either ignoring case.
fn find<'a>(known: &'a [Known], name: &str) -> Option<&'a Known> {
    known
        .iter()
        .find(|t| t.name == name)
        .or_else(|| known.iter().find(|t| t.alias.as_deref() == Some(name)))
        .or_else(|| known.iter().find(|t| t.name.eq_ignore_ascii_case(name)))
}

fn column_index(names: &[&str], name: &str) -> Option<usize> {
    names
        .iter()
        .position(|n| *n == name)
        .or_else(|| names.iter().position(|n| n.eq_ignore_ascii_case(name)))
}

fn color(text: Option<&String>) -> Option<Color> {
    text.and_then(|t| Color::from_hex(t))
}

/// Splits a column note into its description and the complement the DBML writer appends to it.
fn split_note(note: &str) -> (&str, Option<&str>) {
    const MARK: &str = "complement: ";
    if let Some(complement) = note.strip_prefix(MARK) {
        return ("", Some(complement));
    }
    match note.rsplit_once("\ncomplement: ") {
        Some((description, complement)) => (description, Some(complement)),
        None => (note, None),
    }
}

/// `in_key` says the column belongs to the primary key, which already implies `NOT NULL`.
fn field(column: &parse::Column, in_key: bool) -> Field {
    let (description, kept) = split_note(&column.note);
    let numbered_type = {
        let upper = column.data_type.to_ascii_uppercase();
        upper.contains("SERIAL") || upper.contains("IDENTITY")
    };
    let complement = kept.map_or_else(
        || {
            Complement {
                not_null: column.not_null.filter(|n| !(*n && in_key)),
                default: column.default.clone(),
                auto_increment: column.increment && !numbered_type,
                rest: Vec::new(),
            }
            .write()
        },
        str::to_string,
    );
    Field {
        name: column.name.clone(),
        data_type: column.data_type.clone(),
        complement,
        primary_key: column.primary_key,
        unique: column.unique,
        dictionary: description.to_string(),
        ..Field::default()
    }
}

/// Builds a table's fields and keys, and returns its lines of `indexes` that are not keys.
fn table_data(table: &parse::Table, warnings: &mut Vec<String>) -> (Table, Vec<String>) {
    let mut fields: Vec<Field> = Vec::new();
    for column in &table.columns {
        if fields.iter().any(|f| f.name == column.name) {
            warnings.push(tr!(
                "reverse.dbml.duplicate_column",
                line = column.line,
                table = table.name,
                column = column.name
            ));
            continue;
        }
        let in_key = column.primary_key
            || table.indexes.iter().any(|index| {
                index.primary_key
                    && index
                        .columns
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(&column.name))
            });
        fields.push(field(column, in_key));
    }
    let names: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
    let flagged: Vec<usize> = (0..fields.len())
        .filter(|&i| fields.get(i).is_some_and(|f| f.primary_key))
        .collect();
    let mut constraints: Vec<Constraint> = Vec::new();
    let mut plain = Vec::new();
    for index in &table.indexes {
        if !index.primary_key && !index.unique {
            plain.push(index.source.clone());
            continue;
        }
        let resolved: Option<Vec<usize>> = index
            .columns
            .iter()
            .map(|c| column_index(&names, c).filter(|&i| i < fields.len()))
            .collect();
        let Some(resolved) = resolved.filter(|r| !r.is_empty() && !index.expression) else {
            warnings.push(tr!("reverse.dbml.index_kept", line = index.line));
            plain.push(index.source.clone());
            continue;
        };
        let kind = if index.primary_key {
            ConstraintKind::PrimaryKey
        } else {
            ConstraintKind::Unique
        };
        for &i in &resolved {
            if let Some(field) = fields.get_mut(i) {
                field.primary_key |= index.primary_key;
                field.unique |= index.unique && resolved.len() == 1;
            }
        }
        constraints.push(Constraint {
            kind,
            name: index.name.clone(),
            fields: resolved,
            ..Default::default()
        });
    }
    let has_key = constraints
        .iter()
        .any(|c| c.kind == ConstraintKind::PrimaryKey);
    if !has_key && !flagged.is_empty() {
        let key = Constraint {
            kind: ConstraintKind::PrimaryKey,
            fields: flagged,
            ..Default::default()
        };
        constraints.insert(0, key);
    }
    for (i, field) in fields.iter().enumerate() {
        let covered = constraints.iter().any(|c| c.fields == [i]);
        if field.unique && !covered {
            constraints.push(Constraint {
                kind: ConstraintKind::Unique,
                fields: vec![i],
                ..Default::default()
            });
        }
    }
    let table = Table {
        fields,
        constraints,
        show_constraints: true,
    };
    (table, plain)
}

fn add_table(diagram: &mut Diagram, name: &str, table: Table) -> ElementId {
    let (w, h) = cardinal_core::convert::estimate_table_size(name, &table.fields);
    diagram.add(ElementKind::Table(table), Rect::new(0.0, 0.0, w, h), name)
}

fn build(document: Document, warnings: &mut Vec<String>) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Logical, document.name.clone());
    diagram.notes = document.note.clone();
    let settings = [
        (DBML_DATABASE_TYPE, document.database_type.clone()),
        (
            DBML_PROJECT,
            (!document.project.is_empty()).then(|| document.project.join("\n")),
        ),
        (
            DBML_BLOCKS,
            (!document.blocks.is_empty()).then(|| document.blocks.join("\n\n")),
        ),
    ];
    for (key, value) in settings {
        if let Some(value) = value {
            diagram.extra.insert(key.into(), value);
        }
    }

    let mut known: Vec<Known> = Vec::new();
    for table in &document.tables {
        if known.iter().any(|t| t.name == table.name) {
            warnings.push(tr!("reverse.dbml.duplicate_table", name = table.name));
            continue;
        }
        let (data, plain) = table_data(table, warnings);
        let id = add_table(&mut diagram, &table.name, data);
        if let Some(element) = diagram.get_mut(id) {
            element.dictionary = table.note.clone();
            element.style.fill = color(table.color.as_ref());
            let kept = [
                (DBML_ALIAS, table.alias.clone()),
                (DBML_INDEXES, (!plain.is_empty()).then(|| plain.join("\n"))),
                (DBML_CHECKS, table.checks.clone()),
            ];
            for (key, value) in kept {
                if let Some(value) = value {
                    element.extra.insert(key.into(), value);
                }
            }
        }
        known.push(Known {
            id,
            name: table.name.clone(),
            alias: table.alias.clone(),
        });
    }

    for reference in &document.refs {
        add_reference(&mut diagram, &known, reference, warnings);
    }

    for group in &document.groups {
        let mut members = Vec::new();
        for name in &group.tables {
            let Some(table) = find(&known, name) else {
                warnings.push(tr!(
                    "reverse.dbml.group_unknown_table",
                    line = group.line,
                    group = group.name,
                    table = name
                ));
                continue;
            };
            // A table sits in one group only.
            if diagram.get(table.id).is_some_and(|e| e.owner.is_none()) {
                members.push(table.id);
            }
        }
        let Some(id) = diagram.group(&members) else {
            continue;
        };
        if let Some(element) = diagram.get_mut(id) {
            element.text = group.name.clone();
            element.notes = group.note.clone();
            element.style.fill = color(group.color.as_ref());
        }
    }
    diagram
}

/// The table and the field indexes an end of a `Ref` names; an unknown one is a warning.
fn resolve(
    diagram: &Diagram,
    known: &[Known],
    endpoint: &Endpoint,
    line: usize,
    warnings: &mut Vec<String>,
) -> Option<(ElementId, Vec<usize>)> {
    let Some((id, table)) =
        find(known, &endpoint.table).and_then(|t| Some((t.id, diagram.get(t.id)?.table()?)))
    else {
        warnings.push(tr!(
            "reverse.dbml.ref_unknown_table",
            line = line,
            table = endpoint.table
        ));
        return None;
    };
    let names: Vec<&str> = table.fields.iter().map(|f| f.name.as_str()).collect();
    let mut fields = Vec::new();
    for column in &endpoint.columns {
        let Some(i) = column_index(&names, column) else {
            warnings.push(tr!(
                "reverse.dbml.ref_unknown_column",
                line = line,
                table = endpoint.table,
                column = column
            ));
            return None;
        };
        fields.push(i);
    }
    Some((id, fields))
}

fn add_reference(
    diagram: &mut Diagram,
    known: &[Known],
    reference: &parse::Ref,
    warnings: &mut Vec<String>,
) {
    let line = reference.line;
    let Some(left) = resolve(diagram, known, &reference.left, line, warnings) else {
        return;
    };
    let Some(right) = resolve(diagram, known, &reference.right, line, warnings) else {
        return;
    };
    if left.1.len() != right.1.len() {
        warnings.push(tr!("reverse.dbml.ref_column_count", line = line));
        return;
    }
    if reference.relation == Relation::ManyToMany {
        add_junction(diagram, left, right, line, warnings);
        return;
    }
    let (child, parent) = if reference.relation == Relation::OneToMany {
        (right, left)
    } else {
        (left, right)
    };
    let Some(table) = diagram.get(child.0).and_then(|e| e.table()) else {
        return;
    };
    let (_, parent_card) = table.foreign_key_cards(&child.1);
    let child_card = if reference.relation == Relation::OneToOne {
        Card::ZeroOne
    } else {
        Card::ZeroMany
    };
    let constraint = Constraint {
        name: reference.name.clone(),
        fields: child.1,
        referenced_fields: parent.1,
        on_delete: referential_action(&reference.on_delete),
        on_update: referential_action(&reference.on_update),
        ..Default::default()
    };
    add_foreign_key(
        diagram,
        child.0,
        parent.0,
        constraint,
        Some((child_card, parent_card)),
    );
}

/// The junction table a many-to-many `Ref` stands for, keyed by the columns of both sides.
fn add_junction(
    diagram: &mut Diagram,
    left: (ElementId, Vec<usize>),
    right: (ElementId, Vec<usize>),
    line: usize,
    warnings: &mut Vec<String>,
) {
    let mut fields: Vec<Field> = Vec::new();
    let mut ends = Vec::new();
    let mut names = Vec::new();
    for (id, referenced) in [left, right] {
        let Some(element) = diagram.get(id) else {
            return;
        };
        let Some(table) = element.table() else { return };
        let mut own = Vec::new();
        for &i in &referenced {
            let Some(source) = table.fields.get(i) else {
                return;
            };
            let mut name = format!("{}_{}", element.text, source.name);
            while fields.iter().any(|f| f.name == name) {
                name.push_str("_2");
            }
            own.push(fields.len());
            fields.push(Field {
                name,
                data_type: referencing_type(&source.data_type),
                primary_key: true,
                ..Field::default()
            });
        }
        names.push(element.text.clone());
        ends.push((id, own, referenced));
    }
    let name = names.join("_");
    let key = Constraint {
        kind: ConstraintKind::PrimaryKey,
        fields: (0..fields.len()).collect(),
        ..Default::default()
    };
    let table = Table {
        fields,
        constraints: vec![key],
        show_constraints: true,
    };
    let junction = add_table(diagram, &name, table);
    for (parent, own, referenced) in ends {
        let constraint = Constraint {
            fields: own,
            referenced_fields: referenced,
            ..Default::default()
        };
        let cards = Some((Card::ZeroMany, Card::OneOne));
        add_foreign_key(diagram, junction, parent, constraint, cards);
    }
    warnings.push(tr!("reverse.dbml.many_to_many", line = line, name = name));
}
