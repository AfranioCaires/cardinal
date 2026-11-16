use super::*;

#[test]
fn strings_are_winansi_and_escaped() {
    assert_eq!(pdf_string("a(b)"), b"(a\\(b\\))".to_vec());
    assert_eq!(pdf_string("Ação"), vec![b'(', b'A', 0xE7, 0xE3, b'o', b')']);
    assert_eq!(pdf_string("x→y"), b"(x?y)".to_vec());
}

#[test]
fn widths_follow_helvetica() {
    assert_eq!(Font::Regular.text_width("i", 1000.0), 222.0);
    assert_eq!(Font::Regular.text_width("ã", 10.0), 5.56);
    assert_eq!(Font::Mono.text_width("abc", 10.0), 18.0);
}

#[test]
fn writes_a_valid_skeleton() {
    let bytes = include_bytes!("../../../../cardinal-brmodelo/fixtures/rich.brM3");
    let diagram = cardinal_brmodelo::open(bytes, "rich")
        .expect("fixture")
        .diagram;
    let bytes = pdf(&diagram);
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.starts_with("%PDF-1.4"));
    assert!(text.trim_end().ends_with("%%EOF"));
    let at: usize = text
        .rsplit("startxref\n")
        .next()
        .and_then(|s| s.lines().next())
        .and_then(|s| s.parse().ok())
        .unwrap();
    assert!(bytes[at..].starts_with(b"xref"));
    assert!(text.contains("/BaseFont /Helvetica"));
}
