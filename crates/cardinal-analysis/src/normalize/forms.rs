//! Normal-form classification.
//!
//! [`normal_form`] reports the highest form a relation satisfies (1NF to BCNF) together with every
//! dependency that keeps it from the next one, so the UI can explain each violation.

use cardinal_i18n::tr;

use super::keys::*;
use super::types::*;

/// Classifies the relation `(attrs, fds)`. Uses [`DEFAULT_LIMIT`].
pub fn normal_form(attrs: &Attrs, fds: &[Fd]) -> Result<NormalFormReport, NormalizeError> {
    normal_form_with_limit(attrs, fds, DEFAULT_LIMIT)
}

/// Finds the highest normal form of the relation and every violation of the next ones.
///
/// Second normal form is checked by looking for proper subsets of a candidate key that determine a non-prime attribute. Third normal form and BCNF are checked against the minimal cover: a dependency whose left side is not a superkey violates BCNF if its right side is prime, and 3NF otherwise (unless the left side is part of a key, which is already a 2NF violation). Fails if `attrs` is empty, a dependency is unknown, or the limit is exceeded.
///
/// # Examples
///
/// ```
/// use cardinal_analysis::normalize::{normal_form, parse, NormalForm};
///
/// let s = parse("R(a, b, c)\na -> b\nb -> c").unwrap();
/// let report = normal_form(&s.attrs, &s.fds).unwrap();
/// assert_eq!(report.highest, NormalForm::Second);
/// assert_eq!(report.violations.len(), 1);
/// ```
pub fn normal_form_with_limit(
    attrs: &Attrs,
    fds: &[Fd],
    limit: usize,
) -> Result<NormalFormReport, NormalizeError> {
    check(attrs, fds)?;
    let keys = candidate_keys_with_limit(attrs, fds, limit)?;
    let prime: Attrs = keys.iter().flatten().cloned().collect();
    let cover = minimal_cover(fds);
    let mut violations = Vec::new();

    let mut work = 0usize;
    let mut reported: Vec<(Attrs, Attrs)> = Vec::new();
    for key in &keys {
        let kv: Vec<String> = key.iter().cloned().collect();
        for size in 0..kv.len() {
            let mut over = false;
            combinations(&kv, size, &mut |sub| {
                work += 1;
                if work > limit {
                    over = true;
                    return false;
                }
                let x: Attrs = sub.iter().cloned().collect();
                let already: Attrs = reported
                    .iter()
                    .filter(|(l, _)| l.is_subset(&x))
                    .flat_map(|(_, r)| r.iter().cloned())
                    .collect();
                let dep: Attrs = closure(&x, &cover)
                    .into_iter()
                    .filter(|a| !x.contains(a) && !prime.contains(a) && !already.contains(a))
                    .collect();
                if !dep.is_empty() {
                    reported.push((x, dep));
                }
                true
            });
            if over {
                return Err(NormalizeError::LimitExceeded { limit });
            }
        }
    }
    reported.sort();
    reported.dedup();
    for (x, dep) in reported {
        let key = keys
            .iter()
            .find(|k| x.is_subset(k) && x != **k)
            .cloned()
            .unwrap_or_default();
        let explanation = if x.is_empty() {
            tr!(
                "analysis.normalize.explain_constant",
                attrs = s(&dep),
                key = s(&key)
            )
        } else {
            tr!(
                "analysis.normalize.explain_partial",
                attrs = s(&dep),
                part = s(&x),
                key = s(&key)
            )
        };
        violations.push(Violation {
            fd: Fd { lhs: x, rhs: dep },
            breaks: NormalForm::Second,
            explanation,
        });
    }
    let has_2 = !violations.is_empty();

    let mut third = Vec::new();
    let mut bcnf = Vec::new();
    for fd in &cover {
        if is_superkey(&fd.lhs, attrs, fds) {
            continue;
        }
        let Some(text) = fd.rhs.iter().next() else {
            continue;
        };
        if prime.contains(text) {
            bcnf.push(Violation {
                fd: fd.clone(),
                breaks: NormalForm::Bcnf,
                explanation: tr!(
                    "analysis.normalize.explain_bcnf",
                    lhs = s(&fd.lhs),
                    attr = text
                ),
            });
            continue;
        }
        if keys.iter().any(|k| fd.lhs.is_subset(k)) {
            continue;
        }
        third.push(Violation {
            fd: fd.clone(),
            breaks: NormalForm::Third,
            explanation: tr!(
                "analysis.normalize.explain_transitive",
                attr = text,
                lhs = s(&fd.lhs)
            ),
        });
    }
    let has_3 = !third.is_empty();
    let has_b = !bcnf.is_empty();
    violations.extend(third);
    violations.extend(bcnf);
    let highest = [
        (has_2, NormalForm::First),
        (has_3, NormalForm::Second),
        (has_b, NormalForm::Third),
    ]
    .into_iter()
    .find_map(|(broken, form)| broken.then_some(form))
    .unwrap_or(NormalForm::Bcnf);
    Ok(NormalFormReport {
        highest,
        candidate_keys: keys,
        prime,
        violations,
    })
}
