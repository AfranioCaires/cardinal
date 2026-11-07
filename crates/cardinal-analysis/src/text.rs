//! Name helpers shared by validation and normalization.
//!
//! Comparison is accent- and case-insensitive ([`key`]), plural-insensitive for Portuguese and English names ([`singular_key`]), and fuzzy through [`levenshtein`]. [`is_reserved`] and [`is_portable`] judge whether a name is safe to use unchanged as an SQL identifier.

pub use cardinal_core::text::fold;

/// Canonical form for comparing names: accents folded, lowercased, and `_`, `-`, `.` and whitespace runs collapsed into single spaces.
///
/// # Examples
///
/// ```
/// use cardinal_analysis::text::key;
///
/// assert_eq!(key("  Natural_Persón "), "natural person");
/// ```
pub fn key(s: &str) -> String {
    let f = fold(s);
    let mut out = String::with_capacity(f.len());
    for w in f
        .split(|c: char| c.is_whitespace() || matches!(c, '_' | '-' | '.'))
        .filter(|w| !w.is_empty())
    {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// Strips a plural ending from one lowercase, folded word, using Portuguese rules (`ões`/`ães` to `ão`, `ais` to `al`, `ns` to `m`, ...) and falling back to dropping a trailing `s`.
///
/// Words of three letters or fewer, and words not ending in `s`, are returned unchanged. The rules are heuristics meant to make two spellings of one name compare equal, not to produce correct dictionary forms.
pub fn singular_word(w: &str) -> String {
    let n = w.chars().count();
    if n <= 3 || !w.ends_with('s') {
        return w.to_string();
    }
    for (suf, rep) in [
        ("oes", "ao"),
        ("aes", "ao"),
        ("ais", "al"),
        ("eis", "el"),
        ("ois", "ol"),
        ("uis", "ul"),
        ("ns", "m"),
        ("res", "r"),
        ("zes", "z"),
        ("ses", "s"),
        ("les", "l"),
    ] {
        if let Some(stem) = w.strip_suffix(suf) {
            if !stem.is_empty() {
                return format!("{stem}{rep}");
            }
        }
    }
    w[..w.len() - 1].to_string()
}

/// [`key`] with every word singularized, so `"Orders"` and `"order"` compare equal.
///
/// # Examples
///
/// ```
/// use cardinal_analysis::text::singular_key;
///
/// assert_eq!(singular_key("Orders"), "order");
/// assert_eq!(singular_key("Animais"), singular_key("Animal"));
/// ```
pub fn singular_key(s: &str) -> String {
    key(s)
        .split(' ')
        .map(singular_word)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Edit distance between `a` and `b`, counted in `char`s (insertions, deletions and substitutions).
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// SQL reserved words and common type names that make poor identifiers, uppercase.
///
/// The list must stay sorted: [`is_reserved`] uses binary search, and a test enforces the order.
pub const RESERVED: &[&str] = &[
    "ADD",
    "ALL",
    "ALTER",
    "AND",
    "ANY",
    "AS",
    "ASC",
    "BEGIN",
    "BETWEEN",
    "BIGINT",
    "BOOLEAN",
    "BOTH",
    "BY",
    "CASCADE",
    "CASE",
    "CAST",
    "CHAR",
    "CHARACTER",
    "CHECK",
    "COLUMN",
    "COMMENT",
    "COMMIT",
    "CONSTRAINT",
    "CREATE",
    "CROSS",
    "CURRENT",
    "CURRENT_DATE",
    "CURRENT_TIME",
    "CURRENT_TIMESTAMP",
    "CURRENT_USER",
    "DATABASE",
    "DATE",
    "DAY",
    "DECIMAL",
    "DECLARE",
    "DEFAULT",
    "DELETE",
    "DESC",
    "DISTINCT",
    "DOUBLE",
    "DROP",
    "ELSE",
    "END",
    "EXCEPT",
    "EXISTS",
    "FALSE",
    "FETCH",
    "FILE",
    "FLOAT",
    "FOR",
    "FOREIGN",
    "FROM",
    "FULL",
    "FUNCTION",
    "GRANT",
    "GROUP",
    "HAVING",
    "HOUR",
    "IN",
    "INDEX",
    "INNER",
    "INSERT",
    "INT",
    "INTEGER",
    "INTERSECT",
    "INTERVAL",
    "INTO",
    "IS",
    "JOIN",
    "KEY",
    "LEADING",
    "LEFT",
    "LEVEL",
    "LIKE",
    "LIMIT",
    "LOCK",
    "MINUTE",
    "MODE",
    "MONTH",
    "NATURAL",
    "NOT",
    "NULL",
    "NUMBER",
    "NUMERIC",
    "OF",
    "OFFSET",
    "ON",
    "OPTION",
    "OR",
    "ORDER",
    "OUTER",
    "PARTITION",
    "PRIMARY",
    "PROCEDURE",
    "RANGE",
    "REAL",
    "REFERENCES",
    "RENAME",
    "REVOKE",
    "RIGHT",
    "ROLLBACK",
    "ROW",
    "ROWS",
    "SCHEMA",
    "SECOND",
    "SELECT",
    "SESSION",
    "SET",
    "SIZE",
    "SMALLINT",
    "TABLE",
    "THEN",
    "TIME",
    "TIMESTAMP",
    "TO",
    "TRAILING",
    "TRIGGER",
    "TRUE",
    "UNION",
    "UNIQUE",
    "UPDATE",
    "USER",
    "USING",
    "VALUE",
    "VALUES",
    "VARCHAR",
    "VIEW",
    "WHEN",
    "WHERE",
    "WITH",
    "YEAR",
];

/// True when `name`, sanitized the way the SQL generator does and uppercased, is in [`RESERVED`].
pub fn is_reserved(name: &str) -> bool {
    let n = cardinal_core::convert::sanitize(name).to_uppercase();
    !n.is_empty() && RESERVED.binary_search(&n.as_str()).is_ok()
}

/// True when `name` is a plain identifier every SQL dialect accepts without quoting: ASCII letters, digits and `_`, not starting with a digit.
///
/// # Examples
///
/// ```
/// use cardinal_analysis::text::is_portable;
///
/// assert!(is_portable("birth_date"));
/// assert!(!is_portable("birth date"));
/// ```
pub fn is_portable(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty()
        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !n.starts_with(|c: char| c.is_ascii_digit())
}

/// `s` trimmed and wrapped in double quotes for use in a message, or the localized word for "unnamed" when it is blank.
pub fn quoted(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        cardinal_i18n::tr!("analysis.unnamed").into()
    } else {
        format!("\"{t}\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_list_is_sorted() {
        let mut v = RESERVED.to_vec();
        v.sort_unstable();
        assert_eq!(v, RESERVED);
        assert!(is_reserved("Order"));
        assert!(is_reserved("usér"));
        assert!(!is_reserved("Customer"));
    }

    #[test]
    fn folding_and_plurals() {
        assert_eq!(fold("Employé Ação"), "employe acao");
        assert_eq!(key("  Natural_Persón "), "natural person");
        assert_eq!(singular_key("Employés"), singular_key("employe"));
        assert_eq!(singular_key("Orders"), "order");
        assert_eq!(singular_key("Professores"), singular_key("Professor"));
        assert_eq!(singular_key("Itens"), singular_key("Item"));
        assert_eq!(singular_key("Animais"), singular_key("Animal"));
        assert_eq!(singular_key("Locações"), singular_key("Locação"));
        assert_eq!(singular_key("Mês"), singular_key("Meses"));
        assert_eq!(levenshtein("customer", "custmer"), 1);
        assert_eq!(levenshtein("", "abc"), 3);
    }

    #[test]
    fn portability() {
        assert!(is_portable("birth_date"));
        assert!(!is_portable("birth date"));
        assert!(!is_portable("Employé"));
        assert!(!is_portable("1a"));
        assert_eq!(quoted(" "), cardinal_i18n::tr!("analysis.unnamed"));
    }
}
