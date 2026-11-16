use super::split::split;

#[test]
fn splits_respecting_quotes_comments_and_go() {
    let text = "CREATE TABLE a (x TEXT DEFAULT 'a;b'); -- c;\n/* d; */ CREATE TABLE b (y INT)\nGO\nSELECT $$;$$;";
    let c = split(text);
    assert_eq!(
        c.len(),
        3,
        "{:?}",
        c.iter().map(|c| &c.text).collect::<Vec<_>>()
    );
    assert_eq!(c[0].line, 1);
    assert!(c[1].text.ends_with("CREATE TABLE b (y INT)"));
    assert_eq!(c[2].text, "SELECT $$;$$");
    assert_eq!(c[2].line, 4);
}
