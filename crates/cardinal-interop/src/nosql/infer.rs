use cardinal_core::edit::{ARRAY, OBJECT, OBJECT_ID};
use cardinal_core::Field;

use super::json::Json;

/// A collection read from sample documents: its name and its fields, nested ones right under their parent.
#[derive(Clone, Debug, PartialEq)]
pub struct Sampled {
    pub name: String,
    pub fields: Vec<Field>,
}

/// One field seen while merging documents, with the fields seen inside it.
#[derive(Default)]
struct Seen {
    name: String,
    ty: Option<String>,
    children: Vec<Seen>,
}

/// The collections described by the sample `text`.
///
/// `text` can be one document, an array of documents, an object whose every value is an array of documents (one
/// collection per key, as some exports write a whole database), or one document per line as `mongoexport` writes.
/// The single-collection forms are named `name`. Fields are listed in the order they first appear, types follow
/// the first value that is not `null`, and MongoDB's extended JSON (`$oid`, `$date`, `$numberLong`,
/// `$numberDecimal`) is understood. Every collection starts with an `_id`, added when the documents have none.
pub fn collections_from_json(text: &str, name: &str) -> Result<Vec<Sampled>, String> {
    let groups: Vec<(String, Vec<Json>)> = match Json::parse(text) {
        Ok(Json::Arr(docs)) => vec![(name.to_string(), docs)],
        Ok(Json::Obj(kv)) if !kv.is_empty() && kv.iter().all(|(_, v)| is_documents(v)) => kv
            .into_iter()
            .map(|(k, v)| match v {
                Json::Arr(docs) => (k, docs),
                other => (k, vec![other]),
            })
            .collect(),
        Ok(doc @ Json::Obj(_)) => vec![(name.to_string(), vec![doc])],
        Ok(_) => return Err("expected a JSON object or an array of objects".into()),
        Err(whole) => {
            let lines: Result<Vec<Json>, String> = text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(Json::parse)
                .collect();
            match lines {
                Ok(docs) if docs.len() > 1 => vec![(name.to_string(), docs)],
                _ => return Err(whole),
            }
        }
    };
    Ok(groups
        .into_iter()
        .map(|(name, docs)| {
            let mut top = Vec::new();
            for d in docs.iter().filter(|d| matches!(d, Json::Obj(_))) {
                merge_object(&mut top, d);
            }
            Sampled {
                name,
                fields: flatten(top),
            }
        })
        .collect())
}

/// Whether `v` is a non-empty array of objects.
fn is_documents(v: &Json) -> bool {
    matches!(v, Json::Arr(items) if !items.is_empty() && items.iter().all(|i| matches!(i, Json::Obj(_))))
}

/// The BSON type name of a scalar value, or of an extended JSON wrapper such as `{"$oid": "…"}`.
fn scalar_type(v: &Json) -> Option<&'static str> {
    match v {
        Json::Null => None,
        Json::Bool(_) => Some("Boolean"),
        Json::Int(n) if i32::try_from(*n).is_ok() => Some("Int32"),
        Json::Int(_) => Some("Int64"),
        Json::Float(_) => Some("Double"),
        Json::Str(_) => Some("String"),
        Json::Obj(kv) if kv.len() == 1 => match kv[0].0.as_str() {
            "$oid" => Some(OBJECT_ID),
            "$date" => Some("Date"),
            "$numberLong" => Some("Int64"),
            "$numberInt" => Some("Int32"),
            "$numberDouble" => Some("Double"),
            "$numberDecimal" => Some("Decimal128"),
            "$binary" => Some("Binary"),
            _ => None,
        },
        _ => None,
    }
}

/// Adds the fields of document `doc` to `into`, keeping first-seen order.
fn merge_object(into: &mut Vec<Seen>, doc: &Json) {
    let Json::Obj(kv) = doc else { return };
    for (k, v) in kv {
        let at = match into.iter().position(|s| &s.name == k) {
            Some(i) => i,
            None => {
                into.push(Seen {
                    name: k.clone(),
                    ..Seen::default()
                });
                into.len() - 1
            }
        };
        merge_value(&mut into[at], v);
    }
}

/// Folds value `v` into what is known about field `s`.
fn merge_value(s: &mut Seen, v: &Json) {
    if let Some(t) = scalar_type(v) {
        s.ty.get_or_insert_with(|| t.to_string());
        return;
    }
    match v {
        Json::Obj(_) => {
            s.ty.get_or_insert_with(|| OBJECT.to_string());
            merge_object(&mut s.children, v);
        }
        Json::Arr(items) => {
            let objects = items
                .iter()
                .filter(|i| matches!(i, Json::Obj(_)) && scalar_type(i).is_none());
            for o in objects {
                merge_object(&mut s.children, o);
            }
            let scalar = items.iter().find_map(scalar_type);
            let ty = scalar
                .filter(|_| s.children.is_empty())
                .map_or(ARRAY.to_string(), |t| format!("{ARRAY}<{t}>"));
            s.ty.get_or_insert(ty);
        }
        _ => {}
    }
}

/// The merged fields as a flat list with depths, `_id` first.
fn flatten(mut top: Vec<Seen>) -> Vec<Field> {
    let id = match top.iter().position(|s| s.name == "_id") {
        Some(i) => top.remove(i),
        None => Seen {
            name: "_id".into(),
            ty: Some(OBJECT_ID.into()),
            children: Vec::new(),
        },
    };
    let mut out = Vec::new();
    push(&mut out, id, 0);
    if let Some(f) = out.first_mut() {
        f.primary_key = true;
    }
    for s in top {
        push(&mut out, s, 0);
    }
    out
}

fn push(out: &mut Vec<Field>, s: Seen, depth: u8) {
    out.push(Field {
        name: s.name,
        data_type: s.ty.unwrap_or_else(|| "Null".into()),
        depth,
        ..Field::default()
    });
    for c in s.children {
        push(out, c, depth.saturating_add(1));
    }
}
