//! Matching of the old and new diagram, the basis of [`diff`](super::diff).
//!
//! [`analyze`] pairs tables in three passes (same id and name, same name, same id with a
//! shared column), then pairs the columns of each table with [`match_columns`] and the
//! constraints by a signature that follows columns through the renames. What is left
//! unpaired on either side is an addition or a removal. All indices refer to positions in
//! the `fields` and `constraints` vectors, which is also what the scripts need.

use std::collections::{BTreeMap, BTreeSet};

use cardinal_core::model::*;

use super::change::TablePair;

/// Whitespace-collapsed, upper-case form of `text`, used to compare types and complements.
pub(super) fn norm(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

/// How the columns of an old table line up with those of the new one, as field indices.
#[derive(Default)]
pub(super) struct ColMatch {
    /// `(old, new)` indices of columns present in both, including renamed ones.
    pub(super) pairs: Vec<(usize, usize)>,
    /// Subset of `pairs` that matched by shape instead of by name.
    pub(super) renamed: Vec<(usize, usize)>,
    pub(super) removed: Vec<usize>,
    pub(super) added: Vec<usize>,
}

impl ColMatch {
    /// Old index of the column at `new_idx`, if it existed.
    pub(super) fn old_of(&self, new_idx: usize) -> Option<usize> {
        self.pairs.iter().find(|p| p.1 == new_idx).map(|p| p.0)
    }
    /// New index of the column at `old_idx`, if it survived.
    pub(super) fn new_of(&self, old_idx: usize) -> Option<usize> {
        self.pairs.iter().find(|p| p.0 == old_idx).map(|p| p.1)
    }
}

/// A table present in both diagrams, with its column and constraint matches.
pub(super) struct PairInfo<'a> {
    pub(super) old: &'a Element,
    pub(super) new: &'a Element,
    pub(super) ot: &'a Table,
    pub(super) nt: &'a Table,
    pub(super) cols: ColMatch,
    /// `(old, new)` indices of constraints that are unchanged.
    pub(super) cons: Vec<(usize, usize)>,
    pub(super) removed_cons: Vec<usize>,
    pub(super) added_cons: Vec<usize>,
}

impl PairInfo<'_> {
    /// Ids of the table in the old and the new diagram, which key every per-table change in the diff.
    pub(super) fn ids(&self) -> TablePair {
        TablePair {
            old: self.old.id,
            new: self.new.id,
        }
    }
}

/// Result of [`analyze`]: matched tables plus those only in one diagram.
pub(super) struct Analysis<'a> {
    pub(super) pairs: Vec<PairInfo<'a>>,
    pub(super) removed: Vec<&'a Element>,
    pub(super) added: Vec<&'a Element>,
}

impl<'a> Analysis<'a> {
    /// The pair whose new table has id `id`.
    pub(super) fn pair_by_new(&self, id: ElementId) -> Option<&PairInfo<'a>> {
        self.pairs.iter().find(|p| p.new.id == id)
    }
    /// The pair whose old table has id `id`.
    pub(super) fn pair_by_old(&self, id: ElementId) -> Option<&PairInfo<'a>> {
        self.pairs.iter().find(|p| p.old.id == id)
    }
}

/// Elements of `diagram` that are tables, with their table data, in diagram order.
pub(super) fn tables(diagram: &Diagram) -> Vec<(&Element, &Table)> {
    diagram
        .elements
        .iter()
        .filter_map(|e| e.table().map(|t| (e, t)))
        .collect()
}

/// Whether two fields differ at most by name: same type, complement and key flags.
pub(super) fn similar(from: &Field, to: &Field) -> bool {
    norm(&from.data_type) == norm(&to.data_type)
        && norm(&from.complement) == norm(&to.complement)
        && from.primary_key == to.primary_key
        && from.foreign_key == to.foreign_key
        && from.unique == to.unique
}

/// Pairs the columns of `ot` and `nt`.
///
/// First by exact name. Of what remains, a column in the same position with a [`similar`]
/// definition counts as a rename; that is a heuristic and can be wrong when several
/// columns are swapped. Separator rows are never columns.
pub(super) fn match_columns(ot: &Table, nt: &Table) -> ColMatch {
    let is_col = |t: &Table, i: usize| t.fields.get(i).is_some_and(|f| !f.separator);
    let mut old_used = vec![false; ot.fields.len()];
    let mut new_match: Vec<Option<usize>> = vec![None; nt.fields.len()];
    for (j, nf) in nt.fields.iter().enumerate().filter(|(_, f)| !f.separator) {
        if let Some(i) = (0..ot.fields.len())
            .find(|&i| !old_used[i] && is_col(ot, i) && ot.fields[i].name.trim() == nf.name.trim())
        {
            old_used[i] = true;
            new_match[j] = Some(i);
        }
    }
    let mut col_match = ColMatch::default();
    for (j, nf) in nt.fields.iter().enumerate().filter(|(_, f)| !f.separator) {
        if new_match[j].is_none() && is_col(ot, j) && !old_used[j] && similar(&ot.fields[j], nf) {
            old_used[j] = true;
            new_match[j] = Some(j);
            col_match.renamed.push((j, j));
        }
    }
    for (j, matched) in new_match.iter().enumerate() {
        match matched {
            Some(i) => col_match.pairs.push((*i, j)),
            None if is_col(nt, j) => col_match.added.push(j),
            None => {}
        }
    }
    col_match.removed = (0..ot.fields.len())
        .filter(|&i| !old_used[i] && is_col(ot, i))
        .collect();
    col_match
}

/// Comparable identity of a constraint: kind, name, column indices (in new-table terms), referenced table and columns, and actions.
#[derive(PartialEq)]
pub(super) struct Sig {
    pub(super) kind: ConstraintKind,
    pub(super) name: String,
    pub(super) cols: Vec<usize>,
    pub(super) refs: Option<ElementId>,
    pub(super) ref_cols: Vec<usize>,
    pub(super) del: String,
    pub(super) upd: String,
}

/// Matches `old` against `new`.
///
/// A constraint is unchanged when its signature, translated through the column and table
/// matches, equals one in the new table; otherwise the old one is removed and the new one added.
/// Constraints without fields are ignored.
pub(super) fn analyze<'a>(old: &'a Diagram, new: &'a Diagram) -> Analysis<'a> {
    let ots = tables(old);
    let nts = tables(new);
    let mut used = vec![false; ots.len()];
    let mut matched: Vec<Option<usize>> = vec![None; nts.len()];
    let same_name = |x: &Element, y: &Element| x.text.trim().eq_ignore_ascii_case(y.text.trim());
    let shares_column = |x: &Table, y: &Table| {
        let cols = |t: &Table| {
            t.fields
                .iter()
                .filter(|f| !f.separator)
                .map(|f| f.name.trim().to_lowercase())
                .collect::<BTreeSet<_>>()
        };
        let (left, right) = (cols(x), cols(y));
        (left.is_empty() && right.is_empty()) || !left.is_disjoint(&right)
    };
    let passes: [&dyn Fn(usize, usize) -> bool; 3] = [
        &|i, j| ots[i].0.id == nts[j].0.id && same_name(ots[i].0, nts[j].0),
        &|i, j| same_name(ots[i].0, nts[j].0),
        &|i, j| ots[i].0.id == nts[j].0.id && shares_column(ots[i].1, nts[j].1),
    ];
    for pass in passes {
        for (j, slot) in matched.iter_mut().enumerate() {
            if slot.is_some() {
                continue;
            }
            if let Some(i) = (0..ots.len()).find(|&i| !used[i] && pass(i, j)) {
                used[i] = true;
                *slot = Some(i);
            }
        }
    }
    let mut analysis = Analysis {
        pairs: Vec::new(),
        removed: Vec::new(),
        added: Vec::new(),
    };
    for (j, slot) in matched.iter().enumerate() {
        match slot {
            Some(i) => {
                let (oe, ot) = ots[*i];
                let (ne, nt) = nts[j];
                analysis.pairs.push(PairInfo {
                    old: oe,
                    new: ne,
                    ot,
                    nt,
                    cols: match_columns(ot, nt),
                    cons: vec![],
                    removed_cons: vec![],
                    added_cons: vec![],
                });
            }
            None => analysis.added.push(nts[j].0),
        }
    }
    analysis.removed = (0..ots.len())
        .filter(|&i| !used[i])
        .map(|i| ots[i].0)
        .collect();

    let maps: BTreeMap<ElementId, (ElementId, Vec<Option<usize>>)> = analysis
        .pairs
        .iter()
        .map(|p| {
            (
                p.old.id,
                (
                    p.new.id,
                    (0..p.ot.fields.len()).map(|i| p.cols.new_of(i)).collect(),
                ),
            )
        })
        .collect();
    let sig_new = |c: &Constraint| Sig {
        kind: c.kind,
        name: c.name.trim().to_string(),
        cols: c.fields.clone(),
        refs: if c.kind == ConstraintKind::ForeignKey {
            c.references
        } else {
            None
        },
        ref_cols: if c.kind == ConstraintKind::ForeignKey {
            c.referenced_fields.clone()
        } else {
            vec![]
        },
        del: norm(&c.on_delete),
        upd: norm(&c.on_update),
    };
    let sig_old = |constraint: &Constraint, own: &[Option<usize>]| -> Option<Sig> {
        let cols: Option<Vec<usize>> = constraint
            .fields
            .iter()
            .map(|&i| own.get(i).copied().flatten())
            .collect();
        let (refs, ref_cols) = if constraint.kind == ConstraintKind::ForeignKey {
            match constraint.references {
                Some(referenced) => {
                    let (nid, rmap) = maps.get(&referenced)?;
                    let rc: Option<Vec<usize>> = constraint
                        .referenced_fields
                        .iter()
                        .map(|&i| rmap.get(i).copied().flatten())
                        .collect();
                    (Some(*nid), rc?)
                }
                None => (None, constraint.referenced_fields.clone()),
            }
        } else {
            (None, vec![])
        };
        Some(Sig {
            kind: constraint.kind,
            name: constraint.name.trim().to_string(),
            cols: cols?,
            refs,
            ref_cols,
            del: norm(&constraint.on_delete),
            upd: norm(&constraint.on_update),
        })
    };
    for pair in &mut analysis.pairs {
        let own: Vec<Option<usize>> = (0..pair.ot.fields.len())
            .map(|i| pair.cols.new_of(i))
            .collect();
        let new_sigs: Vec<Option<Sig>> = pair
            .nt
            .constraints
            .iter()
            .map(|c| (!c.fields.is_empty()).then(|| sig_new(c)))
            .collect();
        let mut new_used = vec![false; new_sigs.len()];
        for (oi, constraint) in pair.ot.constraints.iter().enumerate() {
            if constraint.fields.is_empty() {
                continue;
            }
            let sig = sig_old(constraint, &own);
            let hit = sig.and_then(|sig| {
                (0..new_sigs.len()).find(|&k| !new_used[k] && new_sigs[k].as_ref() == Some(&sig))
            });
            match hit {
                Some(k) => {
                    new_used[k] = true;
                    pair.cons.push((oi, k));
                }
                None => pair.removed_cons.push(oi),
            }
        }
        pair.added_cons = (0..new_sigs.len())
            .filter(|&k| !new_used[k] && new_sigs[k].is_some())
            .collect();
    }
    analysis
}
