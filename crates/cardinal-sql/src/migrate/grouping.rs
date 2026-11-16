//! Indexes a flat change list by table, which is the shape the script builders consume.

use std::collections::BTreeMap;

use cardinal_core::model::*;

use super::change::{Change, TablePair};

/// Column and constraint changes of one table.
pub(super) struct ColumnChanges {
    /// Pairs of old and new column names.
    pub(super) renames: Vec<(String, String)>,
    pub(super) adds: Vec<String>,
    pub(super) drops: Vec<String>,
    /// Per column name, whether the type changed and whether the complement changed, in that order.
    pub(super) alters: BTreeMap<String, (bool, bool)>,
    /// Indices of removed constraints in the old table.
    pub(super) removed_cons: Vec<usize>,
    /// Indices of added constraints in the new table.
    pub(super) added_cons: Vec<usize>,
}

/// Splits `changes` into removed tables, added tables, table renames, and per-table [`ColumnChanges`].
///
/// The per-table map is keyed by [`TablePair`], so iteration order is stable.
pub(super) fn group(
    changes: &[Change],
) -> (
    Vec<ElementId>,
    Vec<ElementId>,
    Vec<(TablePair, String, String)>,
    BTreeMap<TablePair, ColumnChanges>,
) {
    let mut removed = Vec::new();
    let mut added = Vec::new();
    let mut renamed = Vec::new();
    let mut per: BTreeMap<TablePair, ColumnChanges> = BTreeMap::new();
    fn entry(
        per: &mut BTreeMap<TablePair, ColumnChanges>,
        table_pair: TablePair,
    ) -> &mut ColumnChanges {
        per.entry(table_pair).or_insert_with(|| ColumnChanges {
            renames: vec![],
            adds: vec![],
            drops: vec![],
            alters: BTreeMap::new(),
            removed_cons: vec![],
            added_cons: vec![],
        })
    }
    for change in changes {
        match change {
            Change::TableAdded { table } => added.push(*table),
            Change::TableRemoved { table } => removed.push(*table),
            Change::TableRenamed { table, from, to } => {
                renamed.push((*table, from.clone(), to.clone()))
            }
            Change::ColumnAdded { table, column } => {
                entry(&mut per, *table).adds.push(column.clone())
            }
            Change::ColumnRemoved { table, column } => {
                entry(&mut per, *table).drops.push(column.clone())
            }
            Change::ColumnRenamed { table, from, to } => entry(&mut per, *table)
                .renames
                .push((from.clone(), to.clone())),
            Change::ColumnTypeChanged { table, column, .. } => {
                entry(&mut per, *table)
                    .alters
                    .entry(column.clone())
                    .or_default()
                    .0 = true
            }
            Change::ColumnComplementChanged { table, column, .. } => {
                entry(&mut per, *table)
                    .alters
                    .entry(column.clone())
                    .or_default()
                    .1 = true
            }
            Change::ConstraintAdded { table, index, .. } => {
                entry(&mut per, *table).added_cons.push(*index)
            }
            Change::ConstraintRemoved { table, index, .. } => {
                entry(&mut per, *table).removed_cons.push(*index)
            }
        }
    }
    (removed, added, renamed, per)
}
