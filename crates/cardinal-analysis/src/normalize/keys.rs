//! Closures and candidate keys.
//!
//! [`closure`] is the building block of every other algorithm. [`candidate_keys`] enumerates subsets by
//! increasing size, starting from the attributes that never appear on a right side, and stops at the step
//! limit instead of running exponentially long. The `pub(super)` helpers validate input and enumerate
//! combinations for the sibling modules.

use super::syntax::format_fd;
use super::types::*;

/// Every attribute that appears in any dependency.
pub fn attributes_of(fds: &[Fd]) -> Attrs {
    fds.iter()
        .flat_map(|f| f.lhs.iter().chain(&f.rhs))
        .cloned()
        .collect()
}

/// The attribute closure `x+`: every attribute functionally determined by `x` under `fds`.
pub fn closure(x: &Attrs, fds: &[Fd]) -> Attrs {
    let mut c = x.clone();
    loop {
        let before = c.len();
        for f in fds {
            if f.lhs.is_subset(&c) {
                c.extend(f.rhs.iter().cloned());
            }
        }
        if c.len() == before {
            return c;
        }
    }
}

/// Validates the input of the public algorithms: `attrs` must be non-empty and every dependency must only mention its attributes.
pub(super) fn check(attrs: &Attrs, fds: &[Fd]) -> Result<(), NormalizeError> {
    if attrs.is_empty() {
        return Err(NormalizeError::NoAttributes);
    }
    for f in fds {
        if let Some(text) = f.lhs.iter().chain(&f.rhs).find(|a| !attrs.contains(*a)) {
            return Err(NormalizeError::UnknownAttribute {
                fd: format_fd(f),
                attr: text.clone(),
            });
        }
    }
    Ok(())
}

/// Calls `f` with each `k`-element subset of `items`, in lexicographic index order. Stops and returns `false` as soon as `f` returns `false`.
pub(super) fn combinations<T: Clone>(
    items: &[T],
    k: usize,
    f: &mut dyn FnMut(&[T]) -> bool,
) -> bool {
    fn go<T: Clone>(
        items: &[T],
        k: usize,
        start: usize,
        cur: &mut Vec<T>,
        f: &mut dyn FnMut(&[T]) -> bool,
    ) -> bool {
        if cur.len() == k {
            return f(cur);
        }
        for i in start..items.len() {
            if items.len() - i < k - cur.len() {
                break;
            }
            cur.push(items[i].clone());
            if !go(items, k, i + 1, cur, f) {
                return false;
            }
            cur.pop();
        }
        true
    }
    go(items, k, 0, &mut Vec::new(), f)
}

/// Candidate keys of the relation, smallest first. Uses [`DEFAULT_LIMIT`].
pub fn candidate_keys(attrs: &Attrs, fds: &[Fd]) -> Result<Vec<Attrs>, NormalizeError> {
    candidate_keys_with_limit(attrs, fds, DEFAULT_LIMIT)
}

/// All minimal keys of `attrs` under `fds`, sorted by size and then alphabetically.
///
/// Attributes that never appear on a right side are in every key, and attributes that appear only on right sides are in none, so only the attributes in between are enumerated. `limit` bounds the number of closures computed.
pub fn candidate_keys_with_limit(
    attrs: &Attrs,
    fds: &[Fd],
    limit: usize,
) -> Result<Vec<Attrs>, NormalizeError> {
    check(attrs, fds)?;
    let fds: Vec<Fd> = fds.iter().filter(|f| !f.is_trivial()).cloned().collect();
    let in_rhs: Attrs = fds
        .iter()
        .flat_map(|f| f.rhs.difference(&f.lhs))
        .cloned()
        .collect();
    let in_lhs: Attrs = fds.iter().flat_map(|f| f.lhs.iter()).cloned().collect();
    let core: Attrs = attrs.difference(&in_rhs).cloned().collect();
    if closure(&core, &fds).is_superset(attrs) {
        return Ok(vec![core]);
    }
    let middle: Vec<String> = attrs
        .iter()
        .filter(|a| in_rhs.contains(*a) && in_lhs.contains(*a))
        .cloned()
        .collect();
    let mut keys: Vec<Attrs> = Vec::new();
    let mut work = 0usize;
    let mut over = false;
    for k in 1..=middle.len() {
        combinations(&middle, k, &mut |sub| {
            let mut x = core.clone();
            x.extend(sub.iter().cloned());
            if keys.iter().any(|key| key.is_subset(&x)) {
                return true;
            }
            work += 1;
            if work > limit {
                over = true;
                return false;
            }
            if closure(&x, &fds).is_superset(attrs) {
                keys.push(x);
            }
            true
        });
        if over {
            return Err(NormalizeError::LimitExceeded { limit });
        }
    }
    keys.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    Ok(keys)
}

/// A minimal (canonical) cover of `fds`: single-attribute right sides, no extraneous left-side attribute and no redundant dependency. The result is sorted and deterministic.
pub fn minimal_cover(fds: &[Fd]) -> Vec<Fd> {
    let mut g: Vec<Fd> = Vec::new();
    for f in fds {
        for a in f.rhs.difference(&f.lhs) {
            g.push(Fd {
                lhs: f.lhs.clone(),
                rhs: [a.clone()].into(),
            });
        }
    }
    g.sort();
    g.dedup();
    for i in 0..g.len() {
        let mut lhs = g[i].lhs.clone();
        for a in g[i].lhs.iter() {
            if lhs.len() <= 1 {
                break;
            }
            let mut smaller = lhs.clone();
            smaller.remove(a);
            if closure(&smaller, &g).is_superset(&g[i].rhs) {
                lhs = smaller;
            }
        }
        g[i].lhs = lhs;
    }
    g.sort();
    g.dedup();
    let mut i = 0;
    while i < g.len() {
        let fd = g.remove(i);
        if closure(&fd.lhs, &g).is_superset(&fd.rhs) {
            continue;
        }
        g.insert(i, fd);
        i += 1;
    }
    g
}

/// Groups dependencies with equal left sides into one with the union of their right sides.
pub fn merge_lhs(fds: &[Fd]) -> Vec<Fd> {
    let mut out: Vec<Fd> = Vec::new();
    let mut sorted = fds.to_vec();
    sorted.sort();
    for f in sorted {
        match out.last_mut() {
            Some(l) if l.lhs == f.lhs => l.rhs.extend(f.rhs),
            _ => out.push(f),
        }
    }
    out
}

/// True when `x` determines every attribute of `attrs`.
pub(super) fn is_superkey(x: &Attrs, attrs: &Attrs, fds: &[Fd]) -> bool {
    closure(x, fds).is_superset(attrs)
}

/// Reduces `r` to a minimal key by dropping attributes while the closure still covers `r`. Which key is found depends on the attribute order.
pub(super) fn some_key(r: &Attrs, fds: &[Fd]) -> Attrs {
    let mut k = r.clone();
    for a in r {
        let mut smaller = k.clone();
        smaller.remove(a);
        if closure(&smaller, fds).is_superset(r) {
            k = smaller;
        }
    }
    k
}

/// The dependencies of `cover` that mention only attributes of `r`, merged by left side.
pub(super) fn cover_inside(r: &Attrs, cover: &[Fd]) -> Vec<Fd> {
    merge_lhs(
        &cover
            .iter()
            .filter(|f| f.lhs.is_subset(r) && f.rhs.is_subset(r))
            .cloned()
            .collect::<Vec<_>>(),
    )
}
