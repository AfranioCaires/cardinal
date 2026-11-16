//! The rows a database reader returns, shared by [`crate::sqlite`] and [`crate::jet`].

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
            Value::Int(number) => Some(number.to_string()),
            Value::Real(real) => Some(real.to_string()),
            Value::Text(text) => Some(text.clone()),
            Value::Blob(blob) => Some(String::from_utf8_lossy(blob).into_owned()),
        }
    }

    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Int(number) => Some(*number),
            Value::Real(real) => Some(*real as i64),
            Value::Text(text) => text.trim().parse().ok(),
            _ => None,
        }
    }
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
