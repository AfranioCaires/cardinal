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
pub fn key(name: &str) -> String {
    let text = fold(name);
    let mut out = String::with_capacity(text.len());
    for word in text
        .split(|c: char| c.is_whitespace() || matches!(c, '_' | '-' | '.'))
        .filter(|w| !w.is_empty())
    {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Strips a plural ending from one lowercase, folded word, using Portuguese rules (`ões`/`ães` to `ão`, `ais` to `al`, `ns` to `m`, ...) and falling back to dropping a trailing `s`.
///
/// Words of three letters or fewer, and words not ending in `s`, are returned unchanged. The rules are heuristics meant to make two spellings of one name compare equal, not to produce correct dictionary forms.
pub fn singular_word(text: &str) -> String {
    let count = text.chars().count();
    if count <= 3 || !text.ends_with('s') {
        return text.to_string();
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
        if let Some(stem) = text.strip_suffix(suf) {
            if !stem.is_empty() {
                return format!("{stem}{rep}");
            }
        }
    }
    text[..text.len() - 1].to_string()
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
pub fn singular_key(text: &str) -> String {
    key(text)
        .split(' ')
        .map(singular_word)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Edit distance between `from` and `to`, counted in `char`s (insertions, deletions and substitutions).
pub fn levenshtein(from: &str, to: &str) -> usize {
    let from: Vec<char> = from.chars().collect();
    let to: Vec<char> = to.chars().collect();
    let mut prev: Vec<usize> = (0..=to.len()).collect();
    let mut cur = vec![0; to.len() + 1];
    for i in 1..=from.len() {
        cur[0] = i;
        for j in 1..=to.len() {
            let cost = usize::from(from[i - 1] != to[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[to.len()]
}

/// True when `name`, sanitized the way the SQL generator does, is a word that makes a poor identifier in some dialect.
pub fn is_reserved(name: &str) -> bool {
    let text = cardinal_core::convert::sanitize(name).to_uppercase();
    !text.is_empty() && cardinal_sql::reserved_widely(&text)
}

pub use cardinal_sql::is_portable;

/// `name` trimmed and wrapped in double quotes for use in a message, or the localized word for "unnamed" when it is blank.
pub fn quoted(name: &str) -> String {
    let text = name.trim();
    if text.is_empty() {
        cardinal_i18n::tr!("analysis.unnamed").into()
    } else {
        format!("\"{text}\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_names() {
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
