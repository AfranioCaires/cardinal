//! Table identity and equality used by the merge.

use std::collections::{BTreeMap, HashMap};

use super::*;

pub(super) fn norm(text: &str) -> String {
    text.trim().to_lowercase()
}

pub(super) fn keys(
    diagram: &Diagram,
    trace: &BTreeMap<ElementId, Vec<ElementId>>,
) -> BTreeMap<String, ElementId> {
    let mut out = BTreeMap::new();
    for e in &diagram.elements {
        if e.table().is_none() {
            continue;
        }
        let k = match trace.get(&e.id).filter(|s| !s.is_empty()) {
            Some(src) => {
                let mut src = src.clone();
                src.sort_unstable();
                format!(
                    "src:{}",
                    src.iter()
                        .map(|s| s.0.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }
            None => format!("name:{}", norm(&e.text)),
        };
        let text = if out.contains_key(&k) {
            format!("{k}|{}", norm(&e.text))
        } else {
            k
        };
        out.insert(text, e.id);
    }
    out
}

pub(super) fn field_eq(a: &Field, field: &Field) -> bool {
    norm(&a.name) == norm(&field.name)
        && a.data_type == field.data_type
        && a.complement == field.complement
        && a.primary_key == field.primary_key
        && a.unique == field.unique
}

pub(super) fn table_eq(a: &Element, element: &Element) -> bool {
    let (Some(ta), Some(tb)) = (a.table(), element.table()) else {
        return false;
    };
    norm(&a.text) == norm(&element.text)
        && ta.fields.len() == tb.fields.len()
        && ta
            .fields
            .iter()
            .zip(&tb.fields)
            .all(|(x, y)| field_eq(x, y))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct FkSig {
    pub(super) table_key: String,
    pub(super) fields: Vec<String>,
    pub(super) parent_key: String,
}

pub(super) fn fk_sigs(
    diagram: &Diagram,
    key_of: &HashMap<ElementId, String>,
) -> BTreeMap<FkSig, (ElementId, usize)> {
    let mut out = BTreeMap::new();
    for e in &diagram.elements {
        let Some(table) = e.table() else { continue };
        let Some(tk) = key_of.get(&e.id) else {
            continue;
        };
        for (ci, constraint) in table.constraints.iter().enumerate() {
            if constraint.kind != ConstraintKind::ForeignKey {
                continue;
            }
            let Some(pk) = constraint.references.and_then(|p| key_of.get(&p)) else {
                continue;
            };
            let mut fields: Vec<String> = constraint
                .fields
                .iter()
                .filter_map(|&i| table.fields.get(i))
                .map(|f| norm(&f.name))
                .collect();
            fields.sort();
            out.insert(
                FkSig {
                    table_key: tk.clone(),
                    fields,
                    parent_key: pk.clone(),
                },
                (e.id, ci),
            );
        }
    }
    out
}
