use cardinal_core::{edit, extra, shapes, DiagramKind, IconQuery, Point};
use gpui::{TestAppContext, VisualTestContext};

use crate::render::services;
use crate::shell::modal::tests::{settle, window};

fn place(
    cx: &mut VisualTestContext,
    workspace: &gpui::Entity<crate::workspace::Workspace>,
    at: Point,
) {
    let icon = services::find("aws/sqs").unwrap();
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| this.place_icon(icon.into(), at, window, cx));
    });
    settle(cx);
}

#[gpui::test]
fn dropping_an_icon_creates_a_labelled_node_in_edit(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| {
        this.open_blank(DiagramKind::SystemDesign, cx)
    });
    place(cx, &workspace, Point::new(400.0, 300.0));
    workspace.read_with(cx, |this, _| {
        let doc = this.doc().unwrap();
        let node = doc
            .diagram
            .elements
            .iter()
            .find(|e| e.extra.get(extra::ICON).map(String::as_str) == Some("aws/sqs"))
            .expect("the icon became a node");
        assert_eq!(node.text, "Amazon SQS");
        assert_eq!(doc.selection, [node.id]);
        assert_eq!(
            this.settings.recent_icons.first().map(String::as_str),
            Some("aws/sqs")
        );
        assert!(this.panes.text_draft.is_some());
    });
}

#[gpui::test]
fn an_icon_dropped_on_a_group_goes_inside_it(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| {
        this.open_blank(DiagramKind::SystemDesign, cx)
    });
    let group = workspace.update(cx, |this, _| {
        let doc = this.doc_mut().unwrap();
        let def = shapes::def("free_container").unwrap();
        let mut made = None;
        doc.edit("group", |diagram| {
            let id = edit::create_shape(diagram, def, Point::new(300.0, 300.0));
            if let Some(element) = diagram.get_mut(id) {
                element.container = true;
            }
            made = Some(id);
        });
        made.unwrap()
    });
    place(cx, &workspace, Point::new(300.0, 300.0));
    workspace.read_with(cx, |this, _| {
        let doc = this.doc().unwrap();
        let node = doc.diagram.get(doc.selection[0]).unwrap();
        assert_eq!(node.owner, Some(group));
    });
}

const SQUARE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>";

#[test]
fn an_svg_file_becomes_an_icon_named_after_its_stem() {
    let (name, svg) = super::read_custom_icon("Acme Billing.svg", SQUARE.into()).unwrap();
    assert_eq!(name, "Acme Billing");
    assert_eq!(svg, SQUARE);
}

#[test]
fn a_file_that_is_not_a_readable_svg_is_refused() {
    use cardinal_core::project::IconProblem;
    assert_eq!(
        super::read_custom_icon("notes.svg", b"plain text".to_vec()),
        Err(IconProblem::NotSvg)
    );
    assert_eq!(
        super::read_custom_icon("broken.svg", b"<svg".to_vec()),
        Err(IconProblem::NotSvg)
    );
}

#[test]
fn an_svg_file_over_the_limit_is_refused() {
    let big = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{}</svg>",
        " ".repeat(cardinal_core::project::MAX_ICON_BYTES)
    );
    assert_eq!(
        super::read_custom_icon("big.svg", big.into_bytes()),
        Err(cardinal_core::project::IconProblem::TooLarge)
    );
}

#[gpui::test]
fn imported_icons_join_the_project_and_answer_the_search(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| {
        this.open_blank(DiagramKind::SystemDesign, cx);
        this.add_custom_icons(
            vec![
                ("Billing.svg".into(), SQUARE.into()),
                ("billing.svg".into(), SQUARE.into()),
            ],
            cx,
        );
    });
    settle(cx);
    workspace.read_with(cx, |this, _| {
        let names: Vec<&str> = this
            .doc()
            .unwrap()
            .project_ref()
            .icons
            .iter()
            .map(|icon| icon.name.as_str())
            .collect();
        assert_eq!(names, ["Billing", "billing 2"]);
    });
    let hits = super::found_in_project(&IconQuery::new("billing"));
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].id(), "custom/Billing");
}
