use cardinal_core::{edit, extra, DiagramKind, ElementKind, Point, Rect};
use gpui::{Modifiers, TestAppContext, VisualTestContext};

use super::InsertKind;
use crate::commands::Cmd;
use crate::shell::appmenu::Which;
use crate::shell::modal::tests::{settle, window};
use crate::workspace::Workspace;

fn blank(cx: &mut VisualTestContext, workspace: &gpui::Entity<Workspace>) {
    workspace.update(cx, |this, cx| this.open_blank(DiagramKind::Flowchart, cx));
    settle(cx);
}

fn count(cx: &mut VisualTestContext, workspace: &gpui::Entity<Workspace>) -> usize {
    workspace.read_with(cx, |this, _| {
        this.doc().map_or(0, |doc| doc.diagram.elements.len())
    })
}

#[gpui::test]
fn slash_on_an_empty_spot_opens_the_insert_menu_and_n_inserts_a_note(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    blank(cx, &workspace);
    let canvas = workspace.read_with(cx, |this, _| this.canvas_bounds.get());
    cx.simulate_mouse_move(canvas.center(), None, Modifiers::none());
    cx.update(|window, cx| {
        let focus = workspace.read(cx).canvas_focus.clone();
        focus.focus(window, cx);
    });
    cx.simulate_keystrokes("/");
    settle(cx);
    let open = workspace.read_with(cx, |this, _| this.app_menu.as_ref().map(|menu| menu.which));
    assert_eq!(open, Some(Which::Insert));
    let before = count(cx, &workspace);
    cx.simulate_keystrokes("n");
    settle(cx);
    assert_eq!(count(cx, &workspace), before + 1);
    let note = workspace.read_with(cx, |this, _| {
        this.doc()
            .and_then(|doc| doc.diagram.elements.last().map(|e| e.kind.clone()))
    });
    assert!(matches!(note, Some(ElementKind::Text)));
}

#[gpui::test]
fn the_legend_entry_lists_the_connection_kinds_of_the_diagram(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    blank(cx, &workspace);
    workspace.update(cx, |this, cx| {
        this.edit_doc("lines", cx, |diagram| {
            let a = diagram.add(ElementKind::Text, Rect::new(0.0, 0.0, 80.0, 30.0), "A");
            let b = diagram.add(ElementKind::Text, Rect::new(200.0, 0.0, 80.0, 30.0), "B");
            let line = edit::add_line(diagram, a, b, true);
            if let Some(ElementKind::Line(line)) = diagram.get_mut(line).map(|e| &mut e.kind) {
                line.dashed = true;
                line.line_end.arrow = true;
            }
        });
    });
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.run_cmd(Cmd::Insert(InsertKind::Legend, 400.0, 300.0), window, cx)
        });
    });
    let samples = workspace.read_with(cx, |this, _| {
        let doc = this.doc().unwrap();
        match &doc.diagram.get(doc.selection[0]).unwrap().kind {
            ElementKind::Legend { items } => items.iter().filter_map(|i| i.sample).count(),
            _ => 0,
        }
    });
    assert_eq!(samples, 1);
}

#[gpui::test]
fn the_code_entry_adds_a_code_block_tied_to_the_selected_element(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    blank(cx, &workspace);
    workspace.update(cx, |this, cx| {
        this.edit_doc("node", cx, |diagram| {
            diagram.add(ElementKind::Text, Rect::new(0.0, 0.0, 80.0, 30.0), "node");
        });
        let node = this.doc().unwrap().diagram.elements[0].id;
        this.doc_mut().unwrap().select(vec![node]);
    });
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.insert_code_block(Point::new(300.0, 100.0), window, cx)
        });
    });
    workspace.read_with(cx, |this, _| {
        let diagram = &this.doc().unwrap().diagram;
        assert!(diagram.elements.iter().any(|e| extra::is_code(&e.extra)));
        assert!(diagram.elements.iter().any(|e| e.line().is_some()));
    });
}
