//! Entity Framework Core: one class per table and a `DbContext` with the keys in the fluent API.

use cardinal_i18n::tr;

use super::{
    default_value, pascal, plural, quoted, without_id, Column, DefaultValue, Names, Schema, Table,
};
use crate::types::SqlType;

/// Type names the file uses, which an entity cannot take.
const TAKEN: &[&str] = &[
    "AppDbContext",
    "DbContext",
    "DbSet",
    "ModelBuilder",
    "DeleteBehavior",
    "DateTime",
    "DateTimeOffset",
    "DateOnly",
    "TimeOnly",
    "Guid",
    "List",
    "Set",
];

/// The C# type and whether it is a reference type, which needs an initializer when required.
fn cs_type(column: &Column) -> (&'static str, bool) {
    match &column.kind {
        SqlType::SmallInt => ("short", false),
        SqlType::Integer | SqlType::Serial => ("int", false),
        SqlType::BigInt | SqlType::BigSerial => ("long", false),
        SqlType::Decimal { .. } | SqlType::Money => ("decimal", false),
        SqlType::Real => ("float", false),
        SqlType::Double => ("double", false),
        SqlType::Date => ("DateOnly", false),
        SqlType::Time => ("TimeOnly", false),
        SqlType::Timestamp => ("DateTime", false),
        SqlType::TimestampTz => ("DateTimeOffset", false),
        SqlType::Boolean => ("bool", false),
        SqlType::Uuid => ("Guid", false),
        SqlType::Blob => ("byte[]", true),
        SqlType::Char(_)
        | SqlType::Varchar(_)
        | SqlType::Text
        | SqlType::Unknown(_)
        | SqlType::Missing => ("string", true),
    }
}

/// `e => e.A`, or `e => new { e.A, e.B }` for several columns.
fn lambda(properties: &[String], columns: &[usize]) -> String {
    let parts: Vec<String> = columns
        .iter()
        .filter_map(|&c| properties.get(c))
        .map(|p| format!("e.{p}"))
        .collect();
    match parts.as_slice() {
        [one] => format!("e => {one}"),
        _ => format!("e => new {{ {} }}", parts.join(", ")),
    }
}

fn delete_behavior(action: &str) -> &'static str {
    match action {
        "CASCADE" => "Cascade",
        "SET NULL" => "SetNull",
        "RESTRICT" => "Restrict",
        _ => "NoAction",
    }
}

/// A table EF can relate rows to: it has a key.
fn keyed(table: &Table) -> bool {
    !table.primary_key.is_empty()
}

pub(super) fn generate(schema: &Schema) -> String {
    let mut type_names = Names::reserving(TAKEN);
    let classes: Vec<String> = schema
        .tables
        .iter()
        .map(|t| type_names.unique(&pascal(&t.label)))
        .collect();
    let mut scopes: Vec<Names> = classes
        .iter()
        .map(|class| Names::reserving(&[class]))
        .collect();
    let properties: Vec<Vec<String>> = schema
        .tables
        .iter()
        .zip(&mut scopes)
        .zip(&classes)
        .map(|((table, scope), class)| {
            table
                .columns
                .iter()
                .map(|c| {
                    let mut name = pascal(&c.name);
                    if name == *class {
                        name.push_str("Value");
                    }
                    scope.unique(&name)
                })
                .collect()
        })
        .collect();
    let mut navigations: Vec<Vec<String>> = vec![Vec::new(); schema.tables.len()];
    let mut configured: Vec<Vec<String>> = vec![Vec::new(); schema.tables.len()];
    for (t, table) in schema.tables.iter().enumerate() {
        for key in &table.foreign_keys {
            let (Some(target), Some(class), Some(parent)) = (
                schema.tables.get(key.target),
                classes.get(t),
                classes.get(key.target),
            ) else {
                continue;
            };
            if !keyed(target) || !keyed(table) {
                if let Some(lines) = configured.get_mut(t) {
                    lines.push(format!(
                        "            // {}",
                        tr!(
                            "sql.code.ef_keyless",
                            columns = table.column_names(&key.columns).join(", "),
                            table = parent
                        )
                    ));
                }
                continue;
            }
            let stem = match table.column_names(&key.columns).as_slice() {
                [one] => without_id(one).map(|s| pascal(&s)),
                _ => None,
            };
            let Some(scope) = scopes.get_mut(t) else {
                continue;
            };
            let mut forward = stem.unwrap_or_else(|| parent.clone());
            if scope.0.contains(&forward) {
                forward.push_str("Ref");
            }
            let forward = scope.unique(&forward);
            let single = table.is_key(&key.columns);
            let mut back = if single { class.clone() } else { plural(class) };
            let siblings = table
                .foreign_keys
                .iter()
                .filter(|other| other.target == key.target)
                .count();
            if siblings > 1 {
                back = format!("{back}As{forward}");
            }
            let Some(scope) = scopes.get_mut(key.target) else {
                continue;
            };
            let back = scope.unique(&back);
            let optional = if table.nullable(&key.columns) {
                (format!("{parent}?"), "")
            } else {
                (parent.clone(), " = null!;")
            };
            if let Some(lines) = navigations.get_mut(t) {
                lines.push(format!(
                    "    public {} {forward} {{ get; set; }}{}",
                    optional.0, optional.1
                ));
            }
            if let Some(lines) = navigations.get_mut(key.target) {
                lines.push(if single {
                    format!("    public {class}? {back} {{ get; set; }}")
                } else {
                    format!("    public List<{class}> {back} {{ get; set; }} = [];")
                });
            }
            let empty = Vec::new();
            let own = properties.get(t).unwrap_or(&empty);
            let theirs = properties.get(key.target).unwrap_or(&empty);
            let mut text = format!("            entity.HasOne(e => e.{forward})\n");
            if single {
                text.push_str(&format!(
                    "                .WithOne(e => e.{back})\n                .HasForeignKey<{class}>({})\n",
                    lambda(own, &key.columns)
                ));
            } else {
                text.push_str(&format!(
                    "                .WithMany(e => e.{back})\n                .HasForeignKey({})\n",
                    lambda(own, &key.columns)
                ));
            }
            if key.target_columns != target.primary_key {
                let principal = if single {
                    format!("HasPrincipalKey<{parent}>")
                } else {
                    "HasPrincipalKey".into()
                };
                text.push_str(&format!(
                    "                .{principal}({})\n",
                    lambda(theirs, &key.target_columns)
                ));
            }
            text.push_str(&format!(
                "                .OnDelete(DeleteBehavior.{});",
                delete_behavior(&key.on_delete)
            ));
            if let Some(lines) = configured.get_mut(t) {
                lines.push(text);
            }
        }
    }
    let mut out = format!(
        "// {}\nusing Microsoft.EntityFrameworkCore;\n\nnamespace Models;\n",
        schema.header()
    );
    let mut sets = String::new();
    let mut fluent = String::new();
    let mut set_names = Names::reserving(TAKEN);
    for (t, (table, class)) in schema.tables.iter().zip(&classes).enumerate() {
        let empty = Vec::new();
        let own = properties.get(t).unwrap_or(&empty);
        out.push('\n');
        if !table.doc.is_empty() {
            out.push_str(&format!("// {}\n", table.doc));
        }
        out.push_str(&format!("public class {class}\n{{\n"));
        for (column, name) in table.columns.iter().zip(own) {
            let (cs, reference) = cs_type(column);
            let (mark, initial) = match (column.not_null, reference) {
                (false, _) => ("?", ""),
                (true, true) => ("", " = null!;"),
                (true, false) => ("", ""),
            };
            if matches!(column.kind, SqlType::Unknown(_)) {
                out.push_str(&format!(
                    "    // {}\n",
                    tr!("sql.code.original_type", ty = column.raw_type)
                ));
            }
            out.push_str(&format!(
                "    public {cs}{mark} {name} {{ get; set; }}{initial}\n"
            ));
        }
        if let Some(lines) = navigations.get(t).filter(|l| !l.is_empty()) {
            out.push('\n');
            for line in lines {
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push_str("}\n");

        let set = set_names.unique(&plural(class));
        sets.push_str(&format!(
            "    public DbSet<{class}> {set} => Set<{class}>();\n"
        ));
        fluent.push_str(&format!(
            "        modelBuilder.Entity<{class}>(entity =>\n        {{\n"
        ));
        match &schema.namespace {
            Some(namespace) => fluent.push_str(&format!(
                "            entity.ToTable({}, {});\n",
                quoted(&table.name),
                quoted(namespace)
            )),
            None => fluent.push_str(&format!(
                "            entity.ToTable({});\n",
                quoted(&table.name)
            )),
        }
        if keyed(table) {
            fluent.push_str(&format!(
                "            entity.HasKey({});\n",
                lambda(own, &table.primary_key)
            ));
        } else {
            fluent.push_str("            entity.HasNoKey();\n");
        }
        for (c, (column, name)) in table.columns.iter().zip(own).enumerate() {
            let mut calls = format!(".HasColumnName({})", quoted(&column.name));
            match &column.kind {
                SqlType::Char(n) => calls.push_str(&format!(
                    ".HasMaxLength({}).IsFixedLength()",
                    n.unwrap_or(1)
                )),
                SqlType::Varchar(Some(n)) => calls.push_str(&format!(".HasMaxLength({n})")),
                SqlType::Decimal {
                    precision: Some(p),
                    scale,
                } => calls.push_str(&format!(".HasPrecision({p}, {})", scale.unwrap_or(0))),
                SqlType::Money => calls.push_str(".HasPrecision(19, 4)"),
                _ => {}
            }
            if table.primary_key == [c] && !column.kind.is_auto() {
                calls.push_str(".ValueGeneratedNever()");
            }
            match default_value(column) {
                Some(DefaultValue::Number(n)) => {
                    calls.push_str(&format!(".HasDefaultValueSql({})", quoted(&n)))
                }
                Some(DefaultValue::Text(s)) => {
                    let literal = format!("'{}'", s.replace('\'', "''"));
                    calls.push_str(&format!(".HasDefaultValueSql({})", quoted(&literal)))
                }
                Some(DefaultValue::Bool(b)) => calls.push_str(&format!(".HasDefaultValue({b})")),
                Some(DefaultValue::Now) => {
                    calls.push_str(".HasDefaultValueSql(\"CURRENT_TIMESTAMP\")")
                }
                Some(DefaultValue::Expression(e)) => {
                    calls.push_str(&format!(".HasDefaultValueSql({})", quoted(&e)))
                }
                None => {}
            }
            fluent.push_str(&format!(
                "            entity.Property(e => e.{name}){calls};\n"
            ));
        }
        if keyed(table) {
            for (c, column) in table.columns.iter().enumerate() {
                if column.unique {
                    fluent.push_str(&format!(
                        "            entity.HasIndex({}).IsUnique();\n",
                        lambda(own, &[c])
                    ));
                }
            }
            for unique in &table.uniques {
                fluent.push_str(&format!(
                    "            entity.HasIndex({}).IsUnique();\n",
                    lambda(own, &unique.columns)
                ));
            }
        }
        for line in configured.get(t).into_iter().flatten() {
            fluent.push_str(line);
            fluent.push('\n');
        }
        fluent.push_str("        });\n");
    }
    out.push_str(&format!(
        "\npublic class AppDbContext(DbContextOptions<AppDbContext> options) : DbContext(options)\n{{\n{sets}\n    protected override void OnModelCreating(ModelBuilder modelBuilder)\n    {{\n{fluent}    }}\n}}\n"
    ));
    out
}
