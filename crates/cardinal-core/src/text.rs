//! Accent-insensitive text helpers used by search and by name matching.
//!
//! Only the Latin letters common in Portuguese, Spanish and French are folded.

const BASES: [(&str, char); 16] = [
    ("áàâãäå", 'a'),
    ("ÁÀÂÃÄÅ", 'A'),
    ("éèêë", 'e'),
    ("ÉÈÊË", 'E'),
    ("íìîï", 'i'),
    ("ÍÌÎÏ", 'I'),
    ("óòôõö", 'o'),
    ("ÓÒÔÕÖ", 'O'),
    ("úùûü", 'u'),
    ("ÚÙÛÜ", 'U'),
    ("ç", 'c'),
    ("Ç", 'C'),
    ("ñ", 'n'),
    ("Ñ", 'N'),
    ("ýÿ", 'y'),
    ("Ý", 'Y'),
];

/// The unaccented form of `c`, keeping case; characters with no entry (such as `ß`) are returned unchanged.
pub fn base_letter(c: char) -> char {
    if c.is_ascii() {
        return c;
    }
    BASES
        .iter()
        .find(|(set, _)| set.contains(c))
        .map_or(c, |(_, base)| *base)
}

/// Lowercases `s` and strips accents so strings compare equal regardless of both.
///
/// # Examples
///
/// ```
/// assert_eq!(cardinal_core::text::fold("Ligação"), "ligacao");
/// ```
pub fn fold(s: &str) -> String {
    s.chars()
        .map(base_letter)
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_fold_to_lowercase_ascii() {
        assert_eq!(fold("Ligação Ñandú ÿ"), "ligacao nandu y");
        assert_eq!(base_letter('Ã'), 'A');
        assert_eq!(base_letter('ß'), 'ß');
    }
}
