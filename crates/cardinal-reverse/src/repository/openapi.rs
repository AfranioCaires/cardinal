//! OpenAPI 3 `components.schemas` as a document model: one collection per object schema, nested objects as nested
//! fields and a `$ref` as an embedding line.

use cardinal_core::convert::estimate_table_size;
use cardinal_core::edit::{add_line, set_embedded, ARRAY, OBJECT};
use cardinal_core::{
    Constraint, ConstraintKind, Diagram, DiagramKind, ElementId, ElementKind, Field, Rect, Table,
};
use cardinal_i18n::tr;
use serde_yaml::{Mapping, Value};

use crate::{Imported, ReverseError};

/// How deep nested schemas and `allOf` chains are followed, which also ends cycles.
const MAX_DEPTH: u8 = 8;

/// The parsed document when `text` is OpenAPI 3; `None` for any other YAML or JSON.
pub(super) fn parse(text: &str) -> Option<Result<Value, String>> {
    let looks =
        text.contains("\"openapi\"") || text.lines().any(|line| line.starts_with("openapi:"));
    if !looks {
        return None;
    }
    let parsed = serde_yaml::from_str::<Value>(text).map_err(|error| error.to_string());
    let version_3 = |document: &Value| {
        document
            .get("openapi")
            .and_then(Value::as_str)
            .is_some_and(|version| version.starts_with('3'))
    };
    match parsed {
        Ok(document) => version_3(&document).then_some(Ok(document)),
        Err(error) => Some(Err(error)),
    }
}

struct Entity<'a> {
    name: &'a str,
    fields: Vec<Field>,
    /// Field index and referenced entity name.
    references: Vec<(usize, &'a str)>,
}

struct Reader<'a> {
    file: &'a str,
    schemas: &'a Mapping,
    warnings: Vec<String>,
}

fn referenced(schema: &Value) -> Option<&str> {
    schema.get("$ref")?.as_str()?.rsplit('/').next()
}

impl<'a> Reader<'a> {
    fn target(&self, name: &str) -> Option<&'a Value> {
        self.schemas.get(name)
    }

    /// Whether `schema` describes an object with properties, which makes it an entity.
    fn is_entity(&self, schema: &'a Value) -> bool {
        schema.get("properties").is_some() || schema.get("allOf").is_some()
    }

    /// The properties of `schema`, those of its `allOf` parts first, each with whether it is required.
    fn properties(&self, schema: &'a Value, depth: u8, out: &mut Vec<(&'a str, &'a Value)>) {
        if depth > MAX_DEPTH {
            return;
        }
        if let Some(name) = referenced(schema) {
            if let Some(target) = self.target(name) {
                self.properties(target, depth + 1, out);
            }
            return;
        }
        for part in schema
            .get("allOf")
            .and_then(Value::as_sequence)
            .into_iter()
            .flatten()
        {
            self.properties(part, depth + 1, out);
        }
        for (name, property) in schema
            .get("properties")
            .and_then(Value::as_mapping)
            .into_iter()
            .flatten()
        {
            let Some(name) = name.as_str() else { continue };
            match out.iter_mut().find(|(known, _)| *known == name) {
                Some(known) => known.1 = property,
                None => out.push((name, property)),
            }
        }
    }

    fn fields(&mut self, schema: &'a Value, depth: u8, entity: &mut Entity<'a>) {
        if depth > MAX_DEPTH {
            return;
        }
        let mut properties = Vec::new();
        self.properties(schema, 0, &mut properties);
        for (name, property) in properties {
            self.field(name, property, depth, entity);
        }
    }

    fn field(&mut self, name: &'a str, property: &'a Value, depth: u8, entity: &mut Entity<'a>) {
        let mut schema = property;
        let mut array = false;
        if schema.get("type").and_then(Value::as_str) == Some("array") {
            array = true;
            schema = schema.get("items").unwrap_or(&Value::Null);
        }
        // `allOf: [{$ref}]` and a one-choice `oneOf`/`anyOf` are the usual ways to annotate a reference.
        for key in ["allOf", "oneOf", "anyOf"] {
            let Some(parts) = schema.get(key).and_then(Value::as_sequence) else {
                continue;
            };
            let mut choices = parts
                .iter()
                .filter(|part| part.get("type").and_then(Value::as_str) != Some("null"));
            match (choices.next(), choices.next()) {
                (Some(only), None) => schema = only,
                _ => self.warnings.push(tr!(
                    "reverse.repository.openapi_choice",
                    file = self.file,
                    name = format!("{}.{name}", entity.name)
                )),
            }
        }
        let mut reference = None;
        if let Some(target) = referenced(schema) {
            match self.target(target) {
                Some(found) if self.is_entity(found) => reference = Some(target),
                Some(found) if found.get("type").and_then(Value::as_str) == Some("array") => {
                    array = true;
                    schema = found.get("items").unwrap_or(&Value::Null);
                    reference = referenced(schema)
                        .filter(|name| self.target(name).is_some_and(|t| self.is_entity(t)));
                }
                Some(found) => schema = found,
                None => self.warnings.push(tr!(
                    "reverse.repository.openapi_missing",
                    file = self.file,
                    name = target
                )),
            }
        }
        let nested = reference.is_none() && self.is_entity(schema);
        let scalar = if reference.is_some() || nested {
            OBJECT
        } else {
            scalar_type(schema)
        };
        let data_type = match (array, nested) {
            (true, true) => ARRAY.to_string(),
            (true, false) => format!("{ARRAY}<{scalar}>"),
            (false, _) => scalar.to_string(),
        };
        if let Some(target) = reference {
            if depth == 0 {
                entity.references.push((entity.fields.len(), target));
            }
        }
        entity.fields.push(Field {
            name: name.to_string(),
            data_type,
            depth,
            primary_key: depth == 0 && name == "id",
            ..Field::default()
        });
        if nested {
            self.fields(schema, depth + 1, entity);
        }
    }
}

fn scalar_type(schema: &Value) -> &'static str {
    let format = schema.get("format").and_then(Value::as_str).unwrap_or("");
    // 3.1 writes a nullable type as a list, such as `[string, "null"]`.
    let written = match schema.get("type") {
        Some(Value::Sequence(types)) => types
            .iter()
            .filter_map(Value::as_str)
            .find(|name| *name != "null"),
        other => other.and_then(Value::as_str),
    };
    match (written, format) {
        (Some("integer"), "int64") => "Int64",
        (Some("integer"), _) => "Int32",
        (Some("number"), _) => "Double",
        (Some("boolean"), _) => "Boolean",
        (Some("string"), "date" | "date-time") => "Date",
        (Some("string"), "binary" | "byte") => "Binary",
        (Some("string"), _) => "String",
        (Some("object"), _) => OBJECT,
        _ => "String",
    }
}

pub(super) fn import(document: &Value, file: &str) -> Result<Imported, ReverseError> {
    let schemas = document
        .get("components")
        .and_then(|components| components.get("schemas"))
        .and_then(Value::as_mapping)
        .ok_or(ReverseError::NoTables)?;
    let mut reader = Reader {
        file,
        schemas,
        warnings: Vec::new(),
    };
    let mut entities = Vec::new();
    for (name, schema) in schemas {
        let Some(name) = name.as_str() else { continue };
        if !reader.is_entity(schema) {
            continue;
        }
        let mut entity = Entity {
            name,
            fields: Vec::new(),
            references: Vec::new(),
        };
        reader.fields(schema, 0, &mut entity);
        entities.push(entity);
    }
    if entities.is_empty() {
        return Err(ReverseError::NoTables);
    }
    Ok(Imported {
        diagram: build(entities),
        warnings: reader.warnings,
    })
}

fn build(entities: Vec<Entity>) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Document, "");
    let mut ids: Vec<(&str, ElementId)> = Vec::new();
    let mut references = Vec::new();
    for entity in entities {
        let (w, h) = estimate_table_size(entity.name, &entity.fields);
        let id = diagram.add(
            ElementKind::Table(Table {
                fields: entity.fields,
                ..Default::default()
            }),
            Rect::new(0.0, 0.0, w, h),
            entity.name.to_string(),
        );
        ids.push((entity.name, id));
        references.extend(
            entity
                .references
                .into_iter()
                .map(|(field, target)| (id, field, target)),
        );
    }
    for (child, field, target) in references {
        let Some((_, parent)) = ids.iter().find(|(name, _)| *name == target) else {
            continue;
        };
        embed(&mut diagram, child, field, *parent);
    }
    diagram
}

/// Draws field `field` of `child` as holding the documents of `parent`.
fn embed(diagram: &mut Diagram, child: ElementId, field: usize, parent: ElementId) {
    let key = diagram
        .get(parent)
        .and_then(|e| e.table())
        .and_then(|t| t.fields.iter().position(|f| f.primary_key));
    let line = add_line(diagram, child, parent, true);
    let Some(ElementKind::Table(table)) = diagram.get_mut(child).map(|e| &mut e.kind) else {
        return;
    };
    let Some(column) = table.fields.get_mut(field) else {
        return;
    };
    let data_type = column.data_type.clone();
    column.foreign_key = true;
    table.constraints.push(Constraint {
        kind: ConstraintKind::ForeignKey,
        fields: vec![field],
        references: Some(parent),
        referenced_fields: key.into_iter().collect(),
        line: Some(line),
        ..Default::default()
    });
    set_embedded(diagram, line, true);
    // `set_embedded` names a single object; an array of them keeps its own type.
    if let Some(ElementKind::Table(table)) = diagram.get_mut(child).map(|e| &mut e.kind) {
        if let Some(column) = table.fields.get_mut(field) {
            column.data_type = data_type;
        }
    }
}
