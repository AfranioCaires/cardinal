//! The normalization workbench: functional-dependency analysis of a typed schema, the text a table starts from, and
//! the decomposition that applies the proposal to the table.
//!
//! [`analyse`] parses the typed schema, finds candidate keys and the highest normal form, groups violations into
//! [`Problem`]s and, below 3NF, attaches a lossless 3NF synthesis.

use cardinal_analysis::normalize::{self, NormalForm};
use cardinal_core::{Diagram, ElementId, ElementKind};
use cardinal_i18n::tr;

use crate::doc::Document;

/// Where a table keeps the dependency text typed for it.
pub const FDS_KEY: &str = cardinal_core::extra::FUNCTIONAL_DEPENDENCIES;

fn saved_fds(extra: &std::collections::BTreeMap<String, String>) -> Option<&String> {
    extra.get(FDS_KEY)
}

/// The dependency text table `id` starts from: the one saved for it, or its columns with the primary key determining
/// every other one.
pub fn table_fds(diagram: &Diagram, id: ElementId) -> Option<String> {
    let element = diagram.get(id)?;
    let ElementKind::Table(table) = &element.kind else {
        return None;
    };
    if let Some(saved) = saved_fds(&element.extra).filter(|s| !s.trim().is_empty()) {
        return Some(saved.clone());
    }
    let cols = || table.fields.iter().filter(|f| !f.separator);
    let names: Vec<&str> = cols().map(|f| f.name.as_str()).collect();
    let key: Vec<&str> = cols()
        .filter(|f| f.primary_key)
        .map(|f| f.name.as_str())
        .collect();
    let rest: Vec<&str> = cols()
        .filter(|f| !f.primary_key)
        .map(|f| f.name.as_str())
        .collect();
    let mut text = format!("{}({})\n", element.text, names.join(", "));
    if !key.is_empty() && !rest.is_empty() {
        text += &format!("{} -> {}\n", key.join(", "), rest.join(", "));
    }
    Some(text)
}

#[derive(Clone, Debug)]
/// One normal-form violation, grouped by determinant and broken form.
pub struct Problem {
    /// Dependency chain as shown to the user, such as `number → ssn → name, city` for a transitive case.
    pub chain: String,
    /// Localized name of the violated rule.
    pub kind: &'static str,
    /// Localized advice on how to fix it.
    pub hint: String,
}

#[derive(Clone, Debug)]
/// Result of analysing a dependency text.
pub struct FdReport {
    /// Highest normal form the schema satisfies.
    pub form: NormalForm,
    pub keys: Vec<Vec<String>>,
    pub problems: Vec<Problem>,
    /// Proposed 3NF relations, or `None` when the schema is already in 3NF or better.
    pub rels: Option<Vec<normalize::Relation>>,
    /// Attributes in order of first appearance in the typed text, used to keep every list in the user's own ordering.
    pub order: Vec<String>,
}

impl FdReport {
    pub fn ordered(&self, set: &normalize::Attrs) -> Vec<String> {
        let mut v: Vec<String> = set.iter().cloned().collect();
        v.sort_by_key(|a| self.order.iter().position(|o| o == a).unwrap_or(usize::MAX));
        v
    }
}

fn appearance_order(text: &str, attrs: &normalize::Attrs) -> Vec<String> {
    let mut v: Vec<(usize, String)> = attrs
        .iter()
        .map(|a| (text.find(a.as_str()).unwrap_or(usize::MAX), a.clone()))
        .collect();
    v.sort();
    v.into_iter().map(|(_, a)| a).collect()
}

/// Analyses a dependency text of the form `R(a, b, c)` followed by `a -> b` lines.
/// Returns the parse or analysis error as display text.
pub fn analyse(text: &str) -> Result<FdReport, String> {
    let schema = normalize::parse(text).map_err(|e| e.to_string())?;
    let report = normalize::normal_form(&schema.attrs, &schema.fds).map_err(|e| e.to_string())?;
    let mut out = FdReport {
        form: report.highest,
        keys: Vec::new(),
        problems: Vec::new(),
        rels: None,
        order: appearance_order(text, &schema.attrs),
    };
    out.keys = report
        .candidate_keys
        .iter()
        .map(|k| out.ordered(k))
        .collect();
    let key = out.keys.first().cloned().unwrap_or_default().join(", ");
    let mut groups: Vec<(normalize::Attrs, NormalForm, normalize::Attrs)> = Vec::new();
    for v in &report.violations {
        match groups
            .iter_mut()
            .find(|g| g.0 == v.fd.lhs && g.1 == v.breaks)
        {
            Some(group) => group.2.extend(v.fd.rhs.iter().cloned()),
            None => groups.push((v.fd.lhs.clone(), v.breaks, v.fd.rhs.clone())),
        }
    }
    out.problems = groups
        .into_iter()
        .map(|(lhs, breaks, rhs)| {
            let lhs_text = out.ordered(&lhs).join(", ");
            let text = out.ordered(&rhs).join(", ");
            match breaks {
                NormalForm::Second => Problem {
                    chain: format!("{lhs_text} → {text}"),
                    kind: tr!("check.partial_kind"),
                    hint: tr!("check.partial_hint", key = key, l = lhs_text),
                },
                NormalForm::Third => Problem {
                    chain: format!("{key} → {lhs_text} → {text}"),
                    kind: tr!("check.transitive_kind"),
                    hint: tr!("check.transitive_hint", l = lhs_text),
                },
                _ => Problem {
                    chain: format!("{lhs_text} → {text}"),
                    kind: tr!("check.bcnf_kind"),
                    hint: tr!("check.bcnf_hint", l = lhs_text),
                },
            }
        })
        .collect();
    if report.highest < NormalForm::Third {
        let mut rels =
            normalize::synthesize_3nf(&schema.attrs, &schema.fds).map_err(|e| e.to_string())?;
        let pos = |r: &normalize::Relation| {
            r.key
                .iter()
                .filter_map(|a| out.order.iter().position(|o| o == a))
                .min()
                .unwrap_or(usize::MAX)
        };
        rels.sort_by_key(pos);
        out.rels = Some(rels);
    }
    Ok(out)
}

/// Keeps `text` as the dependency text of table `id`, as one undo step when it changed.
pub fn save(doc: &mut Document, id: ElementId, text: &str) {
    let changed = doc
        .diagram
        .get(id)
        .filter(|e| e.table().is_some())
        .is_some_and(|e| saved_fds(&e.extra).map(String::as_str) != Some(text));
    if changed {
        doc.edit(tr!("check.edit_fds"), |diagram| {
            if let Some(element) = diagram.get_mut(id) {
                element.extra.insert(FDS_KEY.into(), text.to_string());
            }
        });
    }
}

/// Splits table `id` into the relations `rels`, as one undo step, selecting the table and the new ones. Answers how
/// many tables there are now, or the reason it could not.
pub fn apply(
    doc: &mut Document,
    id: ElementId,
    rels: &[normalize::Relation],
) -> Result<usize, String> {
    let mut next = doc.diagram.clone();
    let new = cardinal_analysis::decompose::apply_decomposition(&mut next, id, rels)?;
    if let Some(element) = next.get_mut(id) {
        element.extra.remove(FDS_KEY);
    }
    doc.edit(tr!("check.edit_normalize"), |diagram| *diagram = next);
    let mut picked = vec![id];
    picked.extend(new.iter().copied());
    doc.select(picked);
    Ok(new.len() + 1)
}

#[cfg(test)]
mod tests;
