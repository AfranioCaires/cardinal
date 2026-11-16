//! Dependency ordering of tables for `CREATE` and `DROP`.

use cardinal_core::model::*;

/// Tables of `diagram` in dependency order, referenced tables first, plus whether a cycle was found.
///
/// A cycle (including mutual references) is broken at the first table still waiting, so
/// every table is returned and the flag tells the caller that some foreign key must be
/// added after the fact. Self references and references to non-tables are ignored.
pub(crate) fn table_order(diagram: &Diagram) -> (Vec<&Element>, bool) {
    let tables: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| e.table().is_some())
        .collect();
    let deps: Vec<Vec<ElementId>> = tables
        .iter()
        .map(|element| {
            let constraints = element
                .table()
                .map(|t| t.constraints.as_slice())
                .unwrap_or_default();
            constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .filter_map(|c| c.references)
                .filter(|r| *r != element.id && tables.iter().any(|t| t.id == *r))
                .collect()
        })
        .collect();
    let mut done = vec![false; tables.len()];
    let mut order = Vec::with_capacity(tables.len());
    let mut cyclic = false;
    while order.len() < tables.len() {
        let ready = (0..tables.len()).find(|&i| {
            !done[i]
                && deps[i]
                    .iter()
                    .all(|r| tables.iter().zip(&done).any(|(t, &dn)| t.id == *r && dn))
        });
        let i = match ready {
            Some(i) => i,
            None => {
                cyclic = true;
                (0..tables.len()).find(|&i| !done[i]).unwrap_or(0)
            }
        };
        done[i] = true;
        order.push(tables[i]);
    }
    (order, cyclic)
}
