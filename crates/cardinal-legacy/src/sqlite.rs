//! A read-only reader for SQLite database files, enough to list the tables and read their rows.
//!
//! Visual Paradigm projects (`.vpp`) and Enterprise Architect 16 projects (`.qea`) are SQLite databases. This
//! walks the table b-trees directly (no SQL, no indexes, no journal), following overflow pages for large values,
//! so it works on the web build too. `WITHOUT ROWID` tables are not read.

use std::collections::HashSet;

/// A column value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    /// The value as text: text as is, blobs decoded as UTF-8, numbers formatted; `None` for null.
    pub fn text(&self) -> Option<String> {
        match self {
            Value::Null => None,
            Value::Int(i) => Some(i.to_string()),
            Value::Real(r) => Some(r.to_string()),
            Value::Text(t) => Some(t.clone()),
            Value::Blob(b) => Some(String::from_utf8_lossy(b).into_owned()),
        }
    }

    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Real(r) => Some(*r as i64),
            Value::Text(t) => t.trim().parse().ok(),
            _ => None,
        }
    }
}

/// A table: its name, root page and column names (from its `CREATE TABLE` statement).
#[derive(Clone, Debug)]
pub struct Table {
    pub name: String,
    pub root: u32,
    pub columns: Vec<String>,
}

/// The rows of a table with its column names.
#[derive(Clone, Debug, Default)]
pub struct Rows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

impl Rows {
    /// The index of column `name`, ignoring case.
    pub fn col(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(name))
    }

    /// Column `name` of row `row`.
    pub fn get<'a>(&self, row: &'a [Value], name: &str) -> &'a Value {
        self.col(name)
            .and_then(|i| row.get(i))
            .unwrap_or(&Value::Null)
    }
}

/// An open database file.
pub struct Db<'a> {
    bytes: &'a [u8],
    page_size: usize,
    usable: usize,
    utf16: Option<bool>,
}

/// Whether `bytes` starts like an SQLite database.
pub fn is_sqlite(bytes: &[u8]) -> bool {
    bytes.starts_with(b"SQLite format 3\0")
}

impl<'a> Db<'a> {
    pub fn open(bytes: &'a [u8]) -> Option<Db<'a>> {
        if !is_sqlite(bytes) || bytes.len() < 100 {
            return None;
        }
        let raw = u16::from_be_bytes([bytes[16], bytes[17]]) as usize;
        let page_size = if raw == 1 { 65536 } else { raw };
        if page_size < 512 || !page_size.is_power_of_two() {
            return None;
        }
        let reserved = bytes[20] as usize;
        let utf16 = match u32::from_be_bytes([bytes[56], bytes[57], bytes[58], bytes[59]]) {
            2 => Some(true),
            3 => Some(false),
            _ => None,
        };
        Some(Db {
            bytes,
            page_size,
            usable: page_size - reserved,
            utf16,
        })
    }

    fn page(&self, n: u32) -> Option<&'a [u8]> {
        let start = (n as usize).checked_sub(1)? * self.page_size;
        self.bytes.get(start..start + self.page_size)
    }

    /// The tables of the database.
    pub fn tables(&self) -> Vec<Table> {
        let mut out = Vec::new();
        for row in self.scan(1) {
            let ty = row.first().and_then(Value::text).unwrap_or_default();
            if ty != "table" {
                continue;
            }
            let name = row.get(1).and_then(Value::text).unwrap_or_default();
            let root = row.get(3).and_then(Value::int).unwrap_or(0) as u32;
            let sql = row.get(4).and_then(Value::text).unwrap_or_default();
            if root == 0 || sql.to_ascii_uppercase().contains("WITHOUT ROWID") {
                continue;
            }
            out.push(Table {
                name,
                root,
                columns: columns(&sql),
            });
        }
        out
    }

    /// The rows of table `name` (case is ignored), or `None` when there is no such table.
    pub fn rows(&self, name: &str) -> Option<Rows> {
        let t = self
            .tables()
            .into_iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))?;
        Some(Rows {
            rows: self.scan(t.root),
            columns: t.columns,
        })
    }

    /// Every record of the table b-tree rooted at page `root`, in rowid order.
    fn scan(&self, root: u32) -> Vec<Vec<Value>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        self.walk(root, &mut out, &mut seen, 0);
        out
    }

    fn walk(&self, n: u32, out: &mut Vec<Vec<Value>>, seen: &mut HashSet<u32>, depth: usize) {
        if depth > 64 || !seen.insert(n) {
            return;
        }
        let Some(page) = self.page(n) else { return };
        let h = if n == 1 { 100 } else { 0 };
        let Some(&kind) = page.get(h) else { return };
        let cells = be16(page, h + 3) as usize;
        let header = if kind == 5 || kind == 2 { 12 } else { 8 };
        for i in 0..cells {
            let at = be16(page, h + header + 2 * i) as usize;
            match kind {
                13 => {
                    if let Some(r) = self.leaf_cell(page, at) {
                        out.push(r);
                    }
                }
                5 => {
                    let child = be32(page, at);
                    self.walk(child, out, seen, depth + 1);
                }
                _ => return,
            }
        }
        if kind == 5 {
            let right = be32(page, h + 8);
            self.walk(right, out, seen, depth + 1);
        }
    }

    fn leaf_cell(&self, page: &[u8], at: usize) -> Option<Vec<Value>> {
        let (len, a) = varint(page, at)?;
        let (rowid, b) = varint(page, at + a)?;
        let start = at + a + b;
        let len = len as usize;
        let u = self.usable;
        let x = u - 35;
        let payload = if len <= x {
            page.get(start..start + len)?.to_vec()
        } else {
            let m = (u - 12) * 32 / 255 - 23;
            let k = m + (len - m) % (u - 4);
            let local = if k <= x { k } else { m };
            let mut p = page.get(start..start + local)?.to_vec();
            let mut next = be32(page, start + local);
            let mut hops = 0;
            while p.len() < len && next != 0 && hops < 1_000_000 {
                let o = self.page(next)?;
                let take = (len - p.len()).min(u - 4);
                p.extend_from_slice(o.get(4..4 + take)?);
                next = be32(o, 0);
                hops += 1;
            }
            p
        };
        let mut row = self.record(&payload)?;
        // An INTEGER PRIMARY KEY column is stored as null and read from the rowid.
        if let Some(Value::Null) = row.first() {
            row[0] = Value::Int(rowid as i64);
        }
        Some(row)
    }

    fn record(&self, p: &[u8]) -> Option<Vec<Value>> {
        let (hlen, mut at) = varint(p, 0)?;
        let mut types = Vec::new();
        while at < hlen as usize {
            let (t, n) = varint(p, at)?;
            types.push(t);
            at += n;
        }
        let mut body = hlen as usize;
        let mut row = Vec::with_capacity(types.len());
        for t in types {
            let (v, n) = match t {
                0 => (Value::Null, 0),
                1..=6 => {
                    let n = [0, 1, 2, 3, 4, 6, 8][t as usize];
                    let bytes = p.get(body..body + n)?;
                    let mut v: i64 = if bytes[0] & 0x80 != 0 { -1 } else { 0 };
                    for &b in bytes {
                        v = (v << 8) | b as i64;
                    }
                    (Value::Int(v), n)
                }
                7 => {
                    let b: [u8; 8] = p.get(body..body + 8)?.try_into().ok()?;
                    (Value::Real(f64::from_be_bytes(b)), 8)
                }
                8 => (Value::Int(0), 0),
                9 => (Value::Int(1), 0),
                t if t >= 12 && t % 2 == 0 => {
                    let n = ((t - 12) / 2) as usize;
                    (Value::Blob(p.get(body..body + n)?.to_vec()), n)
                }
                t if t >= 13 => {
                    let n = ((t - 13) / 2) as usize;
                    let b = p.get(body..body + n)?;
                    (Value::Text(self.decode(b)), n)
                }
                _ => (Value::Null, 0),
            };
            body += n;
            row.push(v);
        }
        Some(row)
    }

    fn decode(&self, b: &[u8]) -> String {
        match self.utf16 {
            None => String::from_utf8_lossy(b).into_owned(),
            Some(le) => {
                let units: Vec<u16> = b
                    .chunks_exact(2)
                    .map(|c| {
                        if le {
                            u16::from_le_bytes([c[0], c[1]])
                        } else {
                            u16::from_be_bytes([c[0], c[1]])
                        }
                    })
                    .collect();
                String::from_utf16_lossy(&units)
            }
        }
    }
}

fn be16(p: &[u8], at: usize) -> u16 {
    p.get(at..at + 2)
        .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

fn be32(p: &[u8], at: usize) -> u32 {
    p.get(at..at + 4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// An SQLite varint at `at`: its value and length.
fn varint(p: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut v: u64 = 0;
    for i in 0..9 {
        let b = *p.get(at + i)?;
        if i == 8 {
            return Some(((v << 8) | b as u64, 9));
        }
        v = (v << 7) | (b & 0x7f) as u64;
        if b & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

/// The column names of a `CREATE TABLE` statement.
fn columns(sql: &str) -> Vec<String> {
    let (Some(open), Some(close)) = (sql.find('('), sql.rfind(')')) else {
        return Vec::new();
    };
    let inner = &sql[open + 1..close.max(open + 1)];
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut cur = String::new();
    for c in inner.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    parts
        .iter()
        .filter_map(|p| {
            let p = p.trim();
            let first = p.split_whitespace().next()?;
            let up = first.to_ascii_uppercase();
            if matches!(
                up.as_str(),
                "PRIMARY" | "FOREIGN" | "UNIQUE" | "CHECK" | "CONSTRAINT"
            ) {
                return None;
            }
            Some(first.trim_matches(['"', '`', '[', ']', '\'']).to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_and_columns() {
        assert_eq!(varint(&[0x05], 0), Some((5, 1)));
        assert_eq!(varint(&[0x81, 0x00], 0), Some((128, 2)));
        assert_eq!(
            columns("CREATE TABLE T (ID char(16) NOT NULL, \"NAME\" text, PRIMARY KEY (ID))"),
            vec!["ID", "NAME"]
        );
    }

    #[test]
    fn rejects_other_files() {
        assert!(Db::open(b"PK\x03\x04").is_none());
    }
}
