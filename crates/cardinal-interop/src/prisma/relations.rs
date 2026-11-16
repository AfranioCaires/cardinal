//! Turns logical foreign keys into Prisma relations and applies Prisma's constraints on them.

use std::collections::{HashMap, HashSet};

use cardinal_core::*;

use super::naming::{lcfirst, pascal, plural};
use super::schema::{Model, Rel};
use super::types::PType;
use super::PrismaProvider;
use crate::graph;
use crate::util::Namer;

/// Maps a referential action to Prisma's spelling. `RESTRICT` becomes `NoAction` on SQL Server, which has no `Restrict`.
fn action(s: &str, prisma_provider: PrismaProvider) -> Option<&'static str> {
    let text = match s.trim().to_uppercase().as_str() {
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
        for c in model
            .table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(&pi) = c.references.and_then(|r| index_of.get(&r)) else {
                continue;
            };
            if c.fields.is_empty() || c.fields.len() != c.referenced_fields.len() {
                continue;
            }
            let fields: Option<Vec<usize>> = c
                .fields
                .iter()
                .map(|&i| model.of_field.get(i).copied().flatten())
                .collect();
            let refs: Option<Vec<usize>> = c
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
                let mut v: Vec<usize> = graph::pk_fields(model.table)
                    .into_iter()
                    .filter_map(|i| model.of_field.get(i).copied().flatten())
                    .collect();
                v.sort_unstable();
                v
            };
            let unique_sets: Vec<Vec<usize>> = model
                .table
                .constraints
                .iter()
                .filter(|x| x.kind == ConstraintKind::Unique)
                .map(|x| {
                    let mut v: Vec<usize> = x
                        .fields
                        .iter()
                        .filter_map(|&i| model.of_field.get(i).copied().flatten())
                        .collect();
                    v.sort_unstable();
                    v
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
            let mut on_delete = action(&c.on_delete, provider);
            if on_delete == Some("SetNull") && !optional {
                on_delete = None;
            }
            let mut on_update = action(&c.on_update, provider);
            if on_update == Some("SetNull") && !optional {
                on_update = None;
            }
            let map = (!c.name.trim().is_empty() && provider != PrismaProvider::Sqlite)
                .then(|| c.name.trim().to_string());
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
    for r in rels {
        let mut want = r.refs.clone();
        want.sort_unstable();
        let model = &models[r.parent];
        let pk: Vec<usize> = {
            let mut v: Vec<usize> = graph::pk_fields(model.table)
                .into_iter()
                .filter_map(|i| model.of_field.get(i).copied().flatten())
                .collect();
            v.sort_unstable();
            v
        };
        let has = pk == want
            || (want.len() == 1
                && model.scalars[want[0]]
                    .attrs
                    .iter()
                    .any(|a| a.starts_with("@unique") || a.starts_with("@id")))
            || model.block.iter().any(|b| {
                let names: Vec<&str> = want
                    .iter()
                    .map(|&i| model.scalars[i].name.as_str())
                    .collect();
                b.starts_with(&format!("@@unique([{}]", names.join(", ")))
            });
        if !has {
            let names: Vec<String> = r
                .refs
                .iter()
                .map(|&i| model.scalars[i].name.clone())
                .collect();
            let line = if names.len() == 1 {
                None
            } else {
                Some(format!("@@unique([{}])", names.join(", ")))
            };
            let pm = &mut models[r.parent];
            match line {
                Some(l) => {
                    if !pm.block.contains(&l) {
                        pm.block.push(l);
                    }
                }
                None => pm.scalars[r.refs[0]].attrs.push("@unique".into()),
            }
            pm.has_unique = true;
        }
    }
}

/// Gives each foreign-key scalar the type of the column it references and notes the change in its comment when it differs.
pub(super) fn align_fk_types(models: &mut [Model], rels: &[Rel]) {
    // FK scalars take the referenced column type, which Prisma requires.
    for r in rels {
        for (k, &f) in r.fields.iter().enumerate() {
            let pty = models[r.parent].scalars[r.refs[k]].ty.clone();
            let cs = &mut models[r.child].scalars[f];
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
    for r in rels.iter() {
        let k = (r.child.min(r.parent), r.child.max(r.parent));
        *pair_count.entry(k).or_default() += 1;
    }
    let mut rel_namer = Namer::default();
    let mut field_namers: Vec<Namer> = models
        .iter()
        .map(|m| {
            let mut namer = Namer::folding();
            for s in &m.scalars {
                namer.reserve(&s.name);
            }
            namer
        })
        .collect();
    for r in rels.iter_mut() {
        let k = (r.child.min(r.parent), r.child.max(r.parent));
        let ambiguous = r.child == r.parent || pair_count[&k] > 1;
        let cols: String = r
            .fields
            .iter()
            .map(|&f| pascal(&models[r.child].scalars[f].column))
            .collect();
        if ambiguous {
            let base = models[r.child]
                .table
                .constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::ForeignKey)
                .find_map(|c| {
                    let f: Vec<usize> = c
                        .fields
                        .iter()
                        .filter_map(|&i| models[r.child].of_field.get(i).copied().flatten())
                        .collect();
                    (f == r.fields && !c.name.trim().is_empty()).then(|| c.name.trim().to_string())
                });
            let base = base.unwrap_or_else(|| format!("{}_{}", models[r.child].name, cols));
            r.name = Some(rel_namer.unique(&base));
        }
        let pname = &models[r.parent].name;
        let cname = &models[r.child].name;
        let child_base = if ambiguous {
            format!("{}{}", lcfirst(pname), cols)
        } else {
            lcfirst(pname)
        };
        r.child_field = field_namers[r.child].unique(&child_base);
        let back = if r.one_to_one {
            lcfirst(cname)
        } else {
            plural(&lcfirst(cname))
        };
        let parent_base = if ambiguous {
            format!("{back}{cols}")
        } else {
            back
        };
        r.parent_field = field_namers[r.parent].unique(&parent_base);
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
        for r in rels.iter_mut() {
            let (cur, default) = if pass == 0 {
                (r.on_delete, if r.optional { "SetNull" } else { "NoAction" })
            } else {
                (r.on_update, "Cascade")
            };
            let act = effective(cur, default);
            if matches!(act, "NoAction" | "Restrict") {
                continue;
            }
            let reach = |from: usize, edges: &[(usize, usize)]| {
                let mut seen = HashSet::from([from]);
                let mut stack = vec![from];
                while let Some(x) = stack.pop() {
                    for &(a, b) in edges {
                        if a == x && seen.insert(b) {
                            stack.push(b);
                        }
                    }
                }
                seen
            };
            let rev: Vec<(usize, usize)> = edges.iter().map(|&(a, b)| (b, a)).collect();
            let anc_p = reach(r.parent, &rev);
            let anc_c = reach(r.child, &rev);
            if r.child == r.parent || anc_p.contains(&r.child) || !anc_p.is_disjoint(&anc_c) {
                if pass == 0 {
                    r.on_delete = Some("NoAction");
                } else {
                    r.on_update = Some("NoAction");
                }
            } else {
                edges.push((r.parent, r.child));
            }
        }
    }
}
