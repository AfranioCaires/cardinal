use cardinal_core::project::Project;
use cardinal_core::{edit, format as file, Diagram, DiagramKind, ElementKind, Point, Table};

use super::*;

fn open(diagram: Diagram) -> Board {
    let bytes = file::write(&Project::single(diagram)).unwrap().into_bytes();
    let mut board = Board::open(&bytes, "").unwrap();
    board.set_room((1100.0, 800.0), (0.0, 0.0));
    board
}

fn logical() -> Board {
    let mut diagram = Diagram::new(DiagramKind::Logical, "Loja");
    let table = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    diagram.get_mut(table).unwrap().text = "pedido".into();
    open(diagram)
}

#[test]
fn the_strip_offers_the_panels_of_the_kind() {
    let board = logical();
    assert_eq!(
        board.side_panels(),
        ["properties", "layers", "comments", "sql", "check", "text"]
    );
    let flow = open(Diagram::new(DiagramKind::Flowchart, "f"));
    assert!(!flow.side_panels().contains(&"sql"));
}

#[test]
fn layers_are_added_named_hidden_and_filled() {
    let mut board = logical();
    assert!(board.layer("add", 0, ""));
    let rows = board.layers();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].active && rows[0].name != rows[1].name);
    let front = rows[0].id;
    assert!(board.layer("rename", front, "Notas"));
    assert!(board.layer("visible", front, ""));
    assert!(board.layers()[0].hidden && board.layers()[0].name == "Notas");
    assert!(board.layer("visible", front, ""));
    let table = board.doc.diagram.elements[0].id;
    board.doc.select(vec![table]);
    assert!(board.layer("moveHere", front, ""));
    assert_eq!(board.layers()[0].count, 1);
    assert!(board.layer("down", front, ""));
    assert_eq!(board.layers()[1].id, front);
    assert!(!board.layer("visible", 99, ""));
}

#[test]
fn comments_are_posted_answered_resolved_and_deleted() {
    let mut board = logical();
    assert!(!board.comment("post", 0, "  ", "Ana", 0));
    assert!(board.comment("post", 0, "Falta a chave", "Ana", 951_782_400));
    let panel = board.comments(false, 951_782_400 + 30);
    assert_eq!(panel.threads.len(), 1);
    let thread = panel.threads[0].first.id;
    assert_eq!(panel.threads[0].first.author, "Ana");
    assert!(board.comment("post", thread, "Feito", "", 951_782_400));
    let panel = board.comments(false, 951_782_400);
    assert_eq!(panel.threads[0].replies.len(), 1);
    assert!(!panel.threads[0].replies[0].author.is_empty());
    assert!(board.comment("resolve", thread, "", "", 0));
    let panel = board.comments(false, 0);
    assert_eq!((panel.threads.len(), panel.resolved), (0, 1));
    assert!(panel.empty.is_some());
    assert!(board.comment("delete", thread, "", "", 0));
    assert!(board.doc.project_ref().comments.is_empty());
}

#[test]
fn the_check_finds_fixes_and_switches_rules() {
    let mut board = logical();
    let panel = board.check();
    assert!(panel.summary.is_some());
    let fixable = panel
        .groups
        .iter()
        .flat_map(|g| &g.findings)
        .find(|f| f.fix.is_some())
        .unwrap()
        .index;
    let before = board.findings().len();
    assert!(board.check_fix(fixable, "INTEGER"));
    assert!(board.findings().len() < before || board.doc.can_undo());
    let rule = panel.rules[0].id;
    assert!(board.check_rule(rule));
    assert!(!board.check().rules[0].on);
    board.check_select(0);
}

#[test]
fn the_sql_panel_follows_the_chosen_target() {
    let mut board = logical();
    let panel = board.sql();
    assert!(panel.text.to_lowercase().contains("pedido"));
    assert!(panel.targets.iter().any(|(name, _)| *name == "prisma"));
    assert!(board.set_sql_target("prisma"));
    let panel = board.sql();
    assert_eq!(panel.target, "prisma");
    assert!(panel.text.contains("model"));
    assert!(!board.set_sql_target("cobol"));
}

#[test]
fn the_text_panel_writes_the_model_and_reads_it_back() {
    let mut board = logical();
    let panel = board.text_form("");
    assert!(panel.writable && panel.languages.contains(&"Mermaid"));
    assert!(panel.text.contains("pedido"));
    let errors = board.apply_text(panel.language, &panel.text.replace("pedido", "venda"));
    assert!(errors.is_empty(), "{errors:?}");
    assert!(board.doc.diagram.elements.iter().any(|e| e.text == "venda"));
    assert!(!board.apply_text(panel.language, "{{{ nonsense").is_empty());
}
