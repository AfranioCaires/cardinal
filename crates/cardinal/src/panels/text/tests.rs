use gpui::TestAppContext;

use crate::shell::modal::tests::{settle, window};
use crate::workspace::imports::ImportKind;

const FLOW: &str = "// flowchart-diagram\nStart > Check\n";

#[gpui::test]
fn the_text_panel_writes_eraser_code_and_applies_it_back(cx: &mut TestAppContext) {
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
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| this.sync_dsl(true, window, cx));
    });
    let written = workspace.read_with(cx, |this, cx| this.panes.dsl_input.read(cx).value());
    assert!(
        written.contains("Start") && written.contains("Check"),
        "{written}"
    );
    let before = workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.elements.len());
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            let longer = format!("{written}Check > Done\n");
            this.panes
                .dsl_input
                .update(cx, |input, cx| input.set_value(longer, window, cx));
            this.apply_dsl(window, cx);
        });
    });
    let after = workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.elements.len());
    assert!(after > before);
}
