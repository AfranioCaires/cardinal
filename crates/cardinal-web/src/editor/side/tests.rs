use cardinal_core::project::Project;
use cardinal_core::{format as file, Diagram, DiagramKind, Point};

use super::*;
use crate::editor::Keys;

const SIZE: (f32, f32) = (1100.0, 800.0);

/// A flowchart of "Conferir" linked to "Enviar", with "Conferir" selected, at 100%.
fn board() -> Board {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Pedidos");
    let process = cardinal_core::shapes::def("flow_process").unwrap();
    let mut ids = Vec::new();
    for (text, x) in [("Conferir", 0.0), ("Enviar", 300.0)] {
        let id = edit::create_shape(&mut diagram, process, Point::new(x, 0.0));
        diagram.get_mut(id).unwrap().text = text.to_string();
        ids.push(id);
    }
    edit::connect(&mut diagram, ids[0], ids[1]).unwrap();
    let bytes = file::write(&Project::single(diagram)).unwrap().into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room(SIZE, (0.0, 0.0));
    board.doc.zoom = 1.0;
    board.doc.ox = 200.0;
    board.doc.oy = 300.0;
    let first = id_of(&board, "Conferir");
    board.doc.select(vec![first]);
    board
}

fn id_of(board: &Board, text: &str) -> ElementId {
    board
        .doc
        .diagram
        .elements
        .iter()
        .find(|e| e.text == text)
        .unwrap()
        .id
}

#[test]
fn the_bar_sits_on_the_selection_and_offers_what_it_takes() {
    let mut board = board();
    let bar = board.bar().unwrap();
    let first = board.first().unwrap();
    let on = board.on_canvas_rect(layout::drawn_bounds(first));
    assert_eq!((bar.x, bar.y, bar.w), (on.x, on.y, on.w));
    assert!(bar.offer.fill && bar.offer.looks && !bar.offer.line);
    assert!(!bar.look.as_ref().unwrap().bold);
    assert!(board.set("bold", ""));
    assert!(board.bar().unwrap().look.unwrap().bold);
    assert!(board.set("look", "1"));
    let bar = board.bar().unwrap();
    assert_eq!(bar.fill.as_deref(), Some("#D5E8D4"));
    assert!(board.set("formatColor", "#b85450"));
    assert_eq!(
        board.bar().unwrap().look.unwrap().color.as_deref(),
        Some("#B85450")
    );
    board.select_none();
    assert!(board.bar().is_none());
    assert_eq!(palettes().looks.len(), LOOKS.len());
}

#[test]
fn lines_take_their_width_dash_and_arrow() {
    let mut board = board();
    let line = board
        .doc
        .diagram
        .elements
        .iter()
        .find(|e| e.line().is_some())
        .unwrap()
        .id;
    board.doc.select(vec![line]);
    assert!(board.bar().unwrap().offer.line);
    assert!(board.set("lineWidth", "3"));
    assert!(board.set("dashed", "true"));
    assert!(board.set("arrow", "false"));
    let bar = board.bar().unwrap();
    assert_eq!(
        (bar.line_width, bar.dashed, bar.arrow),
        (Some(3), true, false)
    );
}

#[test]
fn the_inspector_shows_colours_neighbours_and_links() {
    let mut board = board();
    let sections = board.sections(false).unwrap();
    assert_eq!(sections.colors.len(), 3);
    assert!(sections.colors.iter().all(|slot| slot.value.is_none()));
    assert!(sections.colors[0].shown.starts_with('#'));
    assert_eq!(sections.linked.len(), 1);
    assert!(sections.linked[0].label.ends_with("Enviar"));
    assert_eq!(sections.container, Some(false));
    assert_eq!(sections.link_targets.len(), 2);
    assert_eq!(sections.link_chosen, 0);
    assert!(board.set("linkTarget", "1"));
    let sections = board.sections(false).unwrap();
    assert_eq!(sections.link_chosen, 1);
    assert_eq!(sections.link_parts.len(), 2);
    assert!(board.set("linkPart", "1"));
    assert_eq!(board.sections(false).unwrap().link_part, 1);
    assert!(board.set("container", "true"));
    assert_eq!(board.sections(false).unwrap().container, Some(true));
}

#[test]
fn the_diagram_keeps_its_own_properties() {
    let mut board = board();
    board.select_none();
    assert!(board.set("diagramName", "Entregas"));
    assert!(board.set("author", "Ana"));
    assert!(board.set("sketch", "true"));
    let props = board.diagram_props();
    let kind = board.doc.diagram.kind.label().to_lowercase();
    assert!(props.title.contains(&kind), "{}", props.title);
    assert_eq!(
        (props.name.as_str(), props.author.as_str()),
        ("Entregas", "Ana")
    );
    assert_eq!(props.sketch, Some(true));
    assert_eq!(props.sql, None);
    assert_eq!(props.content.iter().map(|c| c.1).sum::<usize>(), 2);
}

#[test]
fn the_menu_turns_locks_and_copies_styles() {
    let mut board = board();
    let first = id_of(&board, "Conferir");
    let menu = board.menu();
    assert!(menu.turns && !menu.locked && !menu.style_copied && menu.quick);
    assert!(
        menu.links.is_empty(),
        "a diagram alone in its project links nowhere but itself"
    );
    board.command("rotateRight", "");
    assert_eq!(board.doc.diagram.get(first).unwrap().rotation, 90.0);
    board.command("straighten", "");
    assert_eq!(board.doc.diagram.get(first).unwrap().rotation, 0.0);
    board.set("look", "4");
    board.command("copyStyle", "");
    assert!(board.menu().style_copied);
    let second = id_of(&board, "Enviar");
    board.doc.select(vec![second]);
    board.command("pasteStyle", "");
    assert_eq!(
        board.doc.diagram.get(second).unwrap().style.fill,
        board.doc.diagram.get(first).unwrap().style.fill
    );
    board.command("lock", "");
    assert!(board.doc.diagram.get(second).unwrap().locked);
    assert!(board.doc.selection.is_empty());
    assert!(board.menu().any_locked);
    board.command("unlockAll", "");
    assert!(!board.menu().any_locked);
}

#[test]
fn the_selection_copies_for_other_tools_and_the_library() {
    let mut board = board();
    let drawio = board.command("copyDrawio", "").unwrap();
    assert!(drawio.contains("mxGraphModel") && drawio.contains("Conferir"));
    let excalidraw = board.command("copyExcalidraw", "").unwrap();
    assert!(excalidraw.contains("excalidraw/clipboard"));
    let svg = board.command("svg", "").unwrap();
    assert!(svg.starts_with("<svg") || svg.starts_with("<?xml"));
    assert!(svg.contains("Conferir") && !svg.contains("Enviar"));
    let item: Item = serde_json::from_str(&board.command("libraryItem", "3").unwrap()).unwrap();
    assert_eq!(item.name, "Conferir");
}

#[test]
fn a_view_of_the_selection_is_made_and_shown() {
    let mut board = board();
    board.command("newView", "");
    assert_eq!(board.doc.view.as_deref(), Some("v1"));
}

#[test]
fn connect_arms_a_link_and_links_open_or_go_out() {
    let mut board = board();
    board.command("connect", "");
    assert!(matches!(board.desk.drag, Drag::Link { armed: true, .. }));
    board.desk.drag = Drag::None;
    board.set("link", "example.com");
    assert_eq!(
        board.command("openLink", "").as_deref(),
        Some("https://example.com")
    );
    board.command("removeLink", "");
    assert!(board.first().unwrap().link.is_empty());
    let second = id_of(&board, "Enviar");
    board.command("select", &second.0.to_string());
    assert_eq!(board.doc.selection, vec![second]);
}

#[test]
fn snapping_can_be_switched_off_and_the_minimap_follows_the_view() {
    let mut board = board();
    assert!(board.snaps());
    board.toggle_snap();
    assert!(!board.snaps());
    let first = id_of(&board, "Conferir");
    let before = board.doc.diagram.get(first).unwrap().bounds;
    let on = board.on_canvas_rect(layout::drawn_bounds(board.first().unwrap()));
    let (x, y) = (on.x + on.w / 2.0, on.y + on.h / 2.0);
    board.press(x, y, 0, Keys::default(), 1);
    board.pointer(x + 10.0, y + 7.0, Keys::default());
    board.pointer(x + 23.0, y + 17.0, Keys::default());
    board.let_go(x + 23.0, y + 17.0, Keys::default());
    let after = board.doc.diagram.get(first).unwrap().bounds;
    assert_eq!((after.x - before.x, after.y - before.y), (23.0, 17.0));
    let map = board.minimap().unwrap();
    assert_eq!(map.shapes.len(), 2);
    board.center_on(0.0, 0.0);
    assert_eq!((board.doc.ox, board.doc.oy), (550.0, 400.0));
}

#[test]
fn insert_here_places_the_tool_where_the_menu_opened() {
    let mut board = board();
    let before = board.doc.diagram.elements.len();
    assert!(board.insert_at("text", 900.0, 600.0) || board.insert_at("shape:0", 900.0, 600.0));
    assert!(board.doc.diagram.elements.len() > before || board.writing.is_some());
}

#[test]
fn arranging_lines_up_the_selected_shapes_and_asks_for_enough_of_them() {
    let mut board = board();
    let first = id_of(&board, "Conferir");
    let second = id_of(&board, "Enviar");
    board.doc.diagram.get_mut(second).unwrap().bounds.y = 120.0;
    assert_eq!(board.command("arrange", "top"), None);
    assert!(board.desk.said.is_some());
    board.doc.select(vec![first, second]);
    board.command("arrange", "top");
    let top = |board: &Board, id| board.doc.diagram.get(id).unwrap().bounds.y;
    assert_eq!(top(&board, first), top(&board, second));
    board.undo();
    assert_eq!(top(&board, second), 120.0);
    board.command("arrange", "spreadX");
    assert_eq!(top(&board, second), 120.0);
}

#[test]
fn a_selected_table_lists_its_fields_and_edits_the_picked_one() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "Loja");
    let table = edit::create(
        &mut diagram,
        ElementKind::Table(cardinal_core::Table::default()),
        Point::new(0.0, 0.0),
    );
    let bytes = file::write(&Project::single(diagram)).unwrap().into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.doc.select(vec![table]);
    assert!(board
        .sections(false)
        .unwrap()
        .fields
        .unwrap()
        .rows
        .is_empty());
    assert!(board.edit_field("addKey", ""));
    assert!(board.edit_field("name", "id"));
    assert!(board.edit_field("add", ""));
    assert!(board.edit_field("type", "TEXT"));
    assert!(board.edit_field("unique", "on"));
    assert!(!board.edit_field("nonsense", "x"));
    let fields = board.sections(false).unwrap().fields.unwrap();
    let rows: Vec<_> = fields.rows.iter().map(|r| (r.tag, r.key)).collect();
    assert_eq!(rows, vec![("PK", true), ("UQ", false)]);
    assert_eq!(fields.picked, Some(1));
    assert_eq!(fields.data_type, "TEXT");
    assert!(board.edit_field("up", ""));
    assert!(board.edit_field("delete", ""));
    let fields = board.sections(false).unwrap().fields.unwrap();
    assert_eq!(fields.rows.len(), 1);
    assert_eq!(fields.rows[0].name, "id");
    assert_eq!(fields.picked, None);
}

#[test]
fn a_mind_map_picks_its_sides_and_whether_it_lays_itself_out() {
    let diagram = Diagram::new(DiagramKind::MindMap, "Ideias");
    let bytes = file::write(&Project::single(diagram)).unwrap().into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    let props = board.diagram_props();
    assert_eq!(
        (props.mind_right, props.manual, props.tree_down),
        (Some(false), Some(false), None)
    );
    assert!(board.set("manualLayout", "true"));
    assert_eq!(board.diagram_props().manual, Some(true));
    assert!(board.set("mindRight", "true"));
    let props = board.diagram_props();
    assert_eq!((props.mind_right, props.manual), (Some(true), Some(false)));
}

#[test]
fn the_rail_offers_organizing_and_switches_the_style_preset() {
    let mut board = board();
    let extras = board.rail_extras();
    assert_eq!(extras.presets.len(), 6);
    assert_eq!(extras.preset, "standard");
    assert!(extras.organize);
    board.command("preset", "pastel");
    assert_eq!(board.rail_extras().preset, "pastel");
    assert!(board.doc.undo().is_some());
    assert_eq!(board.rail_extras().preset, "standard");
    assert!(board.command("preset", "neon").is_none());
}

#[test]
fn a_link_to_a_document_hands_the_document_to_the_page() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Pedidos");
    let process = cardinal_core::shapes::def("flow_process").unwrap();
    let shape = edit::create_shape(&mut diagram, process, Point::new(0.0, 0.0));
    let mut project = Project::single(diagram);
    let paper = project.add_paper("Relatório");
    let bytes = file::write(&project).unwrap().into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room(SIZE, (0.0, 0.0));
    board.doc.select(vec![shape]);
    let link = board.doc.refs().link_to(&LinkTarget::Paper(paper.clone()));
    board.set("link", &link);
    assert_eq!(board.command("openLink", ""), None);
    assert_eq!(board.opening.take(), Some(paper.0));
}
