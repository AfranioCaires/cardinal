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

#[test]
fn the_picker_lists_a_diagram_with_its_kind_and_the_block_that_shows_it() {
    let editor = opened();
    let diagrams = editor.diagrams();
    assert_eq!(diagrams.len(), 1);
    assert!(!diagrams[0].chip.is_empty());
    assert!(diagrams[0].used.is_some());
    let (svg, counts) = editor.preview(&diagrams[0].id).unwrap();
    assert!(svg.starts_with("<svg") || svg.contains("<svg"));
    assert!(!counts.is_empty());
}

#[test]
fn typing_over_the_cover_code_changes_the_paper_as_one_step() {
    let mut editor = opened();
    let covers = editor.covers();
    assert!(covers.texts.iter().any(|t| t.key == "title"));
    assert!(editor.set_cover("code", "  ESC   1 "));
    assert_eq!(editor.paper().unwrap().props.code, "ESC 1");
    assert!(!editor.set_cover("code", "ESC 1"));
    assert_eq!(editor.cover_value("code"), "ESC 1");
    editor.undo();
    assert_eq!(editor.paper().unwrap().props.code, "");
}

#[test]
fn the_properties_are_the_documents_until_the_diagram_is_selected() {
    let mut editor = opened();
    assert!(matches!(
        editor.props(),
        Some(panel::Props::Document { .. })
    ));
    assert!(editor.set_prop("status", "1"));
    assert_eq!(
        editor.paper().unwrap().props.status,
        cardinal_core::paper::Status::Review
    );
    let diagram = block(&editor, 2);
    let mark = *editor.marks.iter().find(|m| m.block == diagram).unwrap();
    editor.press(mark.page, mark.x + 20.0, mark.y + 20.0, 1, false);
    let Some(panel::Props::Diagram { width, area, .. }) = editor.props() else {
        panic!("the diagram's properties");
    };
    assert_eq!((width, area), (2, None));
    assert!(editor.set_prop("width", "0"));
    assert!(editor.set_prop("crop", "1"));
    let Some(panel::Props::Diagram { width, area, .. }) = editor.props() else {
        panic!("the diagram's properties");
    };
    assert_eq!(width, 0);
    assert!(area.is_some());
    assert!(editor.set_prop("area", "10,20,30,2"));
    let Some(panel::Props::Diagram { area, .. }) = editor.props() else {
        panic!("the diagram's properties");
    };
    assert_eq!(area, Some([10.0, 20.0, 30.0, 8.0]));
}

#[test]
fn a_dragged_handle_snaps_the_diagram_to_a_width_choice() {
    let mut editor = opened();
    let diagram = block(&editor, 2);
    let mark = *editor.marks.iter().find(|m| m.block == diagram).unwrap();
    editor.press(mark.page, mark.x + 20.0, mark.y + 20.0, 1, false);
    assert!(editor.drag_width(0.7));
    assert!(!editor.drag_width(0.74));
    assert!(matches!(
        editor.paper().unwrap().blocks[2].kind,
        BlockKind::Diagram { width, .. } if (width - 0.75).abs() < 0.01
    ));
}

#[test]
fn a_picture_goes_in_after_the_selected_block() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    assert!(!editor.insert_picture("notes.txt", b"hello"));
    assert!(editor.insert_picture("a.png", &png));
    assert!(matches!(
        editor.paper().unwrap().blocks[2].kind,
        BlockKind::Image { .. }
    ));
}

#[test]
fn a_comment_posted_on_a_block_pins_to_it_and_lists_it_by_name() {
    let mut editor = opened();
    press_at(&mut editor, 0, 0, 1);
    assert!(editor.comment("post", 0, "Revisar", "Ana", 1_800_000_000));
    let panel = editor.comments(false, 1_800_000_060);
    assert_eq!(panel.threads.len(), 1);
    let thread = &panel.threads[0];
    assert_eq!(
        thread.anchor.as_ref().map(|(name, _)| name.as_str()),
        Some("Matrícula")
    );
    assert!(thread.active);
    editor.lay_out(false).unwrap();
    assert_eq!(editor.pins().len(), 1);
    assert!(editor.comment("resolve", thread.first.id, "", "", 0));
    assert_eq!(editor.comments(false, 0).threads.len(), 0);
    assert_eq!(editor.comments(false, 0).resolved, 1);
}

#[test]
fn ctrl_clicking_a_link_to_a_heading_selects_it_and_back_returns() {
    let (bytes, paper) = file();
    let mut editor = PaperEditor::open(&bytes, &paper, TODAY).unwrap();
    editor.lay_out(false).unwrap();
    press_at(&mut editor, 1, 0, 1);
    editor.type_text("[ver](#matrícula) ");
    editor.lay_out(false).unwrap();
    let position = Position::new(Target::Block(block(&editor, 1)), 1);
    let caret = editor.map.caret(&position).unwrap();
    let followed = editor.follow_at(caret.page, caret.x + 1.0, caret.y + caret.h / 2.0);
    assert_eq!(followed, Some(panel::Followed::Block));
    assert_eq!(editor.selected, Some(block(&editor, 0)));
    assert!(editor.take_flash().is_some());
    assert!(editor.take_flash().is_none());
    assert!(editor.go_back());
    assert_eq!(editor.selected, Some(block(&editor, 1)));
}

#[test]
fn page_down_puts_the_caret_where_the_view_moved_it() {
    let mut editor = opened();
    press_at(&mut editor, 0, 0, 1);
    let heading = editor.map.caret(&editor.caret().unwrap().focus).unwrap();
    let below = editor
        .map
        .caret(&Position::new(Target::Block(block(&editor, 1)), 0))
        .unwrap();
    editor.page_to(below.page, heading.x, below.y + below.h / 2.0, false);
    assert_eq!(
        editor.caret().unwrap().focus.target,
        Target::Block(block(&editor, 1))
    );
}

#[test]
fn a_composition_shows_in_the_text_and_each_update_replaces_it() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 1);
    editor.compose("a", false);
    editor.compose("á", false);
    assert!(text(&editor, 1).starts_with("áTexto"));
    editor.compose("ã", true);
    assert!(text(&editor, 1).starts_with("ãTexto"));
    editor.type_text("b");
    assert!(text(&editor, 1).starts_with("ãbTexto"));
}

#[test]
fn selected_words_become_a_link_to_a_heading_picked_from_the_sections() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 2);
    assert_eq!(editor.start_link(false).as_deref(), Some("Texto"));
    let options = editor.link_options(1, "matr");
    assert_eq!(options.len(), 1);
    assert!(editor.apply_link(&options[0].0));
    assert!(text(&editor, 1).starts_with("[Texto](#matrícula)"));
}

#[test]
fn an_applied_link_leaves_the_caret_after_it_and_no_ring_on_the_paragraph() {
    let mut editor = opened();
    press_at(&mut editor, 1, 0, 2);
    editor.start_link(false);
    let options = editor.link_options(1, "matr");
    assert!(editor.apply_link(&options[0].0));
    let state = editor.state();
    assert_eq!(state.block, None);
    let caret = editor.caret().unwrap();
    assert!(caret.is_collapsed());
    assert_eq!(caret.focus.offset, "[Texto](#matrícula)".len());
}
