use super::*;

#[test]
fn initials_of_names() {
    assert_eq!(initials("Ana Maria Souza"), "AS");
    assert_eq!(initials("prof"), "P");
    assert_eq!(initials("  "), "?");
    assert_eq!(initials("élcio"), "É");
}

#[test]
fn cards_stay_inside_the_canvas() {
    assert_eq!(
        card_origin(100.0, 200.0, 1000.0, 800.0, 200.0),
        (134.0, 174.0)
    );
    let (left, _) = card_origin(900.0, 200.0, 1000.0, 800.0, 200.0);
    assert!(left + CARD_W <= 900.0);
    let (_, top) = card_origin(100.0, 790.0, 1000.0, 800.0, 200.0);
    assert!(top + 200.0 <= 792.0);
}
