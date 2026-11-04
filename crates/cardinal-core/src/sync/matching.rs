//! Table identity and equality used by the merge.

use std::collections::{BTreeMap, HashMap};

use super::*;

pub(super) fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

pub(super) fn keys(
    d: &Diagram,
    trace: &BTreeMap<ElementId, Vec<ElementId>>,
) -> BTreeMap<String, ElementId> {
    let mut out = BTreeMap::new();
    for e in &d.elements {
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
        let k = if out.contains_key(&k) {
            format!("{k}|{}", norm(&e.text))
        } else {
            k
        };
        out.insert(k, e.id);
    }
    out
}

pub(super) fn field_eq(a: &Field, b: &Field) -> bool {
    norm(&a.name) == norm(&b.name)
        && a.data_type == b.data_type
        && a.complement == b.complement
        && a.primary_key == b.primary_key
        && a.unique == b.unique
}

pub(super) fn table_eq(a: &Element, b: &Element) -> bool {
    let (Some(ta), Some(tb)) = (a.table(), b.table()) else {
        return false;
    };
    norm(&a.text) == norm(&b.text)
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
    d: &Diagram,
    key_of: &HashMap<ElementId, String>,
) -> BTreeMap<FkSig, (ElementId, usize)> {
    let mut out = BTreeMap::new();
    for e in &d.elements {
        let Some(t) = e.table() else { continue };
        let Some(tk) = key_of.get(&e.id) else {
            continue;
        };
        for (ci, c) in t.constraints.iter().enumerate() {
            if c.kind != ConstraintKind::ForeignKey {
                continue;
            }
            let Some(pk) = c.references.and_then(|p| key_of.get(&p)) else {
                continue;
            };
            let mut fields: Vec<String> = c
                .fields
                .iter()
                .filter_map(|&i| t.fields.get(i))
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
