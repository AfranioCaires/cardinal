use super::*;

fn kinds(text: &str, lang: Lang) -> Vec<(&str, Kind)> {
    spans(text, lang)
        .into_iter()
        .map(|(r, k)| (&text[r], k))
        .collect()
}

#[test]
fn mermaid_pieces() {
    let k = kinds(
        "erDiagram\n  %% note\n  A ||--o{ B : \"places\"\n  A {\n    varchar(80) name PK \"x\"\n  }\n",
        Lang::Mermaid,
    );
    assert_eq!(
        k,
        vec![
            ("erDiagram", Kind::Keyword),
            ("%% note", Kind::Comment),
            ("||--o{", Kind::Card),
            ("\"places\"", Kind::Str),
            ("varchar(80)", Kind::Type),
            ("PK", Kind::Key),
            ("\"x\"", Kind::Str),
        ]
    );
}

#[test]
fn dsl_pieces() {
    let k = kinds(
        "entity Customer { *Id: VARCHAR(10); Name: INT; separator; } // end\nrelationship Places (Customer (1,1), Order (0,n));",
        Lang::Model,
    );
    assert_eq!(
        k,
        vec![
            ("entity", Kind::Keyword),
            ("*", Kind::Key),
            ("VARCHAR(10)", Kind::Type),
            ("INT", Kind::Type),
            ("separator", Kind::Keyword),
            ("// end", Kind::Comment),
            ("relationship", Kind::Keyword),
            ("(1,1)", Kind::Card),
            ("(0,n)", Kind::Card),
        ]
    );
    assert_eq!(folds("a {\n b\n}\nc { }").len(), 1);
}

#[test]
fn sql_and_prisma_pieces() {
    let k = kinds(
        "-- tables\nCREATE TABLE \"Order\" (\n  id INT PRIMARY KEY,\n  name VARCHAR(80) DEFAULT 'it''s'\n);",
        Lang::Sql,
    );
    assert_eq!(
        k,
        vec![
            ("-- tables", Kind::Comment),
            ("CREATE", Kind::Keyword),
            ("TABLE", Kind::Keyword),
            ("INT", Kind::Type),
            ("PRIMARY", Kind::Key),
            ("KEY", Kind::Key),
            ("VARCHAR", Kind::Type),
            ("80", Kind::Card),
            ("DEFAULT", Kind::Keyword),
            ("'it''s'", Kind::Str),
        ]
    );
    let k = kinds(
        "model User {\n  id    Int     @id @default(autoincrement())\n  posts Post[]\n  @@map(\"users\")\n}",
        Lang::Prisma,
    );
    assert_eq!(
        k,
        vec![
            ("model", Kind::Keyword),
            ("Int", Kind::Type),
            ("@id", Kind::Key),
            ("@default", Kind::Key),
            ("Post[]", Kind::Type),
            ("@@map", Kind::Key),
            ("\"users\"", Kind::Str),
        ]
    );
}
