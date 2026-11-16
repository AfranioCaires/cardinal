//! A read-only reader for SQLite database files, enough to list the tables and read their rows.
//!
//! Visual Paradigm projects (`.vpp`) and Enterprise Architect 16 projects (`.qea`) are SQLite databases. This
//! walks the table b-trees directly (no SQL, no indexes, no journal), following overflow pages for large values,
//! so it works on the web build too. `WITHOUT ROWID` tables are not read.

use std::collections::HashSet;

use crate::table::{Rows, Value};

/// A table: its name, root page and column names (from its `CREATE TABLE` statement).
#[derive(Clone, Debug)]
pub struct Table {
    pub name: String,
    pub root: u32,
    pub columns: Vec<String>,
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

    fn page(&self, number: u32) -> Option<&'a [u8]> {
        let start = (number as usize).checked_sub(1)? * self.page_size;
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
        let table = self
            .tables()
            .into_iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))?;
        Some(Rows {
            rows: self.scan(table.root),
            columns: table.columns,
        })
    }

    /// Every record of the table b-tree rooted at page `root`, in rowid order.
    fn scan(&self, root: u32) -> Vec<Vec<Value>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        self.walk(root, &mut out, &mut seen, 0);
        out
    }

    fn walk(&self, number: u32, out: &mut Vec<Vec<Value>>, seen: &mut HashSet<u32>, depth: usize) {
        if depth > 64 || !seen.insert(number) {
            return;
        }
        let Some(page) = self.page(number) else {
            return;
        };
        let header_start = if number == 1 { 100 } else { 0 };
        let Some(&kind) = page.get(header_start) else {
            return;
        };
        let cells = be16(page, header_start + 3) as usize;
        let header = if kind == 5 || kind == 2 { 12 } else { 8 };
        for i in 0..cells {
            let at = be16(page, header_start + header + 2 * i) as usize;
            match kind {
                13 => {
                    if let Some(row) = self.leaf_cell(page, at) {
                        out.push(row);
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
            let right = be32(page, header_start + 8);
            self.walk(right, out, seen, depth + 1);
        }
    }

    fn leaf_cell(&self, page: &[u8], at: usize) -> Option<Vec<Value>> {
        let (len, len_size) = varint(page, at)?;
        let (rowid, rowid_size) = varint(page, at + len_size)?;
        let start = at + len_size + rowid_size;
        let len = len as usize;
        let usable = self.usable;
        let max_local = usable - 35;
        let payload = if len <= max_local {
            page.get(start..start + len)?.to_vec()
        } else {
            let min_local = (usable - 12) * 32 / 255 - 23;
            let candidate = min_local + (len - min_local) % (usable - 4);
            let local = if candidate <= max_local {
                candidate
            } else {
                min_local
            };
            let mut assembled = page.get(start..start + local)?.to_vec();
            let mut next = be32(page, start + local);
            let mut hops = 0;
            while assembled.len() < len && next != 0 && hops < 1_000_000 {
                let bytes = self.page(next)?;
                let take = (len - assembled.len()).min(usable - 4);
                assembled.extend_from_slice(bytes.get(4..4 + take)?);
                next = be32(bytes, 0);
                hops += 1;
            }
            assembled
        };
        let mut row = self.record(&payload)?;
        // An INTEGER PRIMARY KEY column is stored as null and read from the rowid.
        if let Some(Value::Null) = row.first() {
            row[0] = Value::Int(rowid as i64);
        }
        Some(row)
    }

    fn record(&self, payload: &[u8]) -> Option<Vec<Value>> {
        let (hlen, mut at) = varint(payload, 0)?;
        let mut types = Vec::new();
        while at < hlen as usize {
            let (serial_type, size) = varint(payload, at)?;
            types.push(serial_type);
            at += size;
        }
        let mut body = hlen as usize;
        let mut row = Vec::with_capacity(types.len());
        for serial_type in types {
            let (value, size) = match serial_type {
                0 => (Value::Null, 0),
                1..=6 => {
                    let size = [0, 1, 2, 3, 4, 6, 8][serial_type as usize];
                    let bytes = payload.get(body..body + size)?;
                    let mut number: i64 = if bytes[0] & 0x80 != 0 { -1 } else { 0 };
                    for &byte in bytes {
                        number = (number << 8) | byte as i64;
                    }
                    (Value::Int(number), size)
                }
                7 => {
                    let raw: [u8; 8] = payload.get(body..body + 8)?.try_into().ok()?;
                    (Value::Real(f64::from_be_bytes(raw)), 8)
                }
                8 => (Value::Int(0), 0),
                9 => (Value::Int(1), 0),
                serial_type if serial_type >= 12 && serial_type % 2 == 0 => {
                    let size = ((serial_type - 12) / 2) as usize;
                    (Value::Blob(payload.get(body..body + size)?.to_vec()), size)
                }
                serial_type if serial_type >= 13 => {
                    let size = ((serial_type - 13) / 2) as usize;
                    let bytes = payload.get(body..body + size)?;
                    (Value::Text(self.decode(bytes)), size)
                }
                _ => (Value::Null, 0),
            };
            body += size;
            row.push(value);
        }
        Some(row)
    }

    fn decode(&self, bytes: &[u8]) -> String {
        match self.utf16 {
            None => String::from_utf8_lossy(bytes).into_owned(),
            Some(le) => {
                let units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|chunk| {
                        if le {
                            u16::from_le_bytes([chunk[0], chunk[1]])
                        } else {
                            u16::from_be_bytes([chunk[0], chunk[1]])
                        }
                    })
                    .collect();
                String::from_utf16_lossy(&units)
            }
        }
    }
}

fn be16(bytes: &[u8], at: usize) -> u16 {
    bytes
        .get(at..at + 2)
        .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// An SQLite varint at `at`: its value and length.
fn varint(bytes: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut value: u64 = 0;
    for i in 0..9 {
        let byte = *bytes.get(at + i)?;
        if i == 8 {
            return Some(((value << 8) | byte as u64, 9));
        }
        value = (value << 7) | (byte & 0x7f) as u64;
        if byte & 0x80 == 0 {
            return Some((value, i + 1));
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
    for character in inner.chars() {
        match character {
            '(' => {
                depth += 1;
                cur.push(character);
            }
            ')' => {
                depth -= 1;
                cur.push(character);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(character),
        }
    }
    parts.push(cur);
    parts
        .iter()
        .filter_map(|part| {
            let text = part.trim();
            let first = text.split_whitespace().next()?;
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
