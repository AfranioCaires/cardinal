use cardinal_core::DiagramKind;
use gpui::TestAppContext;

use crate::panels::side::Side;
use crate::panels::text_sync::TextLanguage;
use crate::shell::modal::tests::{settle, window};
use crate::workspace::imports::ImportKind;

const FLOW: &str = "// flowchart-diagram\nStart > Check > Done\nCheck > Retry\n";

#[gpui::test]
fn pasting_eraser_code_draws_it_and_undo_in_the_toast_removes_it(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| this.open_blank(DiagramKind::Flowchart, cx));
    let expected = cardinal_interop::parse_eraser(FLOW)
        .unwrap()
        .diagram
        .elements
        .len();
    assert!(expected > 0);
    workspace.update(cx, |this, cx| this.paste_text(FLOW.to_string(), 0.0, cx));
    settle(cx);
    let (count, toast) = workspace.read_with(cx, |this, _| {
        (
            this.doc().unwrap().diagram.elements.len(),
            this.toast.as_ref().map(|t| (t.text.clone(), t.undoable)),
        )
    });
    assert_eq!(count, expected);
    let (text, undoable) = toast.expect("a toast says what was pasted");
    assert!(undoable);
    assert!(text.contains(&expected.to_string()), "{text}");
    let undo = cx
        .debug_bounds("toast-undo")
        .expect("the toast offers Undo");
    cx.simulate_click(undo.center(), gpui::Modifiers::none());
    settle(cx);
    let after = workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.elements.len());
    assert_eq!(after, 0);
}

#[gpui::test]
fn an_eraser_file_opens_in_a_tab_with_the_text_panel_showing_eraser_code(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| {
        this.import_bytes(
            ImportKind::Eraser,
            "flow.eraser",
            FLOW.as_bytes().to_vec(),
            cx,
        );
    });
    settle(cx);
    workspace.read_with(cx, |this, _| {
        assert_eq!(this.docs.len(), 1);
        assert!(matches!(this.side, Side::Text));
        let kind = this.doc().unwrap().diagram.kind;
        assert_eq!(this.text_language(kind), TextLanguage::Eraser);
    });
}

const PLANTUML: &str =
    "@startuml\nclass Pedido {\n  +id: int\n}\nclass Cliente\nCliente --> Pedido\n@enduml\n";

#[test]
fn pasted_text_is_read_by_the_format_its_content_shows_and_plain_text_by_none() {
    let brmodelo = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../cardinal-brmodelo/fixtures/rich.xml"),
    )
    .unwrap();
    let found = |text: &str| crate::formats::detect_pasted(text).map(|f| f.id().to_string());
    assert_eq!(found(PLANTUML).as_deref(), Some("plantuml"));
    assert_eq!(found(&brmodelo).as_deref(), Some("brmodelo"));
    for text in [
        "just a sentence about a diagram",
        "{\"name\": \"not a diagram\"}",
        "<p>some <b>html</b></p>",
        "<?xml version=\"1.0\"?><note>hi</note>",
        "",
    ] {
        assert_eq!(found(text), None, "{text}");
    }
}

#[gpui::test]
fn pasted_plantuml_takes_the_place_of_a_blank_tab(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| this.open_blank(DiagramKind::Flowchart, cx));
    workspace.update(cx, |this, cx| {
        this.paste_text(PLANTUML.to_string(), 0.0, cx)
    });
    settle(cx);
    workspace.read_with(cx, |this, _| {
        assert_eq!(this.docs.len(), 1, "the blank tab is replaced, not kept");
        let doc = this.doc().unwrap();
        assert_eq!(doc.diagram.kind, DiagramKind::Class);
        assert!(!doc.diagram.elements.is_empty());
        assert!(doc.dirty);
    });
}

#[gpui::test]
fn pasted_sql_beside_a_diagram_opens_a_new_tab_and_plain_text_opens_nothing(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| {
        this.open_blank(DiagramKind::Flowchart, cx);
        this.paste_text(FLOW.to_string(), 0.0, cx);
    });
    settle(cx);
    let sql = "CREATE TABLE cliente (id INT PRIMARY KEY, nome VARCHAR(80));";
    workspace.update(cx, |this, cx| this.paste_text(sql.to_string(), 0.0, cx));
    settle(cx);
    workspace.update(cx, |this, cx| {
        this.paste_text("uma frase qualquer".to_string(), 0.0, cx)
    });
    settle(cx);
    workspace.read_with(cx, |this, _| {
        assert_eq!(this.docs.len(), 2);
        assert_eq!(this.doc().unwrap().diagram.kind, DiagramKind::Logical);
    });
}

#[gpui::test]
fn duplicate_keeps_what_the_system_clipboard_held(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| this.open_blank(DiagramKind::Flowchart, cx));
    workspace.update(cx, |this, cx| this.paste_text(FLOW.to_string(), 0.0, cx));
    settle(cx);
    cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("kept".into())));
    let before = workspace.update(cx, |this, cx| {
        this.select_all(cx);
        this.doc().unwrap().diagram.elements.len()
    });
    workspace.update(cx, |this, cx| this.duplicate(cx));
    settle(cx);
    let after = workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.elements.len());
    assert!(after > before);
    let held = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(held.as_deref(), Some("kept"));
}
