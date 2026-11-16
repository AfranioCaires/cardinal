//! Logical rules: table and field structure, foreign key consistency, duplicate and non-portable names, and cycles of mandatory foreign keys.
//!
//! Foreign key columns must have the types `cardinal_sql` accepts as compatible (`INTEGER` matches `INT4` and `SERIAL`), and a field counts as NOT NULL as [`cardinal_core::Field::not_null`] decides.

use super::helpers::*;
use super::*;

fn field_name(table: &Table, i: usize) -> String {
    table
        .fields
        .get(i)
        .map_or_else(|| format!("#{i}"), |f| quoted(&f.name))
}

/// Runs every logical rule over `cx.d`.
pub(super) fn logical(cx: &mut Ctx) {
    let diagram = cx.diagram;
    let tables: Vec<(&Element, &Table)> = diagram
        .elements
        .iter()
        .filter_map(|e| e.table().map(|t| (e, t)))
        .collect();
    for &(element, table) in &tables {
        let name = quoted(&element.text);
        let blank = element.text.trim().is_empty();
        let reserved = !blank && text::is_reserved(&element.text);
        if blank {
            cx.push(
                RuleId::EmptyName,
                vec![element.id],
                tr!("analysis.findings.empty_name_table").into(),
            );
        }
        if reserved {
            cx.push(
                RuleId::ReservedWord,
                vec![element.id],
                tr!("analysis.findings.reserved_table", name = name),
            );
        }
        if !blank && !reserved && !text::is_portable(&element.text) {
            cx.push(
                RuleId::NonPortableName,
                vec![element.id],
                tr!("analysis.findings.non_portable_table", name = name),
            );
        }
        if cardinal_sql::checks::has_no_columns(table) {
            cx.push_fix(
                RuleId::TableWithoutFields,
                vec![element.id],
                tr!("analysis.findings.table_no_fields", name = name),
                Some(Fix::AddField),
            );
            continue;
        }
        if table.primary_key().is_empty() {
            cx.push_fix(
                RuleId::TableWithoutPrimaryKey,
                vec![element.id],
                tr!("analysis.findings.table_no_pk", name = name),
                Some(Fix::AddPrimaryKey),
            );
        }
        let mut unnamed = 0;
        for (fi, field) in table.columns() {
            let fname = quoted(&field.name);
            let blank = field.name.trim().is_empty();
            let reserved = !blank && text::is_reserved(&field.name);
            if blank {
                unnamed += 1;
            }
            if reserved {
                cx.push(
                    RuleId::ReservedWord,
                    vec![element.id],
                    tr!(
                        "analysis.findings.reserved_field",
                        field = fname,
                        table = name
                    ),
                );
            }
            if !blank && !reserved && !text::is_portable(&field.name) {
                cx.push(
                    RuleId::NonPortableName,
                    vec![element.id],
                    tr!(
                        "analysis.findings.non_portable_field",
                        field = fname,
                        table = name
                    ),
                );
            }
            if cardinal_sql::checks::untyped(field) {
                cx.push_fix(
                    RuleId::FieldWithoutType,
                    vec![element.id],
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
                vec![element.id],
                tr!(
                    "analysis.findings.unnamed_fields",
                    table = name,
                    count = unnamed
                ),
            );
        }
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, field) in table.columns() {
            let text = text::key(&field.name);
            if !text.is_empty() {
                groups.entry(text).or_default().push(i);
            }
        }
        for group in groups.values().filter(|g| g.len() > 1) {
            cx.push(
                RuleId::DuplicateFieldName,
                vec![element.id],
                tr!(
                    "analysis.findings.duplicate_fields",
                    table = name,
                    count = group.len(),
                    name = field_name(table, group[0])
                ),
            );
        }
        foreign_keys(cx, element, table);
    }
    for group in duplicates(tables.iter().map(|(e, _)| (e.id, e.text.as_str()))) {
        cx.push(
            RuleId::DuplicateTableName,
            group.clone(),
            tr!(
                "analysis.findings.duplicate_tables",
                names = names(diagram, &group)
            ),
        );
    }
    if cx.on(RuleId::NotNullForeignKeyCycle) {
        fk_cycles(cx, &tables);
    }
}

fn foreign_keys(cx: &mut Ctx, element: &Element, table: &Table) {
    let diagram = cx.diagram;
    let name = quoted(&element.text);
    let indexed = cardinal_core::extra::indexes_foreign_keys(&diagram.extra);
    for constraint in table
        .constraints
        .iter()
        .filter(|c| c.kind == ConstraintKind::ForeignKey)
    {
        let local = join_pt(
            &constraint
                .fields
                .iter()
                .map(|&i| field_name(table, i))
                .collect::<Vec<_>>(),
        );
        if !indexed && !table.key_leads_with(&constraint.fields) {
            cx.push_fix(
                RuleId::ForeignKeyWithoutIndex,
                vec![element.id],
                tr!("analysis.findings.fk_no_index", fk = local, table = name),
                Some(Fix::IndexForeignKeys),
            );
        }
        let Some((re, rt)) = cardinal_sql::checks::fk_target(diagram, constraint) else {
            cx.push(
                RuleId::ForeignKeyMismatch,
                vec![element.id],
                tr!(
                    "analysis.findings.fk_missing_table",
                    fk = local,
                    table = name
                ),
            );
            continue;
        };
        let mut els = vec![element.id, re.id];
        if let Some(element_id) = constraint.line {
            els.push(element_id);
        }
        let rname = quoted(&re.text);
        if constraint.fields.iter().any(|&i| i >= table.fields.len())
            || constraint
                .referenced_fields
                .iter()
                .any(|&i| i >= rt.fields.len())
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
        if constraint.fields.len() != constraint.referenced_fields.len() {
            cx.push(
                RuleId::ForeignKeyMismatch,
                els,
                tr!(
                    "analysis.findings.fk_count_mismatch",
                    fk = local,
                    table = name,
                    count = constraint.fields.len(),
                    referenced_count = constraint.referenced_fields.len(),
                    referenced = rname
                ),
            );
            continue;
        }
        let pk = rt.primary_key();
        let refd: BTreeSet<usize> = constraint.referenced_fields.iter().copied().collect();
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
                    count = constraint.fields.len(),
                    referenced = rname,
                    pk_count = pk.len()
                )
            };
            cx.push(RuleId::ForeignKeyMismatch, els.clone(), msg);
            continue;
        }
        let typed = |f: &cardinal_core::Field| !cardinal_sql::checks::untyped(f);
        for (fa, fb) in cardinal_sql::checks::fk_type_mismatches(table, rt, constraint)
            .filter(|(fa, fb)| typed(fa) && typed(fb))
        {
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

fn fk_cycles(cx: &mut Ctx, tables: &[(&Element, &Table)]) {
    let ids: Vec<ElementId> = tables.iter().map(|(e, _)| e.id).collect();
    let idx = |id: ElementId| ids.iter().position(|x| *x == id);
    let count = ids.len();
    let mut adj = vec![BTreeSet::new(); count];
    for (i, (_, table)) in tables.iter().enumerate() {
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let all_nn = !constraint.fields.is_empty()
                && constraint
                    .fields
                    .iter()
                    .all(|&f| table.fields.get(f).is_some_and(|f| f.not_null()));
            if let (true, Some(j)) = (all_nn, constraint.references.and_then(idx)) {
                adj[i].insert(j);
            }
        }
    }
    let reach: Vec<BTreeSet<usize>> = (0..count)
        .map(|start| {
            let mut seen = BTreeSet::new();
            let mut stack: Vec<usize> = adj[start].iter().copied().collect();
            while let Some(x) = stack.pop() {
                if seen.insert(x) {
                    stack.extend(adj[x].iter().copied());
                }
            }
            seen
        })
        .collect();
    let mut done = BTreeSet::new();
    for i in 0..count {
        if done.contains(&i) || !reach[i].contains(&i) {
            continue;
        }
        let comp: Vec<usize> = (0..count)
            .filter(|&j| reach[i].contains(&j) && reach[j].contains(&i))
            .collect();
        done.extend(comp.iter().copied());
        let els: Vec<ElementId> = comp.iter().map(|&j| ids[j]).collect();
        let msg = if comp.len() == 1 {
            tr!(
                "analysis.findings.cycle_self",
                table = names(cx.diagram, &els)
            )
        } else {
            tr!("analysis.findings.cycle", tables = names(cx.diagram, &els))
        };
        cx.push(RuleId::NotNullForeignKeyCycle, els, msg);
    }
}
