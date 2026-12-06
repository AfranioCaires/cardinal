use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;

use crate::shell::modal::tests::{settle, window};
use crate::workspace::imports::ImportKind;
use crate::workspace::Workspace;

fn dialog_open(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn import_mermaid(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, text: &str) {
    workspace.update(cx, |this, cx| {
        this.import_bytes(
            ImportKind::Mermaid,
            "plan.mmd",
            text.as_bytes().to_vec(),
            cx,
        );
    });
    settle(cx);
}

#[gpui::test]
fn opening_an_eraserdiagram_file_shows_the_unsupported_dialog(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| {
        let refused = this.refuse_unsupported_file("flow.eraserdiagram", || b"{}".to_vec(), cx);
        assert!(refused);
    });
    settle(cx);
    assert!(dialog_open(cx));
    let kind = workspace.read_with(cx, |this, _| {
        this.unsupported.as_ref().map(|found| found.kind.clone())
    });
    assert!(kind.is_some_and(|kind| kind.contains("flow.eraserdiagram")));
}

#[gpui::test]
fn an_unsupported_mermaid_gantt_shows_the_dialog_and_opens_no_document(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    import_mermaid(
        cx,
        &workspace,
        "gantt\n  title Plan\n  section A\n  Task :a1, 2024-01-01, 3d\n",
    );
    assert!(dialog_open(cx));
    assert_eq!(workspace.read_with(cx, |this, _| this.docs.len()), 0);
}

#[gpui::test]
fn a_supported_mermaid_flowchart_does_not_show_the_dialog(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    import_mermaid(cx, &workspace, "flowchart LR\n  A --> B\n");
    assert!(!dialog_open(cx));
    assert_eq!(workspace.read_with(cx, |this, _| this.docs.len()), 1);
}

#[gpui::test]
fn open_as_text_opens_the_raw_text_as_a_document(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    import_mermaid(cx, &workspace, "pie title Pets\n  \"Dogs\" : 3\n");
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| this.open_unsupported_as_text(window, cx));
    });
    settle(cx);
    assert!(!dialog_open(cx));
    let text = workspace.read_with(cx, |this, _| {
        this.doc()
            .and_then(|doc| doc.paper())
            .and_then(|paper| paper.blocks.first())
            .map(|block| format!("{:?}", block.kind))
    });
    assert!(text.is_some_and(|text| text.contains("pie title Pets")));
}
