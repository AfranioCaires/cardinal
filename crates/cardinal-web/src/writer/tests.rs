use cardinal_core::model::RichText;
use cardinal_core::paper::selection::Position;
use cardinal_core::project::Project;
use cardinal_core::{Diagram, DiagramKind, ElementKind, Rect};

use super::*;

const TODAY: Date = Date {
    year: 2027,
    month: 1,
    day: 1,
};

/// A project with an ER model and a document: a heading, a paragraph and the diagram.
fn file() -> (Vec<u8>, String) {
    let mut project = Project::new("Escola");
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "Alunos");
    diagram.add(
        ElementKind::Entity,
        Rect::new(100.0, 100.0, 140.0, 60.0),
        "Aluno",
    );
    let model = project.add_model(diagram);
    let paper = project.add_paper("Relatório");
    let document = project.paper_mut(&paper).unwrap();
    document.push(BlockKind::Heading {
        level: 1,
        text: RichText::new("Matrícula"),
    });
    document.push(BlockKind::paragraph("Texto da escola."));
    document.push(BlockKind::Diagram {
        model,
        width: 1.0,
        crop: Default::default(),
    });
    (
        format::write(&project).unwrap().into_bytes(),
        paper.0.clone(),
    )
}

fn opened() -> PaperEditor {
    let (bytes, paper) = file();
    let mut editor = PaperEditor::open(&bytes, &paper, TODAY).unwrap();
    assert!(editor.lay_out(false).unwrap() >= 1);
    editor
}

fn block(editor: &PaperEditor, index: usize) -> BlockId {
    editor.paper().unwrap().blocks[index].id
}

fn text(editor: &PaperEditor, index: usize) -> String {
    editor.paper().unwrap().blocks[index]
        .kind
        .text()
        .unwrap()
        .to_string()
}

/// Presses in the middle of where the caret at byte `offset` of block `index` stands.
fn press_at(editor: &mut PaperEditor, index: usize, offset: usize, clicks: u32) {
    let position = Position::new(Target::Block(block(editor, index)), offset);
    let caret = editor.map.caret(&position).unwrap();
    editor.press(caret.page, caret.x, caret.y + caret.h / 2.0, clicks, false);
}

#[test]
fn a_press_on_the_text_puts_the_caret_there_and_typing_writes_at_it() {
    let mut editor = opened();
    press_at(&mut editor, 1, 5, 1);
    assert_eq!(editor.caret().unwrap().focus.offset, 5);
    editor.type_text("nova ");
    assert_eq!(text(&editor, 1), "Textonova  da escola.");
}

#[test]
fn the_caret_is_drawn_after_the_next_layout() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    editor.type_text("Um ");
    editor.lay_out(false).unwrap();
    let state = editor.state();
    assert!(state.caret.is_some());
    assert!(state.selection.is_empty());
}

#[test]
fn typing_a_word_is_one_undo_step() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    for letter in ["a", "b", "c"] {
        editor.type_text(letter);
    }
    editor.undo();
    assert_eq!(text(&editor, 1), "Texto da escola.");
    editor.redo();
    assert_eq!(text(&editor, 1), "abcTexto da escola.");
}

#[test]
fn ctrl_z_undoes_through_the_keymap() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    editor.type_text("x");
    assert!(editor.key("z", true, false, false));
    assert_eq!(text(&editor, 1), "Texto da escola.");
}

#[test]
fn enter_splits_the_paragraph_and_backspace_joins_it_again() {
    let mut editor = opened();
    press_at(&mut editor, 1, 5, 1);
    assert!(editor.key("enter", false, false, false));
    assert_eq!(editor.paper().unwrap().blocks.len(), 4);
    assert_eq!(text(&editor, 2), " da escola.");
    assert!(editor.key("backspace", false, false, false));
    assert_eq!(text(&editor, 1), "Texto da escola.");
}

#[test]
fn a_double_click_selects_a_word_and_ctrl_b_makes_it_bold() {
    let mut editor = opened();
    press_at(&mut editor, 1, 1, 2);
    editor.lay_out(false).unwrap();
    assert_eq!(editor.state().selected_words, 1);
    assert!(editor.key("b", true, false, false));
    assert!(editor.state().bold);
    let rich = editor.paper().unwrap().blocks[1].kind.rich().unwrap();
    assert!(rich.has(0..5, Flag::Bold, false));
}

#[test]
fn ctrl_alt_2_makes_the_paragraph_a_second_level_heading() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    assert!(editor.key("2", true, false, true));
    assert!(matches!(
        editor.paper().unwrap().blocks[1].kind,
        BlockKind::Heading { level: 2, .. }
    ));
    assert_eq!(editor.state().style, tr!("paper.style.heading2"));
}

#[test]
fn the_list_button_turns_the_paragraph_into_bullets_and_back() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    editor.toggle_list(false);
    assert_eq!(editor.state().list, Some("bullets"));
    editor.toggle_list(false);
    assert_eq!(editor.state().list, None);
}

#[test]
fn the_toolbar_aligns_the_selected_block() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    editor.set_align(1);
    assert_eq!(editor.paper().unwrap().blocks[1].align, Align::Center);
    assert_eq!(editor.state().align, Some(1));
}

#[test]
fn a_press_on_the_diagram_selects_the_block_and_delete_removes_it() {
    let mut editor = opened();
    let diagram = block(&editor, 2);
    let mark = *editor.marks.iter().find(|m| m.block == diagram).unwrap();
    editor.press(mark.page, mark.x + 20.0, mark.y + 20.0, 1, false);
    let state = editor.state();
    assert!(state.caret.is_none());
    assert_eq!(state.block.map(|b| b.page), Some(mark.page));
    assert!(editor.key("delete", false, false, false));
    assert_eq!(editor.paper().unwrap().blocks.len(), 2);
}

#[test]
fn a_slash_opens_the_menu_and_enter_inserts_its_item() {
    let mut editor = opened();
    press_at(&mut editor, 1, 16, 1);
    editor.key("enter", false, false, false);
    editor.type_text("/");
    editor.type_text(&SlashItem::Divider.label().to_lowercase()[..3]);
    let menu = editor.state().slash.unwrap();
    assert_eq!(
        menu.items.first().map(|i| i.icon),
        Some("separator-horizontal")
    );
    assert!(editor.key("enter", false, false, false));
    assert!(editor
        .paper()
        .unwrap()
        .blocks
        .iter()
        .any(|b| matches!(b.kind, BlockKind::Divider)));
    assert!(editor.state().slash.is_none());
}

#[test]
fn the_insert_menu_asks_for_the_diagram_to_put() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    assert_eq!(editor.insert(SlashItem::ProjectDiagram), Picked::Diagrams);
    let diagrams = editor.diagrams();
    assert_eq!(diagrams.len(), 1);
    let model = ModelId(diagrams[0].id.clone());
    assert_eq!(editor.insert(SlashItem::Diagram(model)), Picked::Done);
    let count = editor
        .paper()
        .unwrap()
        .blocks
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::Diagram { .. }))
        .count();
    assert_eq!(count, 2);
}

#[test]
fn cut_then_paste_puts_the_text_back_with_its_html() {
    let mut editor = opened();
    press_at(&mut editor, 1, 1, 2);
    let (copied, markup) = editor.copy(true).unwrap();
    assert_eq!(copied, "Texto");
    assert_eq!(text(&editor, 1), " da escola.");
    editor.paste(&copied, &markup, false);
    assert_eq!(text(&editor, 1), "Texto da escola.");
}

#[test]
fn an_edit_marks_the_file_changed_and_saving_keeps_it() {
    let mut editor = opened();
    assert!(!editor.dirty());
    press_at(&mut editor, 0, 0, 1);
    editor.type_text("A ");
    assert!(editor.dirty());
    let bytes = editor.save().unwrap();
    let project = format::read(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let paper = project.paper(&editor.paper).unwrap();
    assert_eq!(paper.blocks[0].kind.text(), Some("A Matrícula"));
}

#[test]
fn an_unchanged_paper_is_not_laid_out_again() {
    let mut editor = opened();
    let key = editor.page_key(0);
    let before = editor.pages.as_ref().map(|p| p as *const Pages);
    editor.lay_out(false).unwrap();
    assert_eq!(editor.pages.as_ref().map(|p| p as *const Pages), before);
    assert_eq!(editor.page_key(0), key);
}

#[test]
fn the_choices_list_every_style_and_colour() {
    let choices = Choices {
        styles: rules::styles().into_iter().map(|(name, _)| name).collect(),
        colors: swatches(rules::text_colors()),
        highlights: swatches(rules::highlights()),
        insert: Vec::new(),
    };
    assert_eq!(choices.styles.len(), 12);
    assert_eq!(choices.colors[0].1, None);
    assert_eq!(choices.highlights[1].1.as_deref(), Some("#fef08aff"));
}
