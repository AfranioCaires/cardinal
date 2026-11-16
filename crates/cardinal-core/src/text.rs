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

/// The unaccented form of `character`, keeping case; characters with no entry (such as `ß`) are returned unchanged.
pub fn base_letter(character: char) -> char {
    if character.is_ascii() {
        return character;
    }
    BASES
        .iter()
        .find(|(set, _)| set.contains(character))
        .map_or(character, |(_, base)| *base)
}

/// Lowercases `text` and strips accents so strings compare equal regardless of both.
///
/// # Examples
///
/// ```
/// assert_eq!(cardinal_core::text::fold("Ligação"), "ligacao");
/// ```
pub fn fold(text: &str) -> String {
    text.chars()
        .map(base_letter)
        .flat_map(char::to_lowercase)
        .collect()
}

/// `text` with every occurrence of `find` replaced by `with`, matching regardless of case and accents, or `None` when
/// `find` is empty or doesn't occur. Occurrences don't overlap and are taken from the left.
///
/// # Examples
///
/// ```
/// use cardinal_core::text::replace_folded;
/// assert_eq!(replace_folded("Pedido de Ação", "acao", "Venda").as_deref(), Some("Pedido de Venda"));
/// ```
pub fn replace_folded(text: &str, find: &str, with: &str) -> Option<String> {
    let needle: Vec<char> = fold(find).chars().collect();
    if needle.is_empty() {
        return None;
    }
    let mut folded = Vec::new();
    let mut origin = Vec::new();
    for (at, character) in text.char_indices() {
        for lower in fold(character.encode_utf8(&mut [0; 4])).chars() {
            folded.push(lower);
            origin.push(at);
        }
    }
    let mut out = String::new();
    let (mut copied, mut i, mut any) = (0, 0, false);
    while i + needle.len() <= folded.len() {
        let starts_char = i == 0 || origin[i] != origin[i - 1];
        let ends_char = origin.get(i + needle.len()) != origin.get(i + needle.len() - 1);
        if starts_char && ends_char && folded[i..i + needle.len()] == needle[..] {
            let end = origin.get(i + needle.len()).copied().unwrap_or(text.len());
            out.push_str(&text[copied..origin[i]]);
            out.push_str(with);
            copied = end;
            i += needle.len();
            any = true;
            continue;
        }
        i += 1;
    }
    out.push_str(&text[copied..]);
    any.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_ignores_case_and_accents_and_keeps_the_rest() {
        assert_eq!(
            replace_folded("Cliente, CLIENTE e clientê", "cliente", "Comprador").as_deref(),
            Some("Comprador, Comprador e Comprador")
        );
        assert_eq!(replace_folded("Ação", "ÇÃ", "x").as_deref(), Some("Axo"));
        assert_eq!(replace_folded("aaa", "aa", "b").as_deref(), Some("ba"));
        assert_eq!(replace_folded("Pedido", "item", "x"), None);
        assert_eq!(replace_folded("Pedido", "", "x"), None);
    }

    #[test]
    fn accents_fold_to_lowercase_ascii() {
        assert_eq!(fold("Ligação Ñandú ÿ"), "ligacao nandu y");
        assert_eq!(base_letter('Ã'), 'A');
        assert_eq!(base_letter('ß'), 'ß');
    }
}
