//! Parser for the normalization text format.
//!
//! The format is an optional `Name(a, b, c)` header followed by one dependency per line, `a, b -> c`.
//! [`parse`] returns a [`Schema`] and reports errors with their line number, so the editor can underline them.

use cardinal_i18n::tr;

use super::keys::attributes_of;
use super::types::*;

/// A parsed `Table(a, b, c)` plus dependency lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    /// Table name from the header line, if there was one.
    pub name: Option<String>,
    /// Attributes from the header, or every attribute mentioned by the dependencies when there is no header.
    pub attrs: Attrs,
    pub fds: Vec<Fd>,
}

pub(super) fn perr(line: usize, message: impl Into<String>) -> NormalizeError {
    NormalizeError::Parse {
        line,
        message: message.into(),
    }
}

fn parse_side(src: &str, line: usize, side: &str) -> Result<Attrs, NormalizeError> {
    let trimmed = src.trim();
    let braced = trimmed.starts_with('{');
    if braced != trimmed.ends_with('}') {
        return Err(perr(
            line,
            tr!("analysis.normalize.parse_unbalanced", side = side),
        ));
    }
    let inner = if braced {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    if inner.contains(['{', '}']) {
        return Err(perr(
            line,
            tr!("analysis.normalize.parse_misplaced", side = side),
        ));
    }
    let mut out = Attrs::new();
    if inner.trim().is_empty() {
        return Ok(out);
    }
    for part in inner.split(',') {
        let text = part.trim();
        if text.is_empty() {
            return Err(perr(
                line,
                tr!("analysis.normalize.parse_empty_attr", side = side),
            ));
        }
        if text.contains(['(', ')', ';']) {
            return Err(perr(
                line,
                tr!("analysis.normalize.parse_bad_name", name = text),
            ));
        }
        out.insert(text.to_string());
    }
    Ok(out)
}

/// Parses the normalization text format.
///
/// An optional header `Name(a, b, c)` must come before the dependency lines `a, b -> c` (`→` is accepted too, and sides may be wrapped in braces). Blank lines and lines starting with `#` or `//` are ignored. When a header is present, dependencies may only use its attributes. Errors report the 1-based line.
///
/// # Examples
///
/// ```
/// use cardinal_analysis::normalize::parse;
///
/// let s = parse("Employee(id, name, dept)\nid -> name, dept").unwrap();
/// assert_eq!(s.name.as_deref(), Some("Employee"));
/// assert_eq!(s.attrs.len(), 3);
/// assert_eq!(s.fds.len(), 1);
/// ```
pub fn parse(text: &str) -> Result<Schema, NormalizeError> {
    let mut name = None;
    let mut header: Option<Attrs> = None;
    let mut fds = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        let text = trimmed.replace('→', "->");
        let parts: Vec<&str> = text.split("->").collect();
        match parts.len() {
            1 => {
                let (Some(open_paren), true) = (text.find('('), text.ends_with(')')) else {
                    return Err(perr(line, tr!("analysis.normalize.parse_expected_fd")));
                };
                if header.is_some() || !fds.is_empty() {
                    return Err(perr(line, tr!("analysis.normalize.parse_header_order")));
                }
                let nm = text[..open_paren].trim();
                if nm.is_empty() {
                    return Err(perr(
                        line,
                        tr!("analysis.normalize.parse_missing_table_name"),
                    ));
                }
                let attrs = parse_side(
                    &text[open_paren + 1..text.len() - 1],
                    line,
                    tr!("analysis.normalize.side_list"),
                )?;
                if attrs.is_empty() {
                    return Err(perr(line, tr!("analysis.normalize.parse_needs_attribute")));
                }
                name = Some(nm.to_string());
                header = Some(attrs);
            }
            2 => {
                let lhs = parse_side(parts[0], line, tr!("analysis.normalize.side_left"))?;
                let rhs = parse_side(parts[1], line, tr!("analysis.normalize.side_right"))?;
                if rhs.is_empty() {
                    return Err(perr(line, tr!("analysis.normalize.parse_missing_rhs")));
                }
                if lhs.is_empty() && !parts[0].trim().starts_with('{') {
                    return Err(perr(line, tr!("analysis.normalize.parse_missing_lhs")));
                }
                if let Some(h) = &header {
                    if let Some(text) = lhs.iter().chain(&rhs).find(|a| !h.contains(*a)) {
                        return Err(perr(
                            line,
                            tr!("analysis.normalize.parse_not_in_list", name = text),
                        ));
                    }
                }
                fds.push(Fd { lhs, rhs });
            }
            _ => return Err(perr(line, tr!("analysis.normalize.parse_one_arrow"))),
        }
    }
    let attrs = header.unwrap_or_else(|| attributes_of(&fds));
    Ok(Schema { name, attrs, fds })
}

/// Parses `text` like [`parse`] and keeps only the dependencies.
pub fn parse_fds(text: &str) -> Result<Vec<Fd>, NormalizeError> {
    parse(text).map(|s| s.fds)
}

/// Prints `fd` in the text syntax: braces around a left side with several attributes, commas between right-side attributes.
///
/// # Examples
///
/// ```
/// use cardinal_analysis::normalize::{format_fd, Fd};
///
/// assert_eq!(format_fd(&Fd::new(["a", "b"], ["c"])), "{a, b} -> c");
/// ```
pub fn format_fd(fd: &Fd) -> String {
    let rhs: Vec<&str> = fd.rhs.iter().map(String::as_str).collect();
    format!("{} -> {}", s(&fd.lhs), rhs.join(", "))
}

/// Prints one dependency per line with [`format_fd`].
pub fn format_fds(fds: &[Fd]) -> String {
    fds.iter().map(format_fd).collect::<Vec<_>>().join("\n")
}
