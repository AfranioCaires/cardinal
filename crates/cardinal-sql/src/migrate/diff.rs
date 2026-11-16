//! Computation of the change list between two diagrams.

use cardinal_core::model::*;

use super::analysis::{analyze, norm};
use super::change::Change;

/// Lists the changes needed to turn the tables of `old` into those of `new`.
///
/// Tables and columns are matched by [`analysis`](super::analysis) so renames are
/// reported as renames, not as a drop and an add. The list is ordered: removed
/// tables, then per table the renames, column drops, additions, type and complement
/// changes and constraint changes, then added tables. Types and complements are
/// compared after whitespace and case normalisation, so cosmetic edits yield nothing.
pub fn diff(old: &Diagram, new: &Diagram) -> Vec<Change> {
    let analysis = analyze(old, new);
    let mut out: Vec<Change> = analysis
        .removed
        .iter()
        .map(|e| Change::TableRemoved { table: e.id })
        .collect();
    for p in &analysis.pairs {
        let table = p.ids();
        if p.old.text.trim() != p.new.text.trim() {
            out.push(Change::TableRenamed {
                table,
                from: p.old.text.clone(),
                to: p.new.text.clone(),
            });
        }
        for &(i, j) in &p.cols.renamed {
            out.push(Change::ColumnRenamed {
                table,
                from: p.ot.fields[i].name.clone(),
                to: p.nt.fields[j].name.clone(),
            });
        }
        for &i in &p.cols.removed {
            out.push(Change::ColumnRemoved {
                table,
                column: p.ot.fields[i].name.clone(),
            });
        }
        for &j in &p.cols.added {
            out.push(Change::ColumnAdded {
                table,
                column: p.nt.fields[j].name.clone(),
            });
        }
        for &(i, j) in &p.cols.pairs {
            let (of, nf) = (&p.ot.fields[i], &p.nt.fields[j]);
            if norm(&of.data_type) != norm(&nf.data_type) {
                out.push(Change::ColumnTypeChanged {
                    table,
                    column: nf.name.clone(),
                    from: of.data_type.trim().into(),
                    to: nf.data_type.trim().into(),
                });
            }
            if norm(&of.complement) != norm(&nf.complement) {
                out.push(Change::ColumnComplementChanged {
                    table,
                    column: nf.name.clone(),
                    from: of.complement.trim().into(),
                    to: nf.complement.trim().into(),
                });
            }
        }
        for &oi in &p.removed_cons {
            out.push(Change::ConstraintRemoved {
                table,
                kind: p.ot.constraints[oi].kind,
                index: oi,
            });
        }
        for &k in &p.added_cons {
            out.push(Change::ConstraintAdded {
                table,
                kind: p.nt.constraints[k].kind,
                index: k,
            });
        }
    }
    out.extend(
        analysis
            .added
            .iter()
            .map(|e| Change::TableAdded { table: e.id }),
    );
    out
}
