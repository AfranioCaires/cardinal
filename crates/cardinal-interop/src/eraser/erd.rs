use std::collections::HashSet;

use cardinal_core::extra::{self, eraser as keys};
use cardinal_core::{Card, ConstraintKind, Diagram, Element, ElementId, Table};

use super::lex::{self, Node, Statement};
use super::{bracket, props_of, quote_name, Context, Look};
use crate::dsl::quote as q;
use crate::graph;

/// The notation Eraser calls `crows-foot`, as the diagram's notation setting stores it.
const CROWS_FOOT: &str = "crows_foot";

struct Column {
    name: String,
    kind: String,
    marks: Vec<String>,
}

struct Entity {
    name: String,
    props: Vec<(String, String)>,
    columns: Vec<Column>,
}

/// One end of a relationship: an entity and maybe one of its attributes.
struct End {
    entity: String,
    column: Option<String>,
}

struct Relationship {
    from: End,
    connector: String,
    to: End,
    props: Vec<(String, String)>,
}

impl Relationship {
    /// The child end, the parent end and whether the parent was written first; `None` when no foreign key stands
    /// behind it: a many-to-many relationship, or one between entities without attributes.
    fn key(&self) -> Option<(&End, &End, bool)> {
        self.from.column.as_ref()?;
        self.to.column.as_ref()?;
        match self.connector.as_str() {
            ">" | "-" => Some((&self.from, &self.to, false)),
            "<" => Some((&self.to, &self.from, true)),
            _ => None,
        }
    }

    /// The cardinalities at the child and the parent end of its line, in DSL text.
    fn cards(&self) -> (&'static str, &'static str) {
        match (self.connector.as_str(), self.key().is_some()) {
            ("-", _) => ("(0,1)", "(1,1)"),
            ("<>", _) => ("(0,n)", "(0,n)"),
            ("<", false) => ("(1,1)", "(0,n)"),
            _ => ("(0,n)", "(1,1)"),
        }
    }
}

#[derive(Default)]
struct Model {
    entities: Vec<Entity>,
    relationships: Vec<Relationship>,
}

impl Model {
    /// The entity named `name`, made on first use.
    fn entity(&mut self, name: &str) -> Option<&mut Entity> {
        if !self.entities.iter().any(|e| e.name == name) {
            self.entities.push(Entity {
                name: name.to_string(),
                props: Vec::new(),
                columns: Vec::new(),
            });
        }
        self.entities.iter_mut().find(|e| e.name == name)
    }

    /// Makes sure the entity and the attribute of `end` exist, as Eraser does for names first used in a
    /// relationship.
    fn touch(&mut self, end: &End) {
        let (Some(entity), Some(column)) = (self.entity(&end.entity), &end.column) else {
            return;
        };
        if !entity.columns.iter().any(|c| c.name == *column) {
            entity.columns.push(Column {
                name: column.clone(),
                kind: String::new(),
                marks: Vec::new(),
            });
        }
    }
}

/// Reads `entity.attribute`, or a bare entity.
fn end(raw: &str) -> End {
    let parts = lex::split(raw, '.');
    match parts.as_slice() {
        [entity, column] => End {
            entity: lex::unquote(entity),
            column: Some(lex::unquote(column)),
        },
        _ => End {
            entity: lex::unquote(raw),
            column: None,
        },
    }
}

/// Reads an attribute row: its name, its type unless the second word is a key mark, and the marks after.
fn column(text: &str) -> Option<Column> {
    let mut words = lex::words(text).into_iter();
    let name = words.next()?;
    let mut rest: Vec<String> = words.collect();
    let typed = rest
        .first()
        .is_some_and(|w| !matches!(w.to_ascii_lowercase().as_str(), "pk" | "fk" | "unique"));
    let kind = if typed { rest.remove(0) } else { String::new() };
    Some(Column {
        name,
        kind,
        marks: rest,
    })
}

fn gather(context: &mut Context, nodes: &[Node], model: &mut Model) {
    for node in nodes {
        let (word, rest) = lex::keyword(&node.text);
        if node.body.is_none() && word.eq_ignore_ascii_case("notation") && rest == "crows-foot" {
            context
                .diagram
                .extra
                .insert(extra::NOTATION.into(), CROWS_FOOT.into());
            continue;
        }
        if context.common(node) {
            continue;
        }
        if let Some(body) = &node.body {
            let (name, props, _) = lex::bracketed(&node.text);
            let name = lex::unquote(name);
            if name.is_empty() {
                context.unknown(node);
                continue;
            }
            let mut columns = Vec::new();
            for row in body {
                match column(&row.text).filter(|_| row.body.is_none()) {
                    Some(column) => columns.push(column),
                    None => context.unknown(row),
                }
            }
            let Some(entity) = model.entity(&name) else {
                continue;
            };
            entity.props = props.map(lex::props).unwrap_or_default();
            entity.columns.extend(columns);
            continue;
        }
        match lex::statement(&node.text) {
            Some(Statement::Names(declared)) => {
                for named in declared {
                    let name = named.name();
                    if let Some(entity) = model.entity(&name) {
                        entity.props = named.props;
                    }
                }
            }
            Some(Statement::Connection(connection)) => {
                let ends: Vec<&lex::Named> = connection.stops.iter().flatten().collect();
                let [from, to] = ends.as_slice() else {
                    context.unknown(node);
                    continue;
                };
                if !["<", ">", "-", "<>"].contains(&connection.connectors.concat().as_str()) {
                    context.unknown(node);
                    continue;
                }
                let relationship = Relationship {
                    from: end(&from.raw),
                    connector: connection.connectors.concat(),
                    to: end(&to.raw),
                    props: connection.props,
                };
                model.touch(&relationship.from);
                model.touch(&relationship.to);
                model.relationships.push(relationship);
            }
            None => context.unknown(node),
        }
    }
}

/// `model` as DSL source: a table per entity, a foreign key per relationship between attributes, a link for the
/// others.
fn source(title: &str, model: &Model) -> String {
    let mut out = format!("model logical {}\n\n", q(title));
    for entity in &model.entities {
        out.push_str(&format!("table {} {{\n", q(&entity.name)));
        for column in &entity.columns {
            out.push_str(&format!("  {}", q(&column.name)));
            if !column.kind.is_empty() {
                out.push_str(&format!(": {}", q(&column.kind)));
            }
            let mut complement = Vec::new();
            for mark in &column.marks {
                match mark.to_ascii_lowercase().as_str() {
                    flag @ ("pk" | "fk" | "unique") => out.push_str(&format!(" {flag}")),
                    _ => complement.push(mark.as_str()),
                }
            }
            if !complement.is_empty() {
                out.push_str(&format!(" complement {}", q(&complement.join(" "))));
            }
            out.push_str(";\n");
        }
        for relationship in &model.relationships {
            let Some((child, parent, _)) = relationship.key() else {
                continue;
            };
            let (Some(from), Some(to)) = (&child.column, &parent.column) else {
                continue;
            };
            if child.entity != entity.name {
                continue;
            }
            let (child_card, parent_card) = relationship.cards();
            out.push_str(&format!(
                "  fk ({}) -> {} ({}) cardinality {child_card} {parent_card};\n",
                q(from),
                q(&parent.entity),
                q(to)
            ));
        }
        out.push_str("}\n");
    }
    for relationship in model.relationships.iter().filter(|r| r.key().is_none()) {
        let (from_card, to_card) = relationship.cards();
        out.push_str(&format!(
            "link {} -- {} cardinality {from_card} {to_card};\n",
            q(&relationship.from.entity),
            q(&relationship.to.entity)
        ));
    }
    out
}

/// The id of the table named `name`.
fn table_id(diagram: &Diagram, name: &str) -> Option<ElementId> {
    graph::tables(diagram)
        .find(|(e, _)| e.text == name)
        .map(|(e, _)| e.id)
}

/// The line the DSL drew for `relationship`, not among `claimed`.
fn line_of(
    diagram: &Diagram,
    relationship: &Relationship,
    claimed: &HashSet<ElementId>,
) -> Option<ElementId> {
    if let Some((child, parent, _)) = relationship.key() {
        let child_id = table_id(diagram, &child.entity)?;
        let parent_id = table_id(diagram, &parent.entity)?;
        let table = diagram.get(child_id)?.table()?;
        let column = child.column.as_deref()?;
        let index = table.fields.iter().position(|f| f.name == column)?;
        return table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
            .filter(|c| c.references == Some(parent_id) && c.fields == [index])
            .filter_map(|c| c.line)
            .find(|l| !claimed.contains(l));
    }
    let from = table_id(diagram, &relationship.from.entity)?;
    let to = table_id(diagram, &relationship.to.entity)?;
    let keys = foreign_lines(diagram);
    diagram
        .elements
        .iter()
        .filter(|e| !claimed.contains(&e.id) && !keys.contains(&e.id))
        .find(|e| {
            e.line().is_some_and(|line| {
                let ends = (line.a.element, line.line_end.element);
                ends == (Some(from), Some(to)) || ends == (Some(to), Some(from))
            })
        })
        .map(|e| e.id)
}

/// The lines drawn for foreign keys.
fn foreign_lines(diagram: &Diagram) -> HashSet<ElementId> {
    graph::tables(diagram)
        .flat_map(|(_, t)| t.constraints.iter().filter_map(|c| c.line))
        .collect()
}

/// Builds a logical model from the statements of an Eraser entity relationship diagram: entities become tables,
/// relationships between attributes foreign keys and the others free lines, and the result is laid out.
pub(super) fn read(context: &mut Context, nodes: &[Node]) {
    let mut model = Model::default();
    gather(context, nodes, &mut model);
    let built = match crate::dsl::parse(&source(&context.diagram.name, &model)) {
        Ok(parsed) => parsed.diagram,
        Err(errors) => {
            context.warnings.extend(errors);
            return;
        }
    };
    let mut diagram = built;
    diagram
        .extra
        .extend(std::mem::take(&mut context.diagram.extra));
    diagram.name = std::mem::take(&mut context.diagram.name);
    for entity in &model.entities {
        let Some(element) = table_id(&diagram, &entity.name).and_then(|id| diagram.get_mut(id))
        else {
            continue;
        };
        Look::of(&entity.props).dress(element);
    }
    let mut claimed = HashSet::new();
    for relationship in &model.relationships {
        let Some(id) = line_of(&diagram, relationship, &claimed) else {
            continue;
        };
        claimed.insert(id);
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        Look::of(&relationship.props).dress(element);
        if relationship.key().is_some_and(|(_, _, reversed)| reversed) {
            element.extra.insert(keys::REVERSED.into(), "true".into());
        }
        if let (None, Some(from), Some(to)) = (
            relationship.key(),
            &relationship.from.column,
            &relationship.to.column,
        ) {
            element.extra.insert(
                keys::COLUMNS.into(),
                format!("{} {}", quote_word(from), quote_word(to)),
            );
        }
    }
    cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
    context.diagram = diagram;
}

/// `text` as one word of an attribute row, quoted when it holds a space or a reserved character.
fn quote_word(text: &str) -> String {
    let reserved = text.is_empty()
        || text.contains(char::is_whitespace)
        || text.contains(['"', '[', ']', '{', '}', ',', ':'])
        || text.contains("//");
    if reserved {
        format!("\"{}\"", text.replace('"', "'"))
    } else {
        text.to_string()
    }
}

/// The connector between ends with these cardinalities, the first end written first.
fn connector_of(first: Card, second: Card) -> &'static str {
    match (first.is_many(), second.is_many()) {
        (true, false) => ">",
        (false, true) => "<",
        (true, true) => "<>",
        (false, false) => "-",
    }
}

/// `entity.column`, each part quoted as needed.
fn reference(entity: &str, column: &str) -> String {
    format!("{}.{}", quote_name(entity), quote_word(column))
}

/// The properties a relationship line is written with, after a `:`.
fn line_props(element: Option<&Element>) -> String {
    let Some(element) = element else {
        return String::new();
    };
    let props = props_of(element, Vec::new(), element.style.border);
    if props.is_empty() {
        return String::new();
    }
    format!(":{}", bracket(&props))
}

/// The marks of attribute `i` of `table`: its key flags, then its complement.
fn marks(table: &Table, i: usize) -> Vec<String> {
    let Some(field) = table.fields.get(i) else {
        return Vec::new();
    };
    let flags = [
        (field.primary_key || graph::in_pk(table, i), "pk"),
        (field.foreign_key, "fk"),
        (field.unique, "unique"),
    ];
    flags
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, mark)| mark.to_string())
        .chain(field.complement.split_whitespace().map(str::to_string))
        .collect()
}

/// Writes the tables of a logical model as Eraser entities, and its foreign keys and free lines as relationships.
pub(super) fn write(diagram: &Diagram, out: &mut String) {
    if diagram
        .extra
        .get(extra::NOTATION)
        .is_some_and(|n| n == CROWS_FOOT)
    {
        out.push_str("notation crows-foot\n");
    }
    for (element, table) in graph::tables(diagram) {
        let props = bracket(&props_of(element, Vec::new(), element.style.border));
        out.push_str(&format!("{}{props} {{\n", quote_name(&element.text)));
        for (i, field) in table.columns() {
            let mut words = vec![quote_word(&field.name)];
            if !field.data_type.is_empty() {
                words.push(quote_word(&field.data_type));
            }
            words.extend(marks(table, i));
            out.push_str(&format!("  {}\n", words.join(" ")));
        }
        out.push_str("}\n");
    }
    for (element, table) in graph::tables(diagram) {
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some((parent, parent_table)) = constraint
                .references
                .and_then(|p| diagram.get(p))
                .and_then(|p| Some((p, p.table()?)))
            else {
                continue;
            };
            let (child_card, parent_card) = graph::fk_cards(diagram, element.id, constraint);
            let line = constraint.line.and_then(|l| diagram.get(l));
            let reversed = line.is_some_and(|l| l.extra.contains_key(keys::REVERSED));
            let props = line_props(line);
            let pairs =
                graph::col_names(table, &constraint.fields)
                    .into_iter()
                    .zip(graph::col_names(
                        parent_table,
                        &constraint.referenced_fields,
                    ));
            for (from, to) in pairs {
                let child = reference(&element.text, &from);
                let parent = reference(&parent.text, &to);
                let connector = connector_of(child_card, parent_card);
                let written = match (reversed, connector) {
                    (true, ">") => format!("{parent} < {child}"),
                    _ => format!("{child} {connector} {parent}"),
                };
                out.push_str(&format!("{written}{props}\n"));
            }
        }
    }
    let keys_drawn = foreign_lines(diagram);
    for element in diagram
        .elements
        .iter()
        .filter(|e| !keys_drawn.contains(&e.id))
    {
        let Some(line) = element.line() else {
            continue;
        };
        let (Some(from), Some(to)) = (line.a.element, line.line_end.element) else {
            continue;
        };
        let (Some(source), Some(target)) = (
            diagram.get(from).filter(|e| e.table().is_some()),
            diagram.get(to).filter(|e| e.table().is_some()),
        ) else {
            continue;
        };
        let (at_source, at_target) = graph::line_cards(diagram, element.id, from);
        let connector = connector_of(
            at_source.unwrap_or(Card::OneOne),
            at_target.unwrap_or(Card::OneOne),
        );
        let columns = element.extra.get(keys::COLUMNS).map(|c| lex::words(c));
        let ends = match columns.as_deref() {
            Some([from_column, to_column]) => (
                reference(&source.text, from_column),
                reference(&target.text, to_column),
            ),
            _ => (quote_name(&source.text), quote_name(&target.text)),
        };
        out.push_str(&format!(
            "{} {connector} {}{}\n",
            ends.0,
            ends.1,
            line_props(Some(element))
        ));
    }
}
