//! Logical rules: table and field structure, foreign key consistency, duplicate and non-portable names, and cycles of mandatory foreign keys.
//!
//! Foreign keys are checked by comparing the normalized type names of each referencing field with its referenced field (`INTEGER` equals `INT4`, `VARCHAR2` equals `VARCHAR`, spaces ignored). A field is considered NOT NULL when it is part of the primary key or its complement text contains `NOT NULL`.

use super::helpers::*;
use super::*;

fn columns(t: &Table) -> impl Iterator<Item = (usize, &Field)> {
    t.fields.iter().enumerate().filter(|(_, f)| !f.separator)
}

/// The field indexes of the primary key: fields flagged as key plus the fields of any primary key constraint. Out-of-range indexes are dropped.
pub fn primary_key(t: &Table) -> BTreeSet<usize> {
    let mut s: BTreeSet<usize> = columns(t)
        .filter(|(_, f)| f.primary_key)
        .map(|(i, _)| i)
        .collect();
    for c in t
        .constraints
        .iter()
        .filter(|c| c.kind == ConstraintKind::PrimaryKey)
    {
        s.extend(c.fields.iter().copied().filter(|&i| i < t.fields.len()));
    }
    s
}

fn not_null(f: &Field) -> bool {
    f.primary_key
        || f.complement
            .to_uppercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .any(|w| w == ["NOT", "NULL"])
}

fn norm_type(t: &str) -> String {
    let u: String = t
        .to_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let u = u
        .replace("CHARACTER VARYING", "VARCHAR")
        .replace("VARCHAR2", "VARCHAR");
    let u: String = u.chars().filter(|c| !c.is_whitespace()).collect();
    let (base, rest) = match u.find('(') {
        Some(i) => (&u[..i], &u[i..]),
        None => (u.as_str(), ""),
    };
    let base = match base {
        "INTEGER" | "INT4" => "INT",
        "INT8" => "BIGINT",
        "INT2" => "SMALLINT",
        "BOOL" => "BOOLEAN",
        "DEC" => "DECIMAL",
        "CHARACTER" => "CHAR",
        b => b,
    };
    format!("{base}{rest}")
}

fn field_name(t: &Table, i: usize) -> String {
    t.fields
        .get(i)
        .map_or_else(|| format!("#{i}"), |f| quoted(&f.name))
}

/// Runs every logical rule over `cx.d`.
pub(super) fn logical(cx: &mut Ctx) {
    let d = cx.d;
    let tables: Vec<(&Element, &Table)> = d
        .elements
        .iter()
        .filter_map(|e| e.table().map(|t| (e, t)))
        .collect();
    for &(e, t) in &tables {
        let name = quoted(&e.text);
        let blank = e.text.trim().is_empty();
        let reserved = !blank && text::is_reserved(&e.text);
        if blank {
            cx.push(
                RuleId::EmptyName,
                vec![e.id],
                tr!("analysis.findings.empty_name_table").into(),
            );
        }
        if reserved {
            cx.push(
                RuleId::ReservedWord,
                vec![e.id],
                tr!("analysis.findings.reserved_table", name = name),
            );
        }
        if !blank && !reserved && !text::is_portable(&e.text) {
            cx.push(
                RuleId::NonPortableName,
                vec![e.id],
                tr!("analysis.findings.non_portable_table", name = name),
            );
        }
        if columns(t).next().is_none() {
            cx.push_fix(
                RuleId::TableWithoutFields,
                vec![e.id],
                tr!("analysis.findings.table_no_fields", name = name),
                Some(Fix::AddField),
            );
            continue;
        }
        if primary_key(t).is_empty() {
            cx.push_fix(
                RuleId::TableWithoutPrimaryKey,
                vec![e.id],
                tr!("analysis.findings.table_no_pk", name = name),
                Some(Fix::AddPrimaryKey),
            );
        }
        let mut unnamed = 0;
        for (fi, f) in columns(t) {
            let fname = quoted(&f.name);
            let blank = f.name.trim().is_empty();
            let reserved = !blank && text::is_reserved(&f.name);
            if blank {
                unnamed += 1;
            }
            if reserved {
                cx.push(
                    RuleId::ReservedWord,
                    vec![e.id],
                    tr!(
                        "analysis.findings.reserved_field",
                        field = fname,
                        table = name
                    ),
                );
            }
            if !blank && !reserved && !text::is_portable(&f.name) {
                cx.push(
                    RuleId::NonPortableName,
                    vec![e.id],
                    tr!(
                        "analysis.findings.non_portable_field",
                        field = fname,
                        table = name
                    ),
                );
            }
            if f.data_type.trim().is_empty() {
                cx.push_fix(
                    RuleId::FieldWithoutType,
                    vec![e.id],
                    tr!(
                        "analysis.findings.field_no_type",
                        field = fname,
                        table = name
                    ),
                    Some(Fix::SetFieldType { field: fi }),
                );
            }
        }
        if unnamed > 0 {
            cx.push(
                RuleId::EmptyName,
                vec![e.id],
                tr!(
                    "analysis.findings.unnamed_fields",
                    table = name,
                    count = unnamed
                ),
            );
        }
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, f) in columns(t) {
            let k = text::key(&f.name);
            if !k.is_empty() {
                groups.entry(k).or_default().push(i);
            }
        }
        for g in groups.values().filter(|g| g.len() > 1) {
            cx.push(
                RuleId::DuplicateFieldName,
                vec![e.id],
                tr!(
                    "analysis.findings.duplicate_fields",
                    table = name,
                    count = g.len(),
                    name = field_name(t, g[0])
                ),
            );
        }
        foreign_keys(cx, e, t);
    }
    for g in duplicates(tables.iter().map(|(e, _)| (e.id, e.text.as_str()))) {
        cx.push(
            RuleId::DuplicateTableName,
            g.clone(),
            tr!("analysis.findings.duplicate_tables", names = names(d, &g)),
        );
    }
    if cx.on(RuleId::NotNullForeignKeyCycle) {
        fk_cycles(cx, &tables);
    }
}

fn foreign_keys(cx: &mut Ctx, e: &Element, t: &Table) {
    let d = cx.d;
    let name = quoted(&e.text);
    let indexed = d
        .extra
        .get(cardinal_core::extra::INDEX_FOREIGN_KEYS)
        .is_some_and(|v| v == "true");
    for c in t
        .constraints
        .iter()
        .filter(|c| c.kind == ConstraintKind::ForeignKey)
    {
        let local = join_pt(
            &c.fields
                .iter()
                .map(|&i| field_name(t, i))
                .collect::<Vec<_>>(),
        );
        if !indexed && !t.key_leads_with(&c.fields) {
            cx.push_fix(
                RuleId::ForeignKeyWithoutIndex,
                vec![e.id],
                tr!("analysis.findings.fk_no_index", fk = local, table = name),
                Some(Fix::IndexForeignKeys),
            );
        }
        let Some((re, rt)) = c
            .references
            .and_then(|r| d.get(r))
            .and_then(|re| re.table().map(|rt| (re, rt)))
        else {
            cx.push(
                RuleId::ForeignKeyMismatch,
                vec![e.id],
                tr!(
                    "analysis.findings.fk_missing_table",
                    fk = local,
                    table = name
                ),
            );
            continue;
        };
        let mut els = vec![e.id, re.id];
        if let Some(l) = c.line {
            els.push(l);
        }
        let rname = quoted(&re.text);
        if c.fields.iter().any(|&i| i >= t.fields.len())
            || c.referenced_fields.iter().any(|&i| i >= rt.fields.len())
        {
            cx.push(
                RuleId::ForeignKeyMismatch,
                els,
                tr!(
                    "analysis.findings.fk_missing_fields",
                    fk = local,
                    table = name
                ),
            );
            continue;
        }
        if c.fields.len() != c.referenced_fields.len() {
            cx.push(
                RuleId::ForeignKeyMismatch,
                els,
                tr!(
                    "analysis.findings.fk_count_mismatch",
                    fk = local,
                    table = name,
                    count = c.fields.len(),
                    referenced_count = c.referenced_fields.len(),
                    referenced = rname
                ),
            );
            continue;
        }
        let pk = primary_key(rt);
        let refd: BTreeSet<usize> = c.referenced_fields.iter().copied().collect();
        let is_unique = rt.constraints.iter().any(|u| {
            u.kind == ConstraintKind::Unique
                && u.fields.iter().copied().collect::<BTreeSet<_>>() == refd
        });
        if refd != pk && !is_unique {
            let msg = if pk.is_empty() {
                tr!(
                    "analysis.findings.fk_no_pk",
                    fk = local,
                    table = name,
                    referenced = rname
                )
            } else {
                tr!(
                    "analysis.findings.fk_not_key",
                    fk = local,
                    table = name,
                    count = c.fields.len(),
                    referenced = rname,
                    pk_count = pk.len()
                )
            };
            cx.push(RuleId::ForeignKeyMismatch, els.clone(), msg);
            continue;
        }
        for (&a, &b) in c.fields.iter().zip(&c.referenced_fields) {
            let (fa, fb) = (&t.fields[a], &rt.fields[b]);
            if fa.data_type.trim().is_empty() || fb.data_type.trim().is_empty() {
                continue;
            }
            if norm_type(&fa.data_type) != norm_type(&fb.data_type) {
                cx.push(
                    RuleId::ForeignKeyMismatch,
                    els.clone(),
                    tr!(
                        "analysis.findings.fk_type_mismatch",
                        field = quoted(&fa.name),
                        table = name,
                        field_type = fa.data_type.trim(),
                        referenced = rname,
                        referenced_field = quoted(&fb.name),
                        referenced_type = fb.data_type.trim()
                    ),
                );
            }
        }
    }
}

fn fk_cycles(cx: &mut Ctx, tables: &[(&Element, &Table)]) {
    let ids: Vec<ElementId> = tables.iter().map(|(e, _)| e.id).collect();
    let idx = |id: ElementId| ids.iter().position(|x| *x == id);
    let n = ids.len();
    let mut adj = vec![BTreeSet::new(); n];
    for (i, (_, t)) in tables.iter().enumerate() {
        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let all_nn = !c.fields.is_empty()
                && c.fields
                    .iter()
                    .all(|&f| t.fields.get(f).is_some_and(not_null));
            if let (true, Some(j)) = (all_nn, c.references.and_then(idx)) {
                adj[i].insert(j);
            }
        }
    }
    let reach: Vec<BTreeSet<usize>> = (0..n)
        .map(|s| {
            let mut seen = BTreeSet::new();
            let mut stack: Vec<usize> = adj[s].iter().copied().collect();
            while let Some(x) = stack.pop() {
                if seen.insert(x) {
                    stack.extend(adj[x].iter().copied());
                }
            }
            seen
        })
        .collect();
    let mut done = BTreeSet::new();
    for s in 0..n {
        if done.contains(&s) || !reach[s].contains(&s) {
            continue;
        }
        let comp: Vec<usize> = (0..n)
            .filter(|&j| reach[s].contains(&j) && reach[j].contains(&s))
            .collect();
        done.extend(comp.iter().copied());
        let els: Vec<ElementId> = comp.iter().map(|&j| ids[j]).collect();
        let msg = if comp.len() == 1 {
            tr!("analysis.findings.cycle_self", table = names(cx.d, &els))
        } else {
            tr!("analysis.findings.cycle", tables = names(cx.d, &els))
        };
        cx.push(RuleId::NotNullForeignKeyCycle, els, msg);
    }
}
