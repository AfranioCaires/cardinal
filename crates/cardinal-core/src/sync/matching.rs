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
    for element in &diagram.elements {
        if element.table().is_none() {
            continue;
        }
        let k = match trace.get(&element.id).filter(|s| !s.is_empty()) {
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
            None => format!("name:{}", norm(&element.text)),
        };
        let text = if out.contains_key(&k) {
            format!("{k}|{}", norm(&element.text))
        } else {
            k
        };
        out.insert(text, element.id);
    }
    out
}

pub(super) fn field_eq(first: &Field, second: &Field) -> bool {
    norm(&first.name) == norm(&second.name)
        && first.data_type == second.data_type
        && first.complement == second.complement
        && first.primary_key == second.primary_key
        && first.unique == second.unique
}

pub(super) fn table_eq(first: &Element, second: &Element) -> bool {
    let (Some(ta), Some(tb)) = (first.table(), second.table()) else {
        return false;
    };
    norm(&first.text) == norm(&second.text)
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
    for element in &diagram.elements {
        let Some(table) = element.table() else {
            continue;
        };
        let Some(tk) = key_of.get(&element.id) else {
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
                (element.id, ci),
            );
        }
    }
    out
}
