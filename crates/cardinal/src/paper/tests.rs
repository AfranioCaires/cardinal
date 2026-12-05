use cardinal_core::paper::{edit, BlockKind, Paper};
use cardinal_core::project::{ModelId, Project};
use gpui::{Entity, TestAppContext, VisualTestContext};

use crate::doc::Document;
use crate::shell::modal::tests::{settle, window};
use crate::workspace::Workspace;

/// Opens a document whose project holds one paper with one paragraph of `text`.
fn open_paper(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, text: &str) {
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    edit::insert_block(&mut paper, None, BlockKind::paragraph(text));
    let mut project = Project::new("Notes");
    project.papers.push(paper);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            let doc = Document::from_project(this.new_doc_id(), project);
            this.add_doc(doc, cx);
            this.open_paper(&ModelId("m1".into()), cx);
        })
    });
    settle(cx);
}

fn texts(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> Vec<String> {
    workspace.read_with(cx, |this, _| {
        this.doc()
            .and_then(|d| d.paper())
            .map(|p| {
                p.blocks
                    .iter()
                    .map(|b| match &b.kind {
                        BlockKind::Divider => "---".to_string(),
                        kind => kind.text().unwrap_or_default().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Starts writing the first block with the caret at `caret`.
fn write_first(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, caret: usize) {
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            let first = this
                .doc()
                .and_then(|d| d.paper())
                .and_then(|p| p.blocks.first())
                .map(|b| b.id);
            if let Some(first) = first {
                this.paper_edit_block(first, Some(caret), window, cx);
            }
        })
    });
    settle(cx);
}

#[gpui::test]
fn enter_splits_the_block_at_the_caret_and_undo_joins_it_again(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Hello world");
    write_first(cx, &workspace, 5);
    let used =
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.paper_enter(window, cx)));
    settle(cx);
    assert!(used);
    assert_eq!(texts(cx, &workspace), ["Hello", " world"]);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Hello world"]);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(true, cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Hello", " world"]);
}

#[gpui::test]
fn the_slash_menu_filters_and_inserts_the_chosen_block(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "");
    write_first(cx, &workspace, 0);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.paper
                .input
                .update(cx, |state, cx| state.set_value("/divi", window, cx));
            this.paper_text_changed(window, cx);
        })
    });
    settle(cx);
    let shown = workspace.read_with(cx, |this, _| this.slash_items());
    assert_eq!(shown, [super::editor::SlashItem::Divider]);
    cx.update(|window, cx| workspace.update(cx, |this, cx| this.paper_enter(window, cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["---", ""]);
    assert!(workspace.read_with(cx, |this, _| this.paper.slash.is_none()));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace), [""]);
}

#[gpui::test]
fn typing_is_one_undo_step_and_backspace_at_the_start_joins_blocks(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "One");
    write_first(cx, &workspace, 3);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.paper
                .input
                .update(cx, |state, cx| state.set_value("One two", window, cx));
            this.paper_text_changed(window, cx);
            this.paper_commit(cx);
        })
    });
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["One two"]);
    write_first(cx, &workspace, 3);
    cx.update(|window, cx| workspace.update(cx, |this, cx| this.paper_enter(window, cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["One", " two"]);
    let used =
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.paper_backspace(window, cx)));
    settle(cx);
    assert!(used);
    assert_eq!(texts(cx, &workspace), ["One two"]);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["One"]);
}
