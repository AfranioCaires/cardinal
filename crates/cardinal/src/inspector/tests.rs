use super::*;
use crate::shell::modal::tests::{settle, window};
use cardinal_core::geom::Rect;
use cardinal_core::{Diagram, DiagramKind};
use gpui::{Focusable, TestAppContext, VisualTestContext};

const SHOP: &str = r#"
model logical "Shop"

table Customer {
  Id: INT pk;
  Name: VARCHAR(80);
}
"#;

fn open(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, diagram: Diagram) {
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            let id = this.new_doc_id();
            this.add_doc(Document::new(id, diagram), cx);
            this.settings.side_hidden = false;
        })
    });
    settle(cx);
}

fn select(
    cx: &mut VisualTestContext,
    workspace: &Entity<Workspace>,
    text: &str,
    field: Option<usize>,
) -> ElementId {
    let id = workspace.update(cx, |this, _| {
        let doc = this.doc_mut().expect("a document is open");
        let id = doc
            .diagram
            .elements
            .iter()
            .find(|e| e.text == text)
            .map(|e| e.id)
            .expect("the element exists");
        doc.select(vec![id]);
        doc.field = field.map(|i| (id, i));
        id
    });
    settle(cx);
    id
}

fn table_diagram() -> Diagram {
    cardinal_interop::dsl::parse(SHOP)
        .expect("the model parses")
        .diagram
}

fn focus(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, target: Editing) {
    cx.update(|window, cx| {
        window.activate_window();
        workspace.update(cx, |this, cx| {
            let inspector = &this.inspector;
            match target {
                Editing::Key(key) => inspector.inputs[&key].update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                }),
                Editing::Area(area) => {
                    inspector.areas[&area].update(cx, |s, cx| s.focus(window, cx))
                }
                Editing::Rotation => inspector.rotation.update(cx, |s, cx| s.focus(window, cx)),
            }
        })
    });
    settle(cx);
}

#[gpui::test]
fn arrow_keys_step_the_rotation_and_commit_one_undo_step(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let mut diagram = Diagram::new(DiagramKind::Excalidraw, "board");
    diagram.add(
        cardinal_core::ElementKind::Shape {
            shape: "sketch_rectangle".into(),
        },
        Rect::new(10.0, 10.0, 80.0, 40.0),
        "Box",
    );
    open(cx, &workspace, diagram);
    let id = select(cx, &workspace, "Box", None);
    focus(cx, &workspace, Editing::Rotation);
    cx.simulate_keystrokes("up");
    settle(cx);
    let angle = |cx: &mut VisualTestContext| {
        workspace.update(cx, |this, _| {
            this.doc()
                .and_then(|d| d.diagram.get(id))
                .map(|e| e.rotation)
        })
    };
    assert_eq!(angle(cx), Some(15.0));
    workspace.update(cx, |this, _| {
        let doc = this.doc_mut().expect("a document is open");
        assert!(doc.undo().is_some(), "the step is in the history");
    });
    assert_eq!(angle(cx), Some(0.0), "one undo undoes the whole step");
}

#[gpui::test]
fn typing_in_the_type_box_filters_the_suggestions_and_enter_picks_one(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open(cx, &workspace, table_diagram());
    select(cx, &workspace, "Customer", Some(1));
    focus(cx, &workspace, Editing::Key(Key::FieldType));
    cx.simulate_input("timest");
    settle(cx);
    cx.simulate_keystrokes("down enter");
    settle(cx);
    let data_type = workspace.update(cx, |this, _| {
        let doc = this.doc().expect("a document is open");
        doc.diagram
            .elements
            .iter()
            .find_map(|e| e.table())
            .and_then(|t| t.fields.get(1))
            .map(|f| f.data_type.clone())
    });
    assert_eq!(data_type.as_deref(), Some("TIMESTAMP"));
}

#[gpui::test]
fn escape_puts_back_the_text_the_box_had_when_it_got_focus(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open(cx, &workspace, table_diagram());
    select(cx, &workspace, "Customer", Some(1));
    focus(cx, &workspace, Editing::Key(Key::FieldName));
    cx.simulate_input("Surname");
    settle(cx);
    let name = |cx: &mut VisualTestContext| {
        workspace.update(cx, |this, _| {
            let doc = this.doc().expect("a document is open");
            doc.diagram
                .elements
                .iter()
                .find_map(|e| e.table())
                .and_then(|t| t.fields.get(1))
                .map(|f| f.name.clone())
        })
    };
    assert_eq!(name(cx).as_deref(), Some("Surname"));
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(name(cx).as_deref(), Some("Name"));
}

#[gpui::test]
fn tab_walks_the_inspector_of_a_table_from_top_to_bottom(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open(cx, &workspace, table_diagram());
    select(cx, &workspace, "Customer", Some(1));
    focus(cx, &workspace, Editing::Key(Key::Name));
    let mut order = vec![Editing::Key(Key::Name)];
    for _ in 0..40 {
        let reached = cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
            let inspector = &workspace.read(cx).inspector;
            [Key::FieldName, Key::FieldType, Key::FieldComp]
                .into_iter()
                .find(|key| inspector.inputs[key].focus_handle(cx).is_focused(window))
        });
        if let Some(key) = reached {
            order.push(Editing::Key(key));
        }
    }
    let at = |key: Key| order.iter().position(|e| *e == Editing::Key(key));
    let (name, field_name, field_type, constraints) = (
        at(Key::Name),
        at(Key::FieldName),
        at(Key::FieldType),
        at(Key::FieldComp),
    );
    assert!(name < field_name, "the table name comes before the field");
    assert!(
        field_name < field_type,
        "the field name comes before its type"
    );
    assert!(
        field_type < constraints,
        "the type comes before the constraints"
    );
    assert!(constraints.is_some(), "Tab reaches every box of the field");
}

fn legend_diagram() -> (Diagram, ElementId) {
    use cardinal_core::edit::{add_legend, add_line};
    use cardinal_core::{ElementKind, Point};
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Flow");
    let a = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 80.0, 40.0), "A");
    let b = diagram.add(ElementKind::Entity, Rect::new(200.0, 0.0, 80.0, 40.0), "B");
    add_line(&mut diagram, a, b, true);
    let legend = add_legend(&mut diagram, Point::new(0.0, 200.0));
    (diagram, legend)
}

fn legend_items(
    cx: &mut VisualTestContext,
    workspace: &Entity<Workspace>,
    legend: ElementId,
) -> Vec<cardinal_core::LegendItem> {
    workspace.update(cx, |this, _| {
        match this
            .doc()
            .and_then(|d| d.diagram.get(legend))
            .map(|e| &e.kind)
        {
            Some(cardinal_core::ElementKind::Legend { items }) => items.clone(),
            _ => Vec::new(),
        }
    })
}

#[gpui::test]
fn renaming_a_legend_entry_in_the_inspector_survives_updating_from_the_diagram(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    let (diagram, legend) = legend_diagram();
    open(cx, &workspace, diagram);
    workspace.update(cx, |this, _| {
        let doc = this.doc_mut().expect("a document is open");
        doc.select(vec![legend]);
        doc.field = Some((legend, 0));
    });
    settle(cx);
    focus(cx, &workspace, Editing::Key(Key::FieldName));
    cx.simulate_input("Sync");
    settle(cx);
    let items = legend_items(cx, &workspace, legend);
    assert_eq!(items.first().map(|i| i.text.as_str()), Some("Sync"));
    assert!(items.first().is_some_and(|i| i.edited));
    workspace.update(cx, |this, _| {
        this.doc_mut()
            .expect("a document is open")
            .edit("refresh", |d| {
                cardinal_core::edit::refresh_legend(d, legend)
            });
    });
    settle(cx);
    let items = legend_items(cx, &workspace, legend);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text, "Sync");
}

#[gpui::test]
fn legend_entries_are_added_reordered_and_deleted_as_undoable_steps(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let (diagram, legend) = legend_diagram();
    open(cx, &workspace, diagram);
    workspace.update(cx, |this, _| {
        this.doc_mut()
            .expect("a document is open")
            .select(vec![legend]);
    });
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.add_legend_entry(legend, cardinal_core::edit::LegendSwatch::Color, window, cx);
        })
    });
    settle(cx);
    assert_eq!(legend_items(cx, &workspace, legend).len(), 2);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.move_legend_entry(legend, 1, 0, cx)));
    settle(cx);
    assert!(legend_items(cx, &workspace, legend)[0].color.is_some());
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.remove_legend_entry(legend, 0, cx)));
    settle(cx);
    assert_eq!(legend_items(cx, &workspace, legend).len(), 1);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(legend_items(cx, &workspace, legend).len(), 2);
}

#[gpui::test]
fn an_unset_color_shows_the_drawn_color_so_hovering_the_palette_keeps_its_size(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    open(cx, &workspace, table_diagram());
    select(cx, &workspace, "Customer", None);
    workspace.update(cx, |this, cx| {
        let fill = &this.inspector.colors[&colors::Slot::Fill];
        let state = fill.read(cx);
        assert!(
            state.preview().is_some(),
            "a picker without a preview grows a row on hover"
        );
        assert_eq!(state.value(), state.preview());
    });
}
