//! Sample rows as `INSERT` statements that respect keys and foreign keys, the same for the same seed.

use std::collections::HashSet;

use cardinal_core::model::Diagram;
use cardinal_i18n::tr;

use super::{words, CodeOptions, Column, Order, Schema, Table};
use crate::render::Ctx;
use crate::types::SqlType;
use crate::{Dialect, Options};

/// Tries for one row before the table is taken to have no key combination left.
const ATTEMPTS: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Value {
    Null,
    Integer(i64),
    /// An exact or floating number, already spelled.
    Number(String),
    Boolean(bool),
    Text(String),
    Date(String),
    Time(String),
    Timestamp(String),
    TimestampZone(String),
    /// Hexadecimal digits.
    Bytes(String),
    Uuid(String),
}

/// SplitMix64 (<https://prng.di.unimi.it/splitmix64.c>).
struct Random(u64);

impl Random {
    fn new(seed: u64, name: &str) -> Random {
        // FNV-1a over the table name, so adding a table leaves the others' rows as they were.
        let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        Random(seed ^ hash)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit.max(1)
    }

    fn between(&mut self, low: i64, high: i64) -> i64 {
        low + self.below((high - low + 1).unsigned_abs()) as i64
    }

    fn pick<'a>(&mut self, list: &[&'a str]) -> &'a str {
        list.get(self.below(list.len() as u64) as usize)
            .copied()
            .unwrap_or_default()
    }
}

const FIRST: &[&str] = &[
    "Ana", "Bruno", "Carla", "Diego", "Elena", "Felipe", "Giulia", "Hugo", "Iris", "João", "Lara",
    "Marco", "Nina", "Oscar", "Paula", "Rafael", "Sofia", "Tiago",
];
const LAST: &[&str] = &[
    "Almeida", "Bianchi", "Costa", "Duarte", "Ferreira", "García", "Lima", "Moreno", "Nunes",
    "Oliveira", "Pereira", "Rossi", "Silva", "Souza",
];
const CITIES: &[&str] = &[
    "Lisbon",
    "Porto",
    "São Paulo",
    "Recife",
    "Madrid",
    "Valencia",
    "Milan",
    "Turin",
    "Austin",
    "Toronto",
];
const COUNTRIES: &[&str] = &[
    "Brazil", "Portugal", "Spain", "Italy", "Canada", "Mexico", "Japan", "Kenya",
];
const STREETS: &[&str] = &[
    "Oak Street",
    "Maple Avenue",
    "River Road",
    "Station Lane",
    "Garden Street",
    "Hill Drive",
];
const PRODUCTS: &[&str] = &[
    "Notebook",
    "Desk Lamp",
    "Coffee Mug",
    "Backpack",
    "Headphones",
    "Keyboard",
    "Water Bottle",
    "Office Chair",
    "Monitor",
    "Pencil Set",
];
const CATEGORIES: &[&str] = &[
    "Books",
    "Electronics",
    "Garden",
    "Kitchen",
    "Office",
    "Sports",
    "Toys",
    "Clothing",
];
const DEPARTMENTS: &[&str] = &[
    "Sales",
    "Finance",
    "Support",
    "Engineering",
    "Marketing",
    "Legal",
    "Operations",
    "Design",
];
const COMPANIES: &[&str] = &[
    "Acme",
    "Globex",
    "Initech",
    "Umbrella",
    "Northwind",
    "Contoso",
    "Stark",
    "Wayne",
];
const COLORS: &[&str] = &["red", "blue", "green", "black", "white", "orange", "purple"];
const STATUSES: &[&str] = &["active", "pending", "inactive"];
const WORDS: &[&str] = &[
    "amber", "bright", "cedar", "delta", "ember", "field", "garnet", "harbor", "indigo", "juniper",
    "kestrel", "lumen", "meadow", "nimbus", "orchard", "prairie", "quartz", "ripple",
];

/// Whether the name has a word that starts with one of `stems`.
fn has(parts: &[String], stems: &[&str]) -> bool {
    parts.iter().any(|p| stems.iter().any(|s| p.starts_with(s)))
}

fn text_value(column: &str, table: &str, n: usize, random: &mut Random) -> String {
    let name = words(column);
    let owner = words(table);
    let first = random.pick(FIRST);
    let last = random.pick(LAST);
    let is = |stems: &[&str]| has(&name, stems);
    if is(&["email", "mail"]) {
        let ascii = |t: &str| cardinal_core::convert::sanitize(t).to_ascii_lowercase();
        return format!("{}.{}{}@example.com", ascii(first), ascii(last), n + 1);
    }
    if is(&["phone", "telefone", "telefono", "mobile", "celular"]) {
        return format!("+1-555-{:04}", random.below(10_000));
    }
    if is(&["username", "login", "user"]) {
        return format!("{}{}", first.to_lowercase(), n + 1);
    }
    if is(&["password", "senha", "hash", "token"]) {
        return format!("{:016x}", random.next());
    }
    if is(&["url", "website", "site", "link"]) {
        return format!("https://example.com/{}-{}", random.pick(WORDS), n + 1);
    }
    if is(&["city", "cidade", "ciudad", "citta"]) {
        return random.pick(CITIES).into();
    }
    if is(&["country", "pais", "paese"]) {
        return random.pick(COUNTRIES).into();
    }
    if is(&[
        "address",
        "street",
        "endereco",
        "direccion",
        "indirizzo",
        "rua",
    ]) {
        return format!("{} {}", random.between(1, 999), random.pick(STREETS));
    }
    if is(&["zip", "postal", "cep"]) {
        return format!("{:05}", random.below(100_000));
    }
    if is(&["color", "colour", "cor"]) {
        return random.pick(COLORS).into();
    }
    if is(&["status", "state", "situacao"]) {
        return random.pick(STATUSES).into();
    }
    if is(&["code", "sku", "codigo", "ref"]) {
        return format!("{:03}-{:04}", random.below(1000), n + 1);
    }
    if is(&["company", "empresa"]) {
        return random.pick(COMPANIES).into();
    }
    if name.iter().any(|p| p == "first") {
        return first.into();
    }
    if name.iter().any(|p| p == "last" || p == "surname") {
        return last.into();
    }
    if is(&["name", "nome", "nombre"]) {
        return if has(&owner, &["product", "produto", "producto", "item"]) {
            random.pick(PRODUCTS).into()
        } else if has(&owner, &["categor"]) {
            random.pick(CATEGORIES).into()
        } else if has(&owner, &["depart", "team", "setor"]) {
            random.pick(DEPARTMENTS).into()
        } else if has(&owner, &["compan", "empresa", "supplier", "vendor"]) {
            random.pick(COMPANIES).into()
        } else {
            format!("{first} {last}")
        };
    }
    if is(&["title", "titulo"]) {
        let word = random.pick(WORDS);
        return format!("{} {}", super::capitalize(word), random.pick(WORDS));
    }
    let count = if is(&["description", "descricao", "note", "comment", "bio", "body"]) {
        8
    } else {
        2
    };
    (0..count)
        .map(|_| random.pick(WORDS))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Cuts `text` to `limit` characters, keeping the row number at the end when the value must be unique.
fn fit(text: String, limit: Option<u32>, unique: bool, n: usize) -> String {
    let limit = limit.map_or(usize::MAX, |l| l as usize);
    if !unique {
        return text
            .chars()
            .take(limit)
            .collect::<String>()
            .trim_end()
            .into();
    }
    let number = (n + 1).to_string();
    if text.chars().count() <= limit && text.contains(&number) {
        return text;
    }
    let keep = limit.saturating_sub(number.len());
    let mut out: String = text.chars().take(keep).collect();
    out.push_str(&number);
    let skip = out.chars().count().saturating_sub(limit);
    out.chars().skip(skip).collect()
}

/// The date `days` after 1970-01-01 (<https://howardhinnant.github.io/date_algorithms.html#civil_from_days>).
fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The quoted choices of an `ENUM('a','b')` type.
fn choices(raw: &str) -> Vec<&str> {
    if !raw.to_ascii_uppercase().starts_with("ENUM") {
        return Vec::new();
    }
    raw.split('\'').skip(1).step_by(2).collect()
}

fn value(column: &Column, table: &str, unique: bool, n: usize, random: &mut Random) -> Value {
    let name = words(&column.name);
    let is = |stems: &[&str]| has(&name, stems);
    let whole = |random: &mut Random| {
        if unique {
            return n as i64 + 1;
        }
        if is(&["age", "idade", "edad"]) {
            random.between(18, 80)
        } else if is(&["year", "ano"]) {
            random.between(2000, 2026)
        } else if is(&["quantity", "qty", "quantidade", "cantidad"]) {
            random.between(1, 10)
        } else if is(&["rating", "stars"]) {
            random.between(1, 5)
        } else {
            random.between(1, 100)
        }
    };
    let fraction = |random: &mut Random, scale: u32, whole_digits: u32| {
        let high = if is(&["price", "preco", "precio", "cost"]) {
            500
        } else if is(&["salary", "salario", "total", "amount", "balance", "valor"]) {
            9000
        } else {
            100
        };
        let limit = 10_i64.saturating_pow(whole_digits.min(12)) - 1;
        let units = if unique {
            n as i64 + 1
        } else {
            random.between(1.min(limit), high.min(limit))
        };
        let scale = scale.min(9);
        if scale == 0 {
            return Value::Number(units.to_string());
        }
        let part = random.below(10_u64.pow(scale));
        Value::Number(format!("{units}.{part:0width$}", width = scale as usize))
    };
    // 2024-01-01, or 1960-01-01 for birthdays, in days after 1970-01-01.
    let day = |random: &mut Random| {
        let (from, span) = if is(&["birth", "nascimento", "nacimiento", "dob"]) {
            (-3653, 16_000)
        } else {
            (19_723, 730)
        };
        date(
            from + if unique {
                n as i64
            } else {
                random.below(span) as i64
            },
        )
    };
    let clock = |random: &mut Random| {
        let seconds = if unique {
            n as u64 % 86_400
        } else {
            random.between(8 * 3600, 18 * 3600) as u64
        };
        format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    };
    match &column.kind {
        SqlType::SmallInt
        | SqlType::Integer
        | SqlType::BigInt
        | SqlType::Serial
        | SqlType::BigSerial => Value::Integer(whole(random)),
        SqlType::Decimal { precision, scale } => {
            let scale = scale.unwrap_or(if precision.is_some() { 0 } else { 2 });
            let digits = precision.map_or(12, |p| p.saturating_sub(scale));
            fraction(random, scale, digits)
        }
        SqlType::Money | SqlType::Real | SqlType::Double => fraction(random, 2, 12),
        SqlType::Boolean => Value::Boolean(random.below(2) == 0),
        SqlType::Date => Value::Date(day(random)),
        SqlType::Time => Value::Time(clock(random)),
        SqlType::Timestamp => {
            let date = day(random);
            Value::Timestamp(format!("{date} {}", clock(random)))
        }
        SqlType::TimestampTz => {
            let date = day(random);
            Value::TimestampZone(format!("{date} {}", clock(random)))
        }
        SqlType::Blob => Value::Bytes(format!("{:016X}", random.next())),
        SqlType::Uuid => {
            let (a, b) = (random.next(), random.next());
            Value::Uuid(format!(
                "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
                a >> 32,
                a >> 16 & 0xffff,
                a & 0xfff,
                0x8000 | (b >> 48 & 0x3fff),
                b & 0xffff_ffff_ffff
            ))
        }
        SqlType::Char(limit) => Value::Text(fit(
            text_value(&column.name, table, n, random),
            Some(limit.unwrap_or(1)),
            unique,
            n,
        )),
        SqlType::Varchar(limit) => Value::Text(fit(
            text_value(&column.name, table, n, random),
            *limit,
            unique,
            n,
        )),
        SqlType::Unknown(raw) if !choices(raw).is_empty() => {
            Value::Text(random.pick(&choices(raw)).into())
        }
        SqlType::Text | SqlType::Unknown(_) | SqlType::Missing => Value::Text(fit(
            text_value(&column.name, table, n, random),
            None,
            unique,
            n,
        )),
    }
}

fn literal(value: &Value, dialect: Dialect) -> String {
    use Dialect::*;
    let text = |t: &str| dialect.string_literal(t);
    match value {
        Value::Null => "NULL".into(),
        Value::Integer(i) => i.to_string(),
        Value::Number(n) => n.clone(),
        Value::Boolean(b) => match (dialect, *b) {
            (Generic | PostgreSql, true) => "TRUE".into(),
            (Generic | PostgreSql, false) => "FALSE".into(),
            (_, b) => u8::from(b).to_string(),
        },
        Value::Text(t) => text(t),
        Value::Date(d) if dialect == Oracle => format!("DATE '{d}'"),
        // Oracle has no TIME type; the column is a TIMESTAMP.
        Value::Time(t) if dialect == Oracle => format!("TIMESTAMP '2000-01-01 {t}'"),
        Value::Timestamp(t) | Value::TimestampZone(t) if dialect == Oracle => {
            format!("TIMESTAMP '{t}'")
        }
        Value::TimestampZone(t) if matches!(dialect, PostgreSql | SqlServer) => {
            format!("'{t}+00:00'")
        }
        Value::Date(t) | Value::Time(t) | Value::Timestamp(t) | Value::TimestampZone(t) => {
            format!("'{t}'")
        }
        Value::Bytes(hex) => match dialect {
            PostgreSql => format!("'\\x{hex}'"),
            SqlServer => format!("0x{hex}"),
            Oracle => format!("HEXTORAW('{hex}')"),
            _ => format!("X'{hex}'"),
        },
        Value::Uuid(u) if dialect == Oracle => format!("HEXTORAW('{}')", u.replace('-', "")),
        Value::Uuid(u) => format!("'{u}'"),
    }
}

/// Every set of columns whose values must not repeat.
fn keys(table: &Table) -> Vec<Vec<usize>> {
    let mut keys: Vec<Vec<usize>> = table.uniques.iter().map(|u| u.columns.clone()).collect();
    if !table.primary_key.is_empty() {
        keys.push(table.primary_key.clone());
    }
    keys.extend(
        table
            .columns
            .iter()
            .enumerate()
            .filter(|(_, c)| c.unique)
            .map(|(i, _)| vec![i]),
    );
    keys
}

/// The values of `row` under `key`, or `None` when one is `NULL`, which never repeats.
fn key_of(row: &[Value], key: &[usize]) -> Option<Vec<Value>> {
    key.iter()
        .map(|&i| row.get(i).filter(|v| **v != Value::Null).cloned())
        .collect()
}

/// Puts into `row` the key of one of the `parents`, keeping the columns an earlier foreign key already set.
fn link(
    row: &mut [Value],
    set: &mut [bool],
    columns: &[usize],
    target_columns: &[usize],
    parents: &[Vec<Value>],
    choice: usize,
) -> bool {
    let agrees = |parent: &&Vec<Value>| {
        columns.iter().zip(target_columns).all(|(&own, &theirs)| {
            set.get(own) != Some(&true) || row.get(own) == parent.get(theirs)
        })
    };
    let matching: Vec<&Vec<Value>> = parents.iter().filter(agrees).collect();
    let Some(parent) = matching.get(choice % matching.len().max(1)) else {
        return false;
    };
    for (&own, &theirs) in columns.iter().zip(target_columns) {
        if let (Some(slot), Some(value)) = (row.get_mut(own), parent.get(theirs)) {
            *slot = value.clone();
        }
        if let Some(flag) = set.get_mut(own) {
            *flag = true;
        }
    }
    true
}

fn rows_of(
    schema: &Schema,
    order: &Order,
    t: usize,
    done: &[Vec<Vec<Value>>],
    options: &CodeOptions,
) -> Vec<Vec<Value>> {
    let Some(table) = schema.tables.get(t) else {
        return Vec::new();
    };
    let mut random = Random::new(options.seed, &table.name);
    let keys = keys(table);
    let mut seen: Vec<HashSet<Vec<Value>>> = vec![HashSet::new(); keys.len()];
    let mut rows: Vec<Vec<Value>> = Vec::new();
    let empty = Vec::new();
    for index in 0..options.rows {
        let row = (0..ATTEMPTS).find_map(|attempt| {
            let n = index + attempt * options.rows;
            let mut row = vec![Value::Null; table.columns.len()];
            let mut set = vec![false; table.columns.len()];
            let own_keys = |own: bool| {
                table
                    .foreign_keys
                    .iter()
                    .enumerate()
                    .filter(move |(_, k)| (k.target == t) == own)
            };
            for (k, key) in own_keys(false) {
                if order.deferred.contains(&(t, k)) {
                    for &c in &key.columns {
                        if let Some(flag) = set.get_mut(c) {
                            *flag = true;
                        }
                    }
                    continue;
                }
                let parents = done.get(key.target).unwrap_or(&empty);
                // A one-to-one walks the parents in turn; anything else draws one.
                let choice = if table.is_key(&key.columns) {
                    index + attempt
                } else {
                    random.next() as usize
                };
                if !link(
                    &mut row,
                    &mut set,
                    &key.columns,
                    &key.target_columns,
                    parents,
                    choice,
                ) && !table.nullable(&key.columns)
                    && !order.unbreakable
                {
                    return None;
                }
            }
            let self_columns: HashSet<usize> = own_keys(true)
                .flat_map(|(_, k)| k.columns.iter().copied())
                .collect();
            for (c, column) in table.columns.iter().enumerate() {
                if set.get(c) == Some(&true) || self_columns.contains(&c) {
                    continue;
                }
                // A lone key counts rows; the parts of a composite one are drawn like other columns.
                let unique = column.unique || table.primary_key == [c] || column.kind.is_auto();
                let part = table.primary_key.contains(&c);
                if let Some(slot) = row.get_mut(c) {
                    *slot = value(column, &table.label, unique || part, n, &mut random);
                }
            }
            for (_, key) in own_keys(true) {
                if table.nullable(&key.columns) {
                    if !rows.is_empty() {
                        let choice = random.next() as usize;
                        link(
                            &mut row,
                            &mut set,
                            &key.columns,
                            &key.target_columns,
                            &rows,
                            choice,
                        );
                    }
                } else if rows.is_empty() {
                    // The first row of a required self reference points at itself.
                    let mut itself = row.clone();
                    for (&own, &theirs) in key.columns.iter().zip(&key.target_columns) {
                        if itself.get(own) == Some(&Value::Null) {
                            let value = row.get(theirs).cloned().unwrap_or(Value::Null);
                            if let Some(slot) = itself.get_mut(own) {
                                *slot = value;
                            }
                        }
                    }
                    row = itself;
                } else {
                    let choice = random.next() as usize;
                    link(
                        &mut row,
                        &mut set,
                        &key.columns,
                        &key.target_columns,
                        &rows,
                        choice,
                    );
                }
            }
            let fresh = keys
                .iter()
                .zip(&seen)
                .all(|(key, seen)| key_of(&row, key).is_none_or(|v| !seen.contains(&v)));
            fresh.then_some(row)
        });
        let Some(row) = row else { break };
        for (key, seen) in keys.iter().zip(&mut seen) {
            if let Some(values) = key_of(&row, key) {
                seen.insert(values);
            }
        }
        rows.push(row);
    }
    rows
}

/// `UPDATE` statements for the foreign keys left `NULL` to break a cycle.
fn updates(
    ctx: &Ctx,
    schema: &Schema,
    order: &Order,
    rows: &mut [Vec<Vec<Value>>],
    options: &CodeOptions,
) -> String {
    let mut out = String::new();
    let mut deferred: Vec<(usize, usize)> = order.deferred.iter().copied().collect();
    deferred.sort_unstable();
    for (t, k) in deferred {
        let Some(table) = schema.tables.get(t) else {
            continue;
        };
        let Some(key) = table.foreign_keys.get(k) else {
            continue;
        };
        // The row is found again by a key that was not itself left NULL.
        let finder = std::iter::once(table.primary_key.clone())
            .chain(keys(table))
            .find(|f| !f.is_empty() && f.iter().all(|c| !key.columns.contains(c)));
        let Some(finder) = finder else {
            out.push_str(&format!(
                "-- {}\n",
                tr!("sql.code.sample_no_key", table = table.label)
            ));
            continue;
        };
        let parents = rows.get(key.target).cloned().unwrap_or_default();
        let unique: Vec<Vec<usize>> = keys(table)
            .into_iter()
            .filter(|u| u.iter().any(|c| key.columns.contains(c)))
            .collect();
        let mut seen: HashSet<Vec<Value>> = HashSet::new();
        let mut random = Random::new(options.seed, &key.name);
        let Some(own) = rows.get_mut(t) else {
            continue;
        };
        for (index, row) in own.iter_mut().enumerate() {
            let choice = if unique.is_empty() {
                random.next() as usize
            } else {
                index
            };
            let mut next = row.clone();
            let mut set = vec![false; next.len()];
            if !link(
                &mut next,
                &mut set,
                &key.columns,
                &key.target_columns,
                &parents,
                choice,
            ) || !unique
                .iter()
                .all(|u| key_of(&next, u).is_none_or(|v| seen.insert(v)))
            {
                continue;
            }
            *row = next;
            let pairs = |columns: &[usize], joiner: &str| {
                columns
                    .iter()
                    .filter_map(|&c| {
                        let column = table.columns.get(c)?;
                        Some(format!(
                            "{} = {}",
                            ctx.col(&column.name),
                            literal(row.get(c)?, options.dialect)
                        ))
                    })
                    .collect::<Vec<_>>()
                    .join(joiner)
            };
            out.push_str(&format!(
                "UPDATE {} SET {} WHERE {}{}\n",
                ctx.table(&table.label),
                pairs(&key.columns, ", "),
                pairs(&finder, " AND "),
                ctx.sep
            ));
        }
    }
    out
}

pub(super) fn generate(diagram: &Diagram, schema: &Schema, options: &CodeOptions) -> String {
    let plain = Options::default();
    let dialect = options.dialect;
    let ctx = Ctx::new(diagram, dialect, &plain);
    let order = schema.order();
    let mut rows: Vec<Vec<Vec<Value>>> = vec![Vec::new(); schema.tables.len()];
    let mut out = format!("-- {}\n", schema.header());
    if order.unbreakable {
        out.push_str(&format!("-- {}\n", tr!("sql.code.sample_cycle")));
    }
    for &t in &order.tables {
        let made = rows_of(schema, &order, t, &rows, options);
        let Some(table) = schema.tables.get(t) else {
            continue;
        };
        let name = ctx.table(&table.label);
        out.push('\n');
        if made.len() < options.rows {
            out.push_str(&format!(
                "-- {}\n",
                tr!(
                    "sql.code.sample_short",
                    table = table.label,
                    count = made.len()
                )
            ));
        }
        if made.is_empty() {
            continue;
        }
        let columns: Vec<String> = table.columns.iter().map(|c| ctx.col(&c.name)).collect();
        let numbered = table.columns.iter().find(|c| c.kind.is_auto());
        // SQL Server refuses explicit identity values unless asked.
        let identity = dialect == Dialect::SqlServer && numbered.is_some();
        if identity {
            out.push_str(&format!("SET IDENTITY_INSERT {name} ON{}\n", ctx.sep));
        }
        for row in &made {
            let values: Vec<String> = row.iter().map(|v| literal(v, dialect)).collect();
            out.push_str(&format!(
                "INSERT INTO {name} ({}) VALUES ({}){}\n",
                columns.join(", "),
                values.join(", "),
                ctx.sep
            ));
        }
        if identity {
            out.push_str(&format!("SET IDENTITY_INSERT {name} OFF{}\n", ctx.sep));
        }
        // Explicit values leave a PostgreSQL sequence behind them.
        if let Some(column) = numbered.filter(|_| dialect == Dialect::PostgreSql) {
            out.push_str(&format!(
                "SELECT setval(pg_get_serial_sequence({}, {}), (SELECT MAX({}) FROM {name})){}\n",
                dialect.string_literal(&name),
                dialect.string_literal(&column.name),
                ctx.col(&column.name),
                ctx.sep
            ));
        }
        if let Some(slot) = rows.get_mut(t) {
            *slot = made;
        }
    }
    let later = updates(&ctx, schema, &order, &mut rows, options);
    if !later.is_empty() {
        out.push('\n');
        out.push_str(&later);
    }
    out
}
