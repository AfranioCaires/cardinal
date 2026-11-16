use super::split::split;

#[test]
fn splits_respecting_quotes_comments_and_go() {
    let text = "CREATE TABLE a (x TEXT DEFAULT 'a;b'); -- c;\n/* d; */ CREATE TABLE b (y INT)\nGO\nSELECT $$;$$;";
    let chunks = split(text);
    assert_eq!(
        chunks.len(),
        3,
        "{:?}",
        chunks.iter().map(|c| &c.text).collect::<Vec<_>>()
    );
    assert_eq!(chunks[0].line, 1);
    assert!(chunks[1].text.ends_with("CREATE TABLE b (y INT)"));
    assert_eq!(chunks[2].text, "SELECT $$;$$");
    assert_eq!(chunks[2].line, 4);
}
