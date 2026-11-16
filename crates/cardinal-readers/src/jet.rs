//! A read-only reader for Microsoft Jet databases (Access `.mdb`, Jet 3 and Jet 4), enough to read table rows.
//!
//! Enterprise Architect projects (`.eap`) are Jet databases. Tables are found through the `MSysObjects`
//! catalog; their definitions give the columns, and rows are read from every data page that belongs to the
//! table. Text is Windows-1252 (Jet 3) or UTF-16 with Jet 4's compression; memo fields follow their long value
//! pages. Indexes, deleted rows and the usage maps are not needed and not read.

use crate::table::{Rows, Value};
use crate::text::cp1252;

pub fn is_jet(bytes: &[u8]) -> bool {
    bytes.len() > 0x20 && &bytes[4..19] == b"Standard Jet DB"
}

#[derive(Clone, Debug)]
struct Column {
    name: String,
    ty: u8,
    num: usize,
    var_index: usize,
    fixed_offset: usize,
    len: usize,
    fixed: bool,
}

#[derive(Clone, Debug)]
struct Format {
    page: usize,
    jet4: bool,
}

/// An open database file.
pub struct Db<'a> {
    bytes: &'a [u8],
    format: Format,
}

impl<'a> Db<'a> {
    pub fn open(bytes: &'a [u8]) -> Option<Db<'a>> {
        if !is_jet(bytes) {
            return None;
        }
        let jet4 = bytes[0x14] >= 1;
        let page = if jet4 { 4096 } else { 2048 };
        Some(Db {
            bytes,
            format: Format { page, jet4 },
        })
    }

    fn page(&self, index: usize) -> Option<&'a [u8]> {
        self.bytes
            .get(index * self.format.page..(index + 1) * self.format.page)
    }

    /// The user tables and the page holding each one's definition.
    pub fn tables(&self) -> Vec<(String, usize)> {
        let Some(cat) = self.read_table(2) else {
            return Vec::new();
        };
        let (Some(id), Some(name), Some(ty)) = (cat.col("Id"), cat.col("Name"), cat.col("Type"))
        else {
            return Vec::new();
        };
        cat.rows
            .iter()
            .filter(|r| r.get(ty).and_then(Value::int) == Some(1))
            .filter_map(|row| {
                let text = row.get(name)?.text()?;
                let page = (row.get(id)?.int()? & 0x00ff_ffff) as usize;
                Some((text, page))
            })
            .collect()
    }

    /// The rows of table `name` (case is ignored).
    pub fn rows(&self, name: &str) -> Option<Rows> {
        let (_, page) = self
            .tables()
            .into_iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))?;
        self.read_table(page)
    }

    /// The definition at page `index`, continued on the pages it links to.
    fn definition(&self, index: usize) -> Option<Vec<u8>> {
        let first = self.page(index)?;
        if first[0] != 0x02 {
            return None;
        }
        let mut buf = first.to_vec();
        let mut next = le32(first, 4) as usize;
        let mut hops = 0;
        while next != 0 && hops < 256 {
            let bytes = self.page(next)?;
            buf.extend_from_slice(&bytes[8..]);
            next = le32(bytes, 4) as usize;
            hops += 1;
        }
        Some(buf)
    }

    fn columns(&self, def: &[u8]) -> Option<Vec<Column>> {
        let j4 = self.format.jet4;
        let (num_cols_at, ridx_at, cols_start, ridx_size, entry) = if j4 {
            (45, 51, 63, 12, 25)
        } else {
            (25, 31, 43, 8, 18)
        };
        let num_cols = le16(def, num_cols_at) as usize;
        let num_ridx = le32(def, ridx_at) as usize;
        let mut at = cols_start + num_ridx * ridx_size;
        let mut cols = Vec::with_capacity(num_cols);
        for _ in 0..num_cols {
            let bytes = def.get(at..at + entry)?;
            let (num, var, flags, fixed_off, len) = if j4 {
                (
                    le16(bytes, 5),
                    le16(bytes, 7),
                    bytes[15],
                    le16(bytes, 21),
                    le16(bytes, 23),
                )
            } else {
                (
                    le16(bytes, 1),
                    le16(bytes, 3),
                    bytes[13],
                    le16(bytes, 14),
                    le16(bytes, 16),
                )
            };
            cols.push(Column {
                name: String::new(),
                ty: bytes[0],
                num: num as usize,
                var_index: var as usize,
                fixed_offset: fixed_off as usize,
                len: len as usize,
                fixed: flags & 0x01 != 0,
            });
            at += entry;
        }
        for column in cols.iter_mut() {
            if j4 {
                let name_len = le16(def, at) as usize;
                let raw = def.get(at + 2..at + 2 + name_len)?;
                column.name = utf16(raw);
                at += 2 + name_len;
            } else {
                let name_len = *def.get(at)? as usize;
                let raw = def.get(at + 1..at + 1 + name_len)?;
                column.name = cp1252(raw);
                at += 1 + name_len;
            }
        }
        Some(cols)
    }

    fn read_table(&self, tdef: usize) -> Option<Rows> {
        let def = self.definition(tdef)?;
        let cols = self.columns(&def)?;
        let mut rows = Vec::new();
        let pages = self.bytes.len() / self.format.page;
        for page_index in 1..pages {
            let Some(bytes) = self.page(page_index) else {
                break;
            };
            if bytes[0] != 0x01 || le32(bytes, 4) as usize != tdef {
                continue;
            }
            let (count_at, first) = if self.format.jet4 { (12, 14) } else { (8, 10) };
            let count = le16(bytes, count_at) as usize;
            for i in 0..count {
                let off = le16(bytes, first + 2 * i);
                if off & 0x8000 != 0 {
                    continue;
                }
                let Some((pg, start, end)) = self.row_bounds(bytes, page_index, i, first) else {
                    continue;
                };
                if off & 0x4000 != 0 {
                    // A pointer to the row moved to another page.
                    let Some(ptr) = pg.get(start..start + 4) else {
                        continue;
                    };
                    let Some((pg2, s2, e2)) = self.row_at(le24(ptr, 1) as usize, ptr[0] as usize)
                    else {
                        continue;
                    };
                    if let Some(row) = self.crack(pg2, s2, e2, &cols) {
                        rows.push(row);
                    }
                    continue;
                }
                if let Some(row) = self.crack(pg, start, end, &cols) {
                    rows.push(row);
                }
            }
        }
        Some(Rows {
            columns: cols.iter().map(|c| c.name.clone()).collect(),
            rows,
        })
    }

    /// The start and inclusive end of row `i` of data page `p`.
    fn row_bounds(
        &self,
        bytes: &'a [u8],
        _page: usize,
        i: usize,
        first: usize,
    ) -> Option<(&'a [u8], usize, usize)> {
        let start = (le16(bytes, first + 2 * i) & 0x1fff) as usize;
        let end = if i == 0 {
            self.format.page - 1
        } else {
            ((le16(bytes, first + 2 * (i - 1)) & 0x1fff) as usize).checked_sub(1)?
        };
        (start <= end && end < bytes.len()).then_some((bytes, start, end))
    }

    fn row_at(&self, page: usize, row: usize) -> Option<(&'a [u8], usize, usize)> {
        let bytes = self.page(page)?;
        let first = if self.format.jet4 { 14 } else { 10 };
        self.row_bounds(bytes, page, row, first)
    }

    fn crack(&self, pg: &[u8], start: usize, end: usize, cols: &[Column]) -> Option<Vec<Value>> {
        let j4 = self.format.jet4;
        let row_cols = if j4 {
            le16(pg, start) as usize
        } else {
            pg[start] as usize
        };
        let bitmask = row_cols.div_ceil(8);
        let mask_start = end + 1 - bitmask;
        let present = |num: usize| -> bool {
            num < row_cols
                && pg
                    .get(mask_start + num / 8)
                    .is_some_and(|b| b & (1 << (num % 8)) != 0)
        };
        let mut var_offsets = Vec::new();
        let var_cols;
        if j4 {
            var_cols = le16(pg, end - bitmask - 1) as usize;
            for i in 0..=var_cols {
                var_offsets.push(le16(pg, end - bitmask - 3 - i * 2) as usize);
            }
        } else {
            var_cols = *pg.get(end - bitmask)? as usize;
            let mut jumps = (end - start) / 256;
            let col_ptr = (end - bitmask).checked_sub(jumps + 1)?;
            if (col_ptr.saturating_sub(start + var_cols)) / 256 < jumps {
                jumps -= 1;
            }
            let mut used = 0;
            for i in 0..=var_cols {
                while used < jumps && pg.get(end - bitmask - used - 1).copied() == Some(i as u8) {
                    used += 1;
                }
                var_offsets.push(*pg.get(col_ptr.checked_sub(i)?)? as usize + used * 256);
            }
        }
        let fixed_base = start + if j4 { 2 } else { 1 };
        let mut out = Vec::with_capacity(cols.len());
        for column in cols {
            if column.ty == 0x01 {
                out.push(Value::Int(present(column.num) as i64));
                continue;
            }
            if !present(column.num) {
                out.push(Value::Null);
                continue;
            }
            let data = if column.fixed {
                pg.get(
                    fixed_base + column.fixed_offset..fixed_base + column.fixed_offset + column.len,
                )
            } else if column.var_index < var_cols {
                let data_start = start + var_offsets[column.var_index];
                let data_end = start + var_offsets[column.var_index + 1];
                pg.get(data_start..data_end.max(data_start))
            } else {
                None
            };
            out.push(data.map_or(Value::Null, |d| self.value(column.ty, d)));
        }
        Some(out)
    }

    fn value(&self, ty: u8, bytes: &[u8]) -> Value {
        match ty {
            0x02 => Value::Int(bytes.first().copied().unwrap_or(0) as i64),
            0x03 => Value::Int(le16(bytes, 0) as i16 as i64),
            0x04 => Value::Int(le32(bytes, 0) as i32 as i64),
            0x06 => Value::Real(
                bytes
                    .get(0..4)
                    .map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    as f64,
            ),
            0x05 | 0x07 | 0x08 => {
                let raw: [u8; 8] = bytes
                    .get(0..8)
                    .and_then(|b| b.try_into().ok())
                    .unwrap_or([0; 8]);
                if ty == 0x05 {
                    Value::Real(i64::from_le_bytes(raw) as f64 / 10000.0)
                } else {
                    Value::Real(f64::from_le_bytes(raw))
                }
            }
            0x0A => Value::Text(self.text(bytes)),
            0x0C => Value::Text(self.text(&self.long_value(bytes))),
            0x0B | 0x09 | 0x0F => Value::Blob(bytes.to_vec()),
            _ => Value::Blob(bytes.to_vec()),
        }
    }

    fn text(&self, data: &[u8]) -> String {
        if !self.format.jet4 {
            return cp1252(data);
        }
        if data.starts_with(&[0xff, 0xfe]) {
            // Compressed: one byte per character until a zero byte switches to two bytes per character.
            let mut out = String::new();
            let mut compressed = true;
            let mut i = 2;
            while i < data.len() {
                if data[i] == 0 {
                    compressed = !compressed;
                    i += 1;
                    continue;
                }
                if compressed {
                    out.push(data[i] as char);
                    i += 1;
                } else if i + 1 < data.len() {
                    out.push(
                        char::from_u32(u16::from_le_bytes([data[i], data[i + 1]]) as u32)
                            .unwrap_or('\u{fffd}'),
                    );
                    i += 2;
                } else {
                    break;
                }
            }
            return out;
        }
        utf16(data)
    }

    /// The bytes of a memo or OLE field: inline, on one long value page, or chained across several.
    fn long_value(&self, bytes: &[u8]) -> Vec<u8> {
        if bytes.len() < 12 {
            return Vec::new();
        }
        let head = le32(bytes, 0);
        let len = (head & 0x3fff_ffff) as usize;
        if head & 0x8000_0000 != 0 {
            return bytes[12..].iter().take(len).copied().collect();
        }
        let (mut row, mut page) = (bytes[4] as usize, le24(bytes, 5) as usize);
        let mut out = Vec::new();
        if head & 0x4000_0000 != 0 {
            if let Some((row_page, row_start, row_end)) = self.row_at(page, row) {
                out.extend(row_page[row_start..=row_end].iter().take(len));
            }
            return out;
        }
        let mut hops = 0;
        while page != 0 && out.len() < len && hops < 100_000 {
            let Some((bytes, row_start, row_end)) = self.row_at(page, row) else {
                break;
            };
            let chunk = &bytes[row_start..=row_end];
            if chunk.len() < 4 {
                break;
            }
            out.extend_from_slice(&chunk[4..]);
            row = chunk[0] as usize;
            page = le24(chunk, 1) as usize;
            hops += 1;
        }
        out.truncate(len);
        out
    }
}

fn le16(bytes: &[u8], at: usize) -> u16 {
    bytes
        .get(at..at + 2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

fn le24(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 3)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], 0]))
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn utf16(raw: &[u8]) -> String {
    let units: Vec<u16> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_jet() {
        let mut header = vec![0u8; 64];
        header[4..19].copy_from_slice(b"Standard Jet DB");
        assert!(is_jet(&header));
        assert!(!is_jet(b"SQLite format 3\0"));
        assert_eq!(cp1252(b"a\x80\xe9"), "a€é");
    }
}
