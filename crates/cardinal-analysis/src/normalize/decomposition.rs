//! Lossless decompositions: 3NF synthesis and BCNF decomposition.
//!
//! [`synthesize_3nf`] always preserves dependencies. [`decompose_bcnf`] splits on violations until every
//! relation is in BCNF and then reports which dependencies the split lost, using the preservation test in
//! [`preserved`]. Both work on the minimal cover and share the step limit of the other normalization algorithms.

use super::keys::*;
use super::types::*;

/// Decomposes into third normal form with Bernstein's synthesis: one relation per left side of the minimal cover, plus a relation holding a candidate key if none contains one, minus relations contained in others.
///
/// The result is dependency-preserving and lossless. Each relation's `key` is a minimal key under the cover.
///
/// 3NF synthesis: Bernstein, ACM TODS 1(4), 1976, doi:10.1145/320493.320489
pub fn synthesize_3nf(attrs: &Attrs, fds: &[Fd]) -> Result<Vec<Relation>, NormalizeError> {
    check(attrs, fds)?;
    let cover = minimal_cover(fds);
    let mut rels: Vec<(Attrs, Attrs)> = Vec::new();
    for group in merge_lhs(&cover) {
        let mut relation = group.lhs.clone();
        relation.extend(group.rhs.iter().cloned());
        rels.push((relation, group.lhs));
    }
    let keys = candidate_keys(attrs, fds)?;
    if !rels
        .iter()
        .any(|(r, _)| keys.iter().any(|k| k.is_subset(r)))
    {
        let k = keys.first().cloned().unwrap_or_else(|| attrs.clone());
        rels.push((k.clone(), k));
    }
    let mut keep: Vec<(Attrs, Attrs)> = Vec::new();
    for (i, (relation, k)) in rels.iter().enumerate() {
        let contained = rels
            .iter()
            .enumerate()
            .any(|(j, (o, _))| j != i && relation.is_subset(o) && (relation != o || j < i));
        if !contained {
            keep.push((relation.clone(), k.clone()));
        }
    }
    Ok(keep
        .into_iter()
        .map(|(relation, k)| {
            let key = if closure(&k, &cover).is_superset(&relation) {
                some_key(&k, &cover)
            } else {
                some_key(&relation, &cover)
            };
            Relation {
                fds: cover_inside(&relation, &cover),
                attrs: relation,
                key,
            }
        })
        .collect())
}

/// Finds a set `x` inside `relation` whose closure within `relation` is a strict superset of `x` but not all of `relation`, which is a BCNF violation. Checks the cover's left sides first, then arbitrary subsets, counting steps in `work`.
pub(super) fn bcnf_violation(
    relation: &Attrs,
    cover: &[Fd],
    work: &mut usize,
    limit: usize,
) -> Result<Option<Attrs>, NormalizeError> {
    let bad = |x: &Attrs| {
        let closed: Attrs = closure(x, cover).intersection(relation).cloned().collect();
        closed != *x && !closed.is_superset(relation)
    };
    for fd in cover {
        if fd.lhs.is_subset(relation) && fd.rhs.is_subset(relation) && bad(&fd.lhs) {
            return Ok(Some(fd.lhs.clone()));
        }
    }
    let rv: Vec<String> = relation.iter().cloned().collect();
    let mut found = None;
    let mut over = false;
    for k in 1..rv.len().saturating_sub(1) {
        combinations(&rv, k, &mut |sub| {
            *work += 1;
            if *work > limit {
                over = true;
                return false;
            }
            let x: Attrs = sub.iter().cloned().collect();
            if bad(&x) {
                found = Some(x);
                return false;
            }
            true
        });
        if over {
            return Err(NormalizeError::LimitExceeded { limit });
        }
        if found.is_some() {
            break;
        }
    }
    Ok(found)
}

/// True when `fd` can be derived from the dependencies enforced inside the relations `rels` (the polynomial-time preservation test, without computing projections).
pub(super) fn preserved(fd: &Fd, rels: &[Attrs], cover: &[Fd]) -> bool {
    let mut closed = fd.lhs.clone();
    loop {
        let before = closed.len();
        for relation in rels {
            let zr: Attrs = closed.intersection(relation).cloned().collect();
            let add: Attrs = closure(&zr, cover)
                .intersection(relation)
                .cloned()
                .collect();
            closed.extend(add);
        }
        if closed.len() == before {
            return closed.is_superset(&fd.rhs);
        }
    }
}

/// Decomposes into BCNF. Uses [`DEFAULT_LIMIT`].
pub fn decompose_bcnf(attrs: &Attrs, fds: &[Fd]) -> Result<BcnfDecomposition, NormalizeError> {
    decompose_bcnf_with_limit(attrs, fds, DEFAULT_LIMIT)
}

/// Splits relations on BCNF violations until none remain.
///
/// The result is lossless but may lose dependencies, which are reported in [`BcnfDecomposition::lost`]. Relations contained in another are dropped.
pub fn decompose_bcnf_with_limit(
    attrs: &Attrs,
    fds: &[Fd],
    limit: usize,
) -> Result<BcnfDecomposition, NormalizeError> {
    check(attrs, fds)?;
    let cover = minimal_cover(fds);
    let mut work = 0usize;
    let mut pending = vec![attrs.clone()];
    let mut done: Vec<Attrs> = Vec::new();
    while let Some(relation) = pending.pop() {
        match bcnf_violation(&relation, &cover, &mut work, limit)? {
            Some(x) => {
                let xp: Attrs = closure(&x, &cover)
                    .intersection(&relation)
                    .cloned()
                    .collect();
                let mut rest: Attrs = relation.difference(&xp).cloned().collect();
                rest.extend(x.iter().cloned());
                pending.push(rest);
                pending.push(xp);
            }
            None => {
                if !done.iter().any(|d| relation.is_subset(d)) {
                    done.retain(|d| !d.is_subset(&relation));
                    done.push(relation);
                }
            }
        }
    }
    let lost = merge_lhs(
        &cover
            .iter()
            .filter(|f| !preserved(f, &done, &cover))
            .cloned()
            .collect::<Vec<_>>(),
    );
    let relations = done
        .into_iter()
        .map(|relation| Relation {
            key: some_key(&relation, &cover),
            fds: cover_inside(&relation, &cover),
            attrs: relation,
        })
        .collect();
    Ok(BcnfDecomposition { relations, lost })
}

/// True when joining the projections on `rels` always reproduces the relation `attrs` under `fds`, decided with the chase tableau.
///
/// Chase test: Aho, Beeri, Ullman, ACM TODS 4(3), 1979, doi:10.1145/320083.320091
pub fn is_lossless(attrs: &Attrs, rels: &[Attrs], fds: &[Fd]) -> bool {
    let cols: Vec<&String> = attrs.iter().collect();
    let mut tableau: Vec<Vec<Option<usize>>> = rels
        .iter()
        .enumerate()
        .map(|(i, r)| {
            cols.iter()
                .map(|c| if r.contains(*c) { None } else { Some(i) })
                .collect()
        })
        .collect();
    let fds = minimal_cover(fds);
    loop {
        let mut changed = false;
        for fd in &fds {
            let lhs: Vec<usize> = fd
                .lhs
                .iter()
                .filter_map(|a| cols.iter().position(|c| *c == a))
                .collect();
            let Some(rj) = fd
                .rhs
                .iter()
                .next()
                .and_then(|a| cols.iter().position(|c| *c == a))
            else {
                continue;
            };
            for i in 0..tableau.len() {
                for k in i + 1..tableau.len() {
                    if lhs.iter().all(|&j| tableau[i][j] == tableau[k][j])
                        && tableau[i][rj] != tableau[k][rj]
                    {
                        let v = if tableau[i][rj].is_none() || tableau[k][rj].is_none() {
                            None
                        } else {
                            tableau[i][rj].min(tableau[k][rj])
                        };
                        let old = [tableau[i][rj], tableau[k][rj]];
                        for row in tableau.iter_mut() {
                            if old.contains(&row[rj]) {
                                row[rj] = v;
                            }
                        }
                        changed = true;
                    }
                }
            }
        }
        if tableau.iter().any(|row| row.iter().all(Option::is_none)) {
            return true;
        }
        if !changed {
            return false;
        }
    }
}
