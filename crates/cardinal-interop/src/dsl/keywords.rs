//! Keyword aliases for the text format: Portuguese and a few English synonyms map to one canonical English keyword.

use super::lex::norm;

/// Portuguese keywords (accent-free, lowercase) and the English keyword each one stands for.
const PORTUGUESE: &[(&str, &str)] = &[
    ("alterar", "update"),
    ("ao", "on"),
    ("apagar", "delete"),
    ("associativa", "associative"),
    ("atributo", "attribute"),
    ("atualizar", "update"),
    ("autor", "author"),
    ("autores", "author"),
    ("cardinalidade", "cardinality"),
    ("como", "as"),
    ("compartilhada", "overlapping"),
    ("complemento", "complement"),
    ("conceitual", "conceptual"),
    ("cor", "color"),
    ("de", "of"),
    ("descricao", "description"),
    ("dicionario", "description"),
    ("disjunta", "exclusive"),
    ("em", "of"),
    ("entidade", "entity"),
    ("especializacao", "specialization"),
    ("excluir", "delete"),
    ("exclusiva", "exclusive"),
    ("explicitas", "explicit"),
    ("legenda", "legend"),
    ("ligacao", "link"),
    ("logico", "logical"),
    ("modelo", "model"),
    ("naoexclusiva", "overlapping"),
    ("nome", "name"),
    ("nota", "note"),
    ("observacao", "note"),
    ("parcial", "partial"),
    ("relacao", "relationship"),
    ("relacionamento", "relationship"),
    ("restricoes", "constraints"),
    ("rotulo", "label"),
    ("sem", "no"),
    ("separador", "separator"),
    ("sobreposta", "overlapping"),
    ("tabela", "table"),
    ("texto", "text"),
    ("titulo", "title"),
    ("uniao", "union"),
    ("unica", "unique"),
    ("unico", "unique"),
];

/// English synonyms that map to the canonical keyword.
const ENGLISH: &[(&str, &str)] = &[
    ("authors", "author"),
    ("disjoint", "exclusive"),
    ("in", "of"),
    ("notes", "note"),
    ("shared", "overlapping"),
];

/// Returns the canonical English keyword for `word`, ignoring case and accents.
///
/// A word that is not a keyword comes back normalized (lowercase, no accents), so callers compare the result to the
/// canonical spelling and treat anything else as a name.
pub fn keyword(word: &str) -> String {
    let text = norm(word);
    PORTUGUESE
        .iter()
        .chain(ENGLISH)
        .find(|(alias, _)| *alias == text)
        .map_or(text, |(_, canonical)| canonical.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_and_accented_words_map_to_english() {
        assert_eq!(keyword("Relacionamento"), "relationship");
        assert_eq!(keyword("Ligação"), "link");
        assert_eq!(keyword("especialização"), "specialization");
        assert_eq!(keyword("Entity"), "entity");
        assert_eq!(keyword("Cliente"), "cliente");
    }
}
