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
