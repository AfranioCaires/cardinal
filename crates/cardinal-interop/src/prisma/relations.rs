//! Turns logical foreign keys into Prisma relations and applies Prisma's constraints on them.

use std::collections::{HashMap, HashSet};

use cardinal_core::*;

use super::naming::{lcfirst, pascal, plural, relation_stem};
use super::schema::{Model, Rel};
use super::types::PType;
use super::PrismaProvider;
use crate::graph;
use crate::util::Namer;

/// Maps a referential action to Prisma's spelling. `RESTRICT` becomes `NoAction` on SQL Server, which has no `Restrict`.
fn action(rule: &str, prisma_provider: PrismaProvider) -> Option<&'static str> {
    let text = match rule.trim().to_uppercase().as_str() {
        "CASCADE" => "Cascade",
        "RESTRICT" => {
            if prisma_provider == PrismaProvider::Sqlserver {
                "NoAction"
            } else {
                "Restrict"
            }
        }
        "SET NULL" => "SetNull",
        "SET DEFAULT" => "SetDefault",
        "NO ACTION" => "NoAction",
        _ => return None,
    };
    Some(text)
}

/// Resolves each usable foreign key into a [`Rel`].
///
/// Keys with a missing parent, mismatched column counts or fields on separator rows are dropped.
/// A relation is one-to-one when its columns equal the primary key or a unique set. `SetNull` is discarded when the columns are required.
pub(super) fn collect(
    models: &[Model],
    index_of: &HashMap<ElementId, usize>,
    provider: PrismaProvider,
) -> Vec<Rel> {
    let mut rels: Vec<Rel> = Vec::new();
    for (ci, model) in models.iter().enumerate() {
        for constraint in model
            .table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(&pi) = constraint.references.and_then(|r| index_of.get(&r)) else {
                continue;
            };
            if constraint.fields.is_empty()
                || constraint.fields.len() != constraint.referenced_fields.len()
            {
                continue;
            }
            let fields: Option<Vec<usize>> = constraint
                .fields
                .iter()
                .map(|&i| model.of_field.get(i).copied().flatten())
                .collect();
            let refs: Option<Vec<usize>> = constraint
                .referenced_fields
                .iter()
                .map(|&i| models[pi].of_field.get(i).copied().flatten())
                .collect();
            let (Some(fields), Some(refs)) = (fields, refs) else {
                continue;
            };
            let optional = fields.iter().any(|&f| model.scalars[f].optional);
            let mut sorted = fields.clone();
            sorted.sort_unstable();
            let pk: Vec<usize> = {
                let mut columns: Vec<usize> = graph::pk_fields(model.table)
                    .into_iter()
                    .filter_map(|i| model.of_field.get(i).copied().flatten())
                    .collect();
                columns.sort_unstable();
                columns
            };
            let unique_sets: Vec<Vec<usize>> = model
                .table
                .constraints
                .iter()
                .filter(|x| x.kind == ConstraintKind::Unique)
                .map(|unique| {
                    let mut columns: Vec<usize> = unique
                        .fields
                        .iter()
                        .filter_map(|&i| model.of_field.get(i).copied().flatten())
                        .collect();
                    columns.sort_unstable();
                    columns
                })
                .chain(
                    model
                        .table
                        .fields
                        .iter()
                        .enumerate()
                        .filter(|(_, f)| f.unique)
                        .filter_map(|(i, _)| model.of_field[i].map(|s| vec![s])),
                )
                .collect();
            let one_to_one = sorted == pk || unique_sets.contains(&sorted);
            let mut on_delete = action(&constraint.on_delete, provider);
            if on_delete == Some("SetNull") && !optional {
                on_delete = None;
            }
            let mut on_update = action(&constraint.on_update, provider);
            if on_update == Some("SetNull") && !optional {
                on_update = None;
            }
            let map = (!constraint.name.trim().is_empty() && provider != PrismaProvider::Sqlite)
                .then(|| constraint.name.trim().to_string());
            rels.push(Rel {
                child: ci,
                parent: pi,
                fields,
                refs,
                name: None,
                child_field: String::new(),
                parent_field: String::new(),
                optional,
                one_to_one,
                on_delete,
                on_update,
                map,
            });
        }
    }
    rels
}

/// Makes sure every referenced column set is unique on the parent, adding `@unique` or `@@unique` when it is not, as Prisma requires.
pub(super) fn require_unique_parents(models: &mut [Model], rels: &[Rel]) {
    // Referenced columns must be a unique criterion of the parent.
    for rel in rels {
        let mut want = rel.refs.clone();
        want.sort_unstable();
        let model = &models[rel.parent];
        let pk: Vec<usize> = {
            let mut columns: Vec<usize> = graph::pk_fields(model.table)
                .into_iter()
                .filter_map(|i| model.of_field.get(i).copied().flatten())
                .collect();
            columns.sort_unstable();
            columns
        };
        let has = pk == want
            || (want.len() == 1
                && model.scalars[want[0]]
                    .attrs
                    .iter()
                    .any(|a| a.starts_with("@unique") || a.starts_with("@id")))
            || model.block.iter().any(|block_line| {
                let names: Vec<&str> = want
                    .iter()
                    .map(|&i| model.scalars[i].name.as_str())
                    .collect();
                block_line.starts_with(&format!("@@unique([{}]", names.join(", ")))
            });
        if !has {
            let names: Vec<String> = rel
                .refs
                .iter()
                .map(|&i| model.scalars[i].name.clone())
                .collect();
            let line = if names.len() == 1 {
                None
            } else {
                Some(format!("@@unique([{}])", names.join(", ")))
            };
            let pm = &mut models[rel.parent];
            match line {
                Some(line) => {
                    if !pm.block.contains(&line) {
                        pm.block.push(line);
                    }
                }
                None => pm.scalars[rel.refs[0]].attrs.push("@unique".into()),
            }
            pm.has_unique = true;
        }
    }
}

/// Gives each foreign-key scalar the type of the column it references and notes the change in its comment when it differs.
pub(super) fn align_fk_types(models: &mut [Model], rels: &[Rel]) {
    // FK scalars take the referenced column type, which Prisma requires.
    for rel in rels {
        for (i, &field) in rel.fields.iter().enumerate() {
            let pty = models[rel.parent].scalars[rel.refs[i]].ty.clone();
            let cs = &mut models[rel.child].scalars[field];
            if cs.ty.base != pty.base {
                let was = if cs.column.is_empty() {
                    "?"
                } else {
                    &cs.column
                };
                cs.comment = cardinal_i18n::tr!("interop.prisma_adjusted_type", was = was);
                cs.ty = PType {
                    serial: false,
                    ..pty
                };
            }
        }
    }
}

/// Chooses relation names and the field names on both sides.
///
/// A relation is named only when it is ambiguous (self-reference or several relations between the same two models).
pub(super) fn name_relations(models: &[Model], rels: &mut [Rel]) {
    let mut pair_count: HashMap<(usize, usize), usize> = HashMap::new();
    for rel in rels.iter() {
        let pair = (rel.child.min(rel.parent), rel.child.max(rel.parent));
        *pair_count.entry(pair).or_default() += 1;
    }
    let mut rel_namer = Namer::default();
    let mut field_namers: Vec<Namer> = models
        .iter()
        .map(|model| {
            let mut namer = Namer::folding();
            for scalar in &model.scalars {
                namer.reserve(&scalar.name);
            }
            namer
        })
        .collect();
    for rel in rels.iter_mut() {
        let pair = (rel.child.min(rel.parent), rel.child.max(rel.parent));
        let ambiguous = rel.child == rel.parent || pair_count[&pair] > 1;
        let cols: String = rel
            .fields
            .iter()
            .map(|&f| pascal(&models[rel.child].scalars[f].column))
            .collect();
        if ambiguous {
            let base = models[rel.child]
                .table
                .constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .find_map(|constraint| {
                    let fields: Vec<usize> = constraint
                        .fields
                        .iter()
                        .filter_map(|&i| models[rel.child].of_field.get(i).copied().flatten())
                        .collect();
                    (fields == rel.fields && !constraint.name.trim().is_empty())
                        .then(|| constraint.name.trim().to_string())
                });
            let base = base.unwrap_or_else(|| format!("{}_{}", models[rel.child].name, cols));
            rel.name = Some(rel_namer.unique(&base));
        }
        let pname = &models[rel.parent].name;
        let cname = &models[rel.child].name;
        let stem = match (rel.fields.as_slice(), rel.refs.as_slice()) {
            ([field], [reference]) => relation_stem(
                &models[rel.child].scalars[*field].name,
                &models[rel.parent].scalars[*reference].name,
            ),
            _ => None,
        };
        let child_base = match stem {
            Some(stem) => lcfirst(stem),
            None if ambiguous => format!("{}{cols}", lcfirst(pname)),
            None => lcfirst(pname),
        };
        rel.child_field = field_namers[rel.child].unique(&child_base);
        let many = if rel.one_to_one {
            cname.clone()
        } else {
            plural(cname)
        };
        let parent_base = if ambiguous {
            format!("{}{many}", rel.child_field)
        } else {
            lcfirst(&many)
        };
        rel.parent_field = field_namers[rel.parent].unique(&parent_base);
    }
}

/// Downgrades cascading actions to `NoAction` where SQL Server would reject them.
///
/// Runs once for `onDelete` and once for `onUpdate`. An action is dropped when it closes a cycle or reaches a table
/// through two cascade paths. Relations are visited in order, so earlier ones win.
pub(super) fn limit_sqlserver_cascades(rels: &mut [Rel]) {
    let effective = |a: Option<&'static str>, default: &'static str| a.unwrap_or(default);
    for pass in 0..2 {
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for rel in rels.iter_mut() {
            let (cur, default) = if pass == 0 {
                (
                    rel.on_delete,
                    if rel.optional { "SetNull" } else { "NoAction" },
                )
            } else {
                (rel.on_update, "Cascade")
            };
            let act = effective(cur, default);
            if matches!(act, "NoAction" | "Restrict") {
                continue;
            }
            let reach = |from: usize, edges: &[(usize, usize)]| {
                let mut seen = HashSet::from([from]);
                let mut stack = vec![from];
                while let Some(node) = stack.pop() {
                    for &(source, target) in edges {
                        if source == node && seen.insert(target) {
                            stack.push(target);
                        }
                    }
                }
                seen
            };
            let rev: Vec<(usize, usize)> = edges.iter().map(|&(a, b)| (b, a)).collect();
            let anc_p = reach(rel.parent, &rev);
            let anc_c = reach(rel.child, &rev);
            if rel.child == rel.parent || anc_p.contains(&rel.child) || !anc_p.is_disjoint(&anc_c) {
                if pass == 0 {
                    rel.on_delete = Some("NoAction");
                } else {
                    rel.on_update = Some("NoAction");
                }
            } else {
                edges.push((rel.parent, rel.child));
            }
        }
    }
}
