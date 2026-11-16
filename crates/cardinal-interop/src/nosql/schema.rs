use cardinal_core::edit::{nests, subtree_end, ARRAY, OBJECT_ID};
use cardinal_core::{ConstraintKind, Diagram, Element, ElementId, Table};
use cardinal_i18n::tr;

use super::json::Json;

/// How deep embedded collections are expanded, so collections embedding each other cannot recurse forever.
const MAX_EMBED: usize = 4;

/// Which vocabulary a schema is written in.
#[derive(Clone, Copy, PartialEq)]
enum Vocab {
    /// JSON Schema 2020-12: `type`, `format`, `pattern`.
    Json,
    /// MongoDB's `$jsonSchema`: `bsonType`.
    Bson,
}

/// The collections of `d`, in drawing order.
fn collections(diagram: &Diagram) -> impl Iterator<Item = (&Element, &Table)> {
    diagram
        .elements
        .iter()
        .filter_map(|e| e.table().map(|t| (e, t)))
}

/// A JSON Schema of every collection of `d`: the schema itself when there is one collection, otherwise one entry
/// per collection under `$defs`.
pub fn json_schema(diagram: &Diagram) -> String {
    let schemas: Vec<(String, Json)> = collections(diagram)
        .map(|(e, t)| {
            (
                e.text.clone(),
                object_schema(diagram, t, 0, t.fields.len(), Vocab::Json, 0),
            )
        })
        .collect();
    let dialect = (
        "$schema".to_string(),
        Json::str("https://json-schema.org/draft/2020-12/schema"),
    );
    let out = match <[_; 1]>::try_from(schemas) {
        Ok([(name, Json::Obj(body))]) => {
            let mut kv = vec![dialect, ("title".to_string(), Json::Str(name))];
            kv.extend(body);
            Json::Obj(kv)
        }
        Ok([(_, other)]) => other,
        Err(many) => Json::Obj(vec![dialect, ("$defs".to_string(), Json::Obj(many))]),
    };
    out.pretty() + "\n"
}

/// A `mongosh` script creating every collection of `d` with a `$jsonSchema` validator.
pub fn mongo_validators(diagram: &Diagram) -> String {
    let mut out = format!(
        "// {}\n",
        tr!("interop.nosql.validator_header", name = diagram.name)
    );
    for (element, table) in collections(diagram) {
        let schema = object_schema(diagram, table, 0, table.fields.len(), Vocab::Bson, 0);
        let body = Json::obj([("validator", Json::obj([("$jsonSchema", schema)]))]);
        let name = serde_json::to_string(&element.text).unwrap_or_default();
        out.push_str(&format!(
            "\ndb.createCollection({name}, {});\n",
            body.pretty()
        ));
    }
    out
}

/// The object schema of the fields of `t` from `from` to before `to` that sit at depth `depth`, each with what is
/// nested under it.
fn object_schema(
    diagram: &Diagram,
    table: &Table,
    from: usize,
    to: usize,
    vocab: Vocab,
    embeds: usize,
) -> Json {
    let depth = table.fields.get(from).map_or(0, |f| f.depth);
    let mut props = Vec::new();
    let mut required = Vec::new();
    let mut i = from;
    while i < to {
        let field = &table.fields[i];
        let end = subtree_end(&table.fields, i);
        if field.depth == depth && !field.separator {
            if field.primary_key {
                required.push(Json::str(field.name.clone()));
            }
            props.push((
                field.name.clone(),
                field_schema(diagram, table, i, end, vocab, embeds),
            ));
        }
        i = end + 1;
    }
    let mut kv = vec![type_pair(vocab, "object")];
    if !required.is_empty() {
        kv.push(("required".to_string(), Json::Arr(required)));
    }
    kv.push(("properties".to_string(), Json::Obj(props)));
    Json::Obj(kv)
}

/// The collection field `i` of `t` stands for through a foreign key, if any.
fn target<'a>(diagram: &'a Diagram, table: &Table, i: usize) -> Option<(ElementId, &'a Element)> {
    let constraint = table
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey && c.fields.first() == Some(&i))?;
    let id = constraint.references?;
    diagram.get(id).map(|e| (id, e))
}

/// The schema of field `i` of `t`, whose nested fields end at `end`.
fn field_schema(
    diagram: &Diagram,
    table: &Table,
    i: usize,
    end: usize,
    vocab: Vocab,
    embeds: usize,
) -> Json {
    let field = &table.fields[i];
    let referenced = target(diagram, table, i);
    if nests(&field.data_type) && end > i {
        let inner = object_schema(diagram, table, i + 1, end + 1, vocab, embeds);
        return wrap_array(&field.data_type, inner, vocab);
    }
    let embedded = referenced
        .filter(|_| nests(&field.data_type) && embeds < MAX_EMBED)
        .and_then(|(_, e)| e.table());
    if let Some(et) = embedded {
        let inner = object_schema(diagram, et, 0, et.fields.len(), vocab, embeds + 1);
        return wrap_array(&field.data_type, inner, vocab);
    }
    let mut json = scalar(&field.data_type, vocab);
    if let (Some((_, element)), Json::Obj(kv)) = (referenced, &mut json) {
        kv.push((
            "description".to_string(),
            Json::Str(tr!("interop.nosql.references", name = element.text)),
        ));
    }
    json
}

/// `inner` as is for an object field, or as the items of an array field.
fn wrap_array(ty: &str, inner: Json, vocab: Vocab) -> Json {
    if !ty.eq_ignore_ascii_case(ARRAY) {
        return inner;
    }
    Json::Obj(vec![
        type_pair(vocab, "array"),
        ("items".to_string(), inner),
    ])
}

/// `type` or `bsonType` naming the JSON type `json`, translated to BSON's word for it.
fn type_pair(vocab: Vocab, json: &str) -> (String, Json) {
    match vocab {
        Vocab::Json => ("type".to_string(), Json::str(json)),
        Vocab::Bson => ("bsonType".to_string(), Json::str(json)),
    }
}

/// The schema of a field that nests nothing, from its type name. `Array<T>` is an array of `T`; unknown types
/// accept any value and say what they were.
fn scalar(ty: &str, vocab: Vocab) -> Json {
    if let Some(item) = ty.strip_prefix("Array<").and_then(|r| r.strip_suffix('>')) {
        return Json::Obj(vec![
            type_pair(vocab, "array"),
            ("items".to_string(), scalar(item, vocab)),
        ]);
    }
    let (json, bson, extra): (&str, &str, Option<(&str, &str)>) = match ty {
        "String" => ("string", "string", None),
        "Int32" => ("integer", "int", None),
        "Int64" => ("integer", "long", None),
        "Double" => ("number", "double", None),
        "Decimal128" => ("number", "decimal", None),
        "Boolean" => ("boolean", "bool", None),
        "Date" => ("string", "date", Some(("format", "date-time"))),
        OBJECT_ID => ("string", "objectId", Some(("pattern", "^[0-9a-fA-F]{24}$"))),
        "Binary" => ("string", "binData", Some(("contentEncoding", "base64"))),
        "Null" => ("null", "null", None),
        "Object" => ("object", "object", None),
        "Array" => ("array", "array", None),
        other => {
            return Json::Obj(vec![("description".to_string(), Json::str(other))]);
        }
    };
    match vocab {
        Vocab::Bson => Json::Obj(vec![type_pair(vocab, bson)]),
        Vocab::Json => {
            let mut kv = vec![type_pair(vocab, json)];
            kv.extend(extra.map(|(k, v)| (k.to_string(), Json::str(v))));
            Json::Obj(kv)
        }
    }
}
