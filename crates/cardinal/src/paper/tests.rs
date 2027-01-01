use cardinal_core::paper::selection::{Position, Selection, Target};
use cardinal_core::paper::{edit, BlockId, BlockKind, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{Diagram, DiagramKind};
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
    open_project(cx, workspace, project);
}

/// Opens a document of `project` on its paper "m1".
fn open_project(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, project: Project) {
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
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Hello", " world"]);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(2), 0)));
    cx.simulate_keystrokes("ctrl-z");
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Hello world"]);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(1), 5)));
    cx.simulate_keystrokes("ctrl-y");
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Hello", " world"]);
}

#[gpui::test]
fn the_slash_menu_filters_and_inserts_the_chosen_block(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "");
    write_first(cx, &workspace, 0);
    cx.simulate_input("/divi");
    settle(cx);
    let shown = workspace.read_with(cx, |this, _| this.slash_items());
    assert_eq!(shown, [cardinal_editor::writing::SlashItem::Divider]);
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["---", ""]);
    assert!(workspace.read_with(cx, |this, _| this.paper.slash.is_none()));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["/divi"]);
}

#[gpui::test]
fn typing_a_word_is_one_undo_step_and_backspace_at_the_start_joins_blocks(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "One");
    write_first(cx, &workspace, 3);
    for letter in ["t", "w", "o"] {
        cx.simulate_input(letter);
    }
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Onetwo"]);
    cx.simulate_keystrokes("ctrl-z");
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["One"]);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(1), 3)));
    cx.simulate_keystrokes("enter");
    cx.simulate_input("two");
    cx.simulate_keystrokes("home backspace");
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Onetwo"]);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(1), 3)));
}

/// A caret at byte `offset` of block `block`.
fn at(block: BlockId, offset: usize) -> Selection {
    Selection::caret(Position::new(Target::Block(block), offset))
}

fn caret(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> Option<Selection> {
    workspace.read_with(cx, |this, _| this.paper_caret())
}

/// Selects from `anchor` to `focus`.
fn select(
    cx: &mut VisualTestContext,
    workspace: &Entity<Workspace>,
    anchor: Position,
    focus: Position,
) {
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.paper.focus.focus(window, cx);
            this.paper_select(Some(Selection::new(anchor, focus)), cx)
        })
    });
    settle(cx);
}

/// The window point of the caret at `position` on the laid-out pages, halfway down its line.
fn point_of(
    cx: &mut VisualTestContext,
    workspace: &Entity<Workspace>,
    position: Position,
) -> gpui::Point<gpui::Pixels> {
    workspace.read_with(cx, |this, _| {
        let layout = this.current_layout().unwrap();
        let rect = layout.text.caret(&position).unwrap();
        let page = this.paper.page_bounds.borrow()[rect.page];
        let scale = this.paper_scale();
        gpui::point(
            page.origin.x + gpui::px(rect.x * scale),
            page.origin.y + gpui::px((rect.y + rect.h / 2.0) * scale),
        )
    })
}

fn click(
    cx: &mut VisualTestContext,
    point: gpui::Point<gpui::Pixels>,
    count: usize,
    modifiers: gpui::Modifiers,
) {
    cx.simulate_event(gpui::MouseDownEvent {
        button: gpui::MouseButton::Left,
        position: point,
        modifiers,
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: gpui::MouseButton::Left,
        position: point,
        modifiers,
        click_count: count,
    });
    settle(cx);
}

/// A paper of three paragraphs.
fn three_paragraphs(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) {
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    paper.props.template = super::BLANK_TEMPLATE.into();
    for text in ["Alpha beta gamma", "Delta epsilon", "Zeta eta theta"] {
        paper.push(BlockKind::paragraph(text));
    }
    let mut project = Project::new("Notes");
    project.papers.push(paper);
    open_project(cx, workspace, project);
}

#[gpui::test]
fn a_click_inside_a_word_puts_the_caret_at_the_clicked_character(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    let target = Position::new(Target::Block(BlockId(2)), 3);
    let point = point_of(cx, &workspace, target);
    click(cx, point, 1, gpui::Modifiers::default());
    assert_eq!(caret(cx, &workspace), Some(Selection::caret(target)));
    assert!(workspace.read_with(cx, |this, _| this.paper.selected == Some(BlockId(2))));
}

#[gpui::test]
fn a_drag_selects_from_the_first_block_into_the_third(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    let from = Position::new(Target::Block(BlockId(1)), 6);
    let to = Position::new(Target::Block(BlockId(3)), 4);
    let (start, end) = (point_of(cx, &workspace, from), point_of(cx, &workspace, to));
    cx.simulate_event(gpui::MouseDownEvent {
        button: gpui::MouseButton::Left,
        position: start,
        modifiers: gpui::Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseMoveEvent {
        position: end,
        pressed_button: Some(gpui::MouseButton::Left),
        modifiers: gpui::Modifiers::default(),
    });
    cx.simulate_event(gpui::MouseUpEvent {
        button: gpui::MouseButton::Left,
        position: end,
        modifiers: gpui::Modifiers::default(),
        click_count: 1,
    });
    settle(cx);
    assert_eq!(caret(cx, &workspace), Some(Selection::new(from, to)));
    assert_eq!(
        workspace.read_with(cx, |this, _| this.paper_selected_words()),
        5
    );
}

#[gpui::test]
fn a_double_click_selects_the_word_and_a_triple_click_the_paragraph(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    let point = point_of(cx, &workspace, Position::new(Target::Block(BlockId(1)), 8));
    click(cx, point, 2, gpui::Modifiers::default());
    let word = Selection::new(
        Position::new(Target::Block(BlockId(1)), 6),
        Position::new(Target::Block(BlockId(1)), 10),
    );
    assert_eq!(caret(cx, &workspace), Some(word));
    click(cx, point, 3, gpui::Modifiers::default());
    let paragraph = Selection::new(
        Position::new(Target::Block(BlockId(1)), 0),
        Position::new(Target::Block(BlockId(1)), 16),
    );
    assert_eq!(caret(cx, &workspace), Some(paragraph));
}

#[gpui::test]
fn shift_click_extends_the_selection_and_escape_clears_it(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    let from = Position::new(Target::Block(BlockId(1)), 2);
    let to = Position::new(Target::Block(BlockId(2)), 5);
    let start = point_of(cx, &workspace, from);
    click(cx, start, 1, gpui::Modifiers::default());
    let end = point_of(cx, &workspace, to);
    click(cx, end, 1, gpui::Modifiers::shift());
    assert_eq!(caret(cx, &workspace), Some(Selection::new(from, to)));
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(caret(cx, &workspace), Some(Selection::caret(to)));
}

#[gpui::test]
fn shift_with_arrows_extends_across_blocks_and_down_keeps_the_column(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    write_first(cx, &workspace, 16);
    cx.simulate_keystrokes("shift-right shift-right");
    settle(cx);
    assert_eq!(
        caret(cx, &workspace),
        Some(Selection::new(
            Position::new(Target::Block(BlockId(1)), 16),
            Position::new(Target::Block(BlockId(2)), 1),
        ))
    );
    write_first(cx, &workspace, 3);
    cx.simulate_keystrokes("down down");
    settle(cx);
    let landed = caret(cx, &workspace).unwrap().focus;
    assert_eq!(landed.target, Target::Block(BlockId(3)));
    assert!((2..=4).contains(&landed.offset), "{landed:?}");
    cx.simulate_keystrokes("ctrl-end");
    settle(cx);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(3), 14)));
    cx.simulate_keystrokes("ctrl-shift-home");
    settle(cx);
    assert_eq!(
        caret(cx, &workspace),
        Some(Selection::new(
            Position::new(Target::Block(BlockId(3)), 14),
            Position::new(Target::Block(BlockId(1)), 0),
        ))
    );
}

#[gpui::test]
fn ctrl_backspace_deletes_a_word_and_typing_replaces_the_selection(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    write_first(cx, &workspace, 16);
    cx.simulate_keystrokes("ctrl-backspace");
    settle(cx);
    assert_eq!(texts(cx, &workspace)[0], "Alpha beta ");
    select(
        cx,
        &workspace,
        Position::new(Target::Block(BlockId(1)), 6),
        Position::new(Target::Block(BlockId(2)), 6),
    );
    cx.simulate_input("x");
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["Alpha xepsilon", "Zeta eta theta"]);
}

#[gpui::test]
fn a_composition_and_a_dead_key_type_accented_letters(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "ca");
    write_first(cx, &workspace, 2);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.replace_and_mark_text_in_range(None, "´", Some(1..1), window, cx);
            assert_eq!(this.marked_text_range(window, cx), Some(2..3));
            this.replace_text_in_range(None, "é", window, cx);
            this.replace_text_in_range(None, "ç", window, cx);
        })
    });
    settle(cx);
    assert_eq!(texts(cx, &workspace), ["caéç"]);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(1), "caéç".len())));
}

#[gpui::test]
fn ctrl_b_at_the_caret_makes_the_next_letters_bold(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "plain ");
    write_first(cx, &workspace, 6);
    cx.simulate_keystrokes("ctrl-b");
    cx.simulate_input("bold");
    settle(cx);
    workspace.read_with(cx, |this, _| {
        let paper = this.doc().unwrap().paper().unwrap();
        let rich = paper.blocks[0].kind.rich().unwrap();
        assert!(rich.has(6..10, cardinal_core::model::Flag::Bold, false));
        assert!(!rich.has(0..5, cardinal_core::model::Flag::Bold, false));
    });
}

#[gpui::test]
fn ctrl_b_over_blocks_is_one_undo_step_that_puts_the_selection_back(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    let (from, to) = (
        Position::new(Target::Block(BlockId(1)), 6),
        Position::new(Target::Block(BlockId(2)), 5),
    );
    select(cx, &workspace, from, to);
    cx.simulate_keystrokes("ctrl-b");
    settle(cx);
    let bold = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |this, _| {
            let paper = this.doc().unwrap().paper().unwrap();
            let rich = |i: usize| paper.blocks[i].kind.rich().unwrap().clone();
            (
                rich(0).has(6..16, cardinal_core::model::Flag::Bold, false),
                rich(1).has(0..5, cardinal_core::model::Flag::Bold, false),
            )
        })
    };
    assert_eq!(bold(cx), (true, true));
    workspace.update(cx, |this, cx| this.paper_select(None, cx));
    cx.simulate_keystrokes("ctrl-z");
    settle(cx);
    assert_eq!(bold(cx), (false, false));
    assert_eq!(caret(cx, &workspace), Some(Selection::new(from, to)));
}

#[gpui::test]
fn the_docs_shortcuts_turn_paragraphs_into_headings_and_lists(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    write_first(cx, &workspace, 0);
    cx.simulate_keystrokes("ctrl-alt-1");
    settle(cx);
    assert!(matches!(
        block_kinds(cx, &workspace)[0],
        BlockKind::Heading { level: 1, .. }
    ));
    cx.simulate_keystrokes("ctrl-shift-8");
    settle(cx);
    assert!(matches!(
        block_kinds(cx, &workspace)[0],
        BlockKind::ListItem { ordered: false, .. }
    ));
    cx.simulate_keystrokes("ctrl-shift-7");
    settle(cx);
    assert!(matches!(
        block_kinds(cx, &workspace)[0],
        BlockKind::ListItem { ordered: true, .. }
    ));
    cx.simulate_keystrokes("ctrl-alt-0");
    settle(cx);
    assert!(matches!(
        block_kinds(cx, &workspace)[0],
        BlockKind::Paragraph { .. }
    ));
}

#[gpui::test]
fn a_markdown_marker_and_a_space_format_the_paragraph(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Title");
    write_first(cx, &workspace, 0);
    cx.simulate_input("#");
    cx.simulate_input(" ");
    settle(cx);
    assert!(matches!(
        block_kinds(cx, &workspace)[0],
        BlockKind::Heading { level: 1, .. }
    ));
    assert_eq!(texts(cx, &workspace), ["Title"]);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(1), 0)));
}

#[gpui::test]
fn ctrl_a_then_copy_and_paste_carries_the_text_of_every_block(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    write_first(cx, &workspace, 0);
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    settle(cx);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(
        copied.as_deref(),
        Some("Alpha beta gamma\nDelta epsilon\nZeta eta theta")
    );
    cx.simulate_keystrokes("ctrl-end ctrl-v");
    settle(cx);
    assert_eq!(
        texts(cx, &workspace),
        [
            "Alpha beta gamma",
            "Delta epsilon",
            "Zeta eta thetaAlpha beta gamma",
            "Delta epsilon",
            "Zeta eta theta"
        ]
    );
}

#[gpui::test]
fn the_middle_button_anchors_an_autoscroll_that_follows_the_pointer_until_the_next_click(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    paper.props.template = super::BLANK_TEMPLATE.into();
    for i in 0..120 {
        paper.push(BlockKind::paragraph(&format!("Paragraph {i}")));
    }
    let mut project = Project::new("Notes");
    project.papers.push(paper);
    open_project(cx, &workspace, project);
    let middle = gpui::point(gpui::px(400.0), gpui::px(300.0));
    let press = |cx: &mut VisualTestContext| {
        cx.simulate_event(gpui::MouseDownEvent {
            button: gpui::MouseButton::Middle,
            position: middle,
            modifiers: gpui::Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: gpui::MouseButton::Middle,
            position: middle,
            modifiers: gpui::Modifiers::default(),
            click_count: 1,
        });
    };
    press(cx);
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.paper.autoscroll.is_some()));
    cx.simulate_event(gpui::MouseMoveEvent {
        position: gpui::point(gpui::px(400.0), gpui::px(420.0)),
        pressed_button: None,
        modifiers: gpui::Modifiers::default(),
    });
    settle(cx);
    let pointer = workspace.read_with(cx, |this, _| {
        this.paper.autoscroll.as_ref().map(|a| a.distance())
    });
    assert_eq!(pointer, Some(120.0));
    press(cx);
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.paper.autoscroll.is_none()));
}
// A project with a logical model and a paper "m1" whose blocks are `kinds`, the models' ids filled in by the caller.
fn project_with(kinds: impl FnOnce(&ModelId) -> Vec<BlockKind>) -> (Project, ModelId) {
    let mut project = Project::new("Notes");
    let model = project.add_model(Diagram::new(DiagramKind::Logical, "Banco"));
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    for kind in kinds(&model) {
        paper.push(kind);
    }
    project.papers.push(paper);
    (project, model)
}

fn block_kinds(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> Vec<BlockKind> {
    workspace.read_with(cx, |this, _| {
        this.doc()
            .and_then(|d| d.paper())
            .map(|p| p.blocks.iter().map(|b| b.kind.clone()).collect())
            .unwrap_or_default()
    })
}

#[gpui::test]
fn the_slash_menu_inserts_a_dictionary_block_reading_the_logical_model(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let (project, model) = project_with(|_| vec![BlockKind::paragraph("")]);
    open_project(cx, &workspace, project);
    write_first(cx, &workspace, 0);
    // The workspace speaks the system's language, so the query is the label's longest word in it.
    let label = cardinal_i18n::tr!("paper.insert.dictionary");
    let word = label
        .split_whitespace()
        .max_by_key(|word| word.chars().count())
        .unwrap_or(label);
    cx.simulate_input(&format!("/{}", word.to_lowercase()));
    settle(cx);
    let shown = workspace.read_with(cx, |this, _| this.slash_items());
    assert_eq!(
        shown,
        [cardinal_editor::writing::SlashItem::Live(
            cardinal_editor::writing::LiveBlock::Dictionary
        )]
    );
    cx.update(|window, cx| workspace.update(cx, |this, cx| this.paper_enter(window, cx)));
    settle(cx);
    assert_eq!(
        block_kinds(cx, &workspace)[0],
        BlockKind::Dictionary { model }
    );
}

#[gpui::test]
fn a_diagram_blocks_crop_is_stored_and_undone_in_one_step(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let (project, _) = project_with(|model| {
        vec![BlockKind::Diagram {
            model: model.clone(),
            width: 1.0,
            crop: DiagramCrop::Whole,
        }]
    });
    open_project(cx, &workspace, project);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.paper.selected = Some(BlockId(1));
            this.pick_crop(BlockId(1), true, cx);
        })
    });
    settle(cx);
    assert!(matches!(
        block_kinds(cx, &workspace)[0],
        BlockKind::Diagram {
            crop: DiagramCrop::Area(_),
            ..
        }
    ));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert!(matches!(
        block_kinds(cx, &workspace)[0],
        BlockKind::Diagram {
            crop: DiagramCrop::Whole,
            ..
        }
    ));
}

#[gpui::test]
fn deleting_the_origin_diagram_leaves_a_placeholder_until_another_is_chosen(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    let (mut project, model) = project_with(|model| {
        vec![BlockKind::Diagram {
            model: model.clone(),
            width: 1.0,
            crop: DiagramCrop::Whole,
        }]
    });
    let other = project.add_model(Diagram::new(DiagramKind::C4, "Outro"));
    open_project(cx, &workspace, project);
    let placeholder = |cx: &mut VisualTestContext, workspace: &Entity<Workspace>| {
        workspace.read_with(cx, |this, _| {
            let doc = this.doc().unwrap();
            let project = doc.project();
            let paper = project.paper(&ModelId("m1".into())).unwrap();
            let markup = super::markup(paper, &project).unwrap();
            markup.source.contains("#placeholder(")
        })
    };
    assert!(!placeholder(cx, &workspace));
    workspace.update(cx, |this, _| this.doc_mut().unwrap().remove_model(&model));
    settle(cx);
    assert!(placeholder(cx, &workspace));
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.open_paper(&ModelId("m1".into()), cx);
            this.set_block_model(BlockId(1), other, cx)
        })
    });
    settle(cx);
    assert!(!placeholder(cx, &workspace));
}

#[gpui::test]
fn control_k_over_selected_words_makes_a_figure_link(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let (project, _) = project_with(|model| {
        vec![
            BlockKind::paragraph("see the diagram now"),
            BlockKind::Diagram {
                model: model.clone(),
                width: 1.0,
                crop: DiagramCrop::Whole,
            },
        ]
    });
    open_project(cx, &workspace, project);
    write_first(cx, &workspace, 0);
    select(
        cx,
        &workspace,
        Position::new(Target::Block(BlockId(1)), 4),
        Position::new(Target::Block(BlockId(1)), 15),
    );
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            assert!(this.paper_link_wanted(cx));
            this.open_paper_link(window, cx);
        })
    });
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.paper.link.is_some()));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.apply_paper_link("#fig:Banco", cx)));
    settle(cx);
    assert_eq!(
        texts(cx, &workspace)[0],
        "see [the diagram](#fig:Banco) now"
    );
}

#[gpui::test]
fn following_a_link_marks_its_target_and_remembers_the_way_back(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let (project, _) = project_with(|model| {
        vec![
            BlockKind::paragraph("see [the diagram](#fig:Banco)"),
            BlockKind::Diagram {
                model: model.clone(),
                width: 1.0,
                crop: DiagramCrop::Whole,
            },
        ]
    });
    open_project(cx, &workspace, project);
    let followed = cx.update(|_, cx| {
        workspace.update(cx, |this, cx| this.paper_follow_link(BlockId(1), None, cx))
    });
    assert!(followed);
    workspace.read_with(cx, |this, _| {
        assert_eq!(this.paper.flash.map(|(block, _)| block), Some(BlockId(2)));
        assert_eq!(this.paper.back, Some(BlockId(1)));
        assert_eq!(this.paper.selected, Some(BlockId(2)));
    });
}

#[gpui::test]
fn a_link_to_nothing_offers_a_fix_instead_of_jumping(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let (project, _) = project_with(|_| vec![BlockKind::paragraph("see [it](#fig:Gone) now")]);
    open_project(cx, &workspace, project);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| this.paper_follow_link(BlockId(1), None, cx))
    });
    assert!(workspace.read_with(cx, |this, _| this.paper.broken.is_some()));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.remove_broken_link(cx)));
    settle(cx);
    assert_eq!(texts(cx, &workspace)[0], "see it now");
}

#[gpui::test]
fn the_export_menu_writes_html_and_word_files(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let (project, _) = project_with(|_| vec![BlockKind::heading(1, "Escopo")]);
    open_project(cx, &workspace, project);
    let folder = std::env::temp_dir().join(format!("cardinal-paper-export-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for format in [super::PaperFormat::Html, super::PaperFormat::Word] {
        let path = folder.join(format!("notes.{}", format.extension()));
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| this.write_paper_file(format, &path, cx))
        });
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
    }
    let html = std::fs::read_to_string(folder.join("notes.html")).unwrap();
    assert!(html.contains("Escopo"));
    let word = std::fs::read(folder.join("notes.docx")).unwrap();
    assert_eq!(&word[..2], b"PK");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[gpui::test]
fn picking_an_aesthetic_changes_the_document_and_is_one_undo_step(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Hello");
    let aesthetic = |cx: &mut VisualTestContext, workspace: &Entity<Workspace>| {
        workspace.read_with(cx, |this, _| {
            this.doc()
                .and_then(|d| d.paper())
                .map(|p| p.props.aesthetic.clone())
                .unwrap_or_default()
        })
    };
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.set_paper_aesthetic("dither", cx)));
    settle(cx);
    assert_eq!(aesthetic(cx, &workspace), "dither");
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(aesthetic(cx, &workspace), "");
}

#[gpui::test]
fn the_cover_figure_is_typed_in_the_properties_and_undone_in_one_step(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Hello");
    let figure = |cx: &mut VisualTestContext, workspace: &Entity<Workspace>| {
        workspace.read_with(cx, |this, _| {
            this.doc()
                .and_then(|d| d.paper())
                .map(|p| p.props.highlight.clone())
                .unwrap_or_default()
        })
    };
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.paper
                .highlight_input
                .update(cx, |state, cx| state.set_value("47 min", window, cx));
            this.paper_field_done(super::props::Field::Highlight, cx);
        })
    });
    settle(cx);
    assert_eq!(figure(cx, &workspace), "47 min");
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(figure(cx, &workspace), "");
}

#[test]
fn the_look_thumbnails_draw_the_documents_own_labels_and_its_first_text_blocks() {
    let mut paper = Paper::new(ModelId("m1".into()), "Incident");
    paper.props.code = "INC-1".into();
    paper.props.highlight = "47 min".into();
    paper.push(BlockKind::heading(1, "Timeline"));
    paper.push(BlockKind::Diagram {
        model: ModelId("m2".into()),
        width: 1.0,
        crop: DiagramCrop::Whole,
    });
    paper.push(BlockKind::paragraph("Text"));
    let sample = super::layout::aesthetic_sample(&paper);
    assert_eq!(sample.props.highlight, "47 min");
    assert_eq!(sample.props.code, "INC-1");
    assert_eq!(sample.blocks.len(), 2, "the diagram is left out");
}

#[gpui::test]
fn a_removed_diagram_block_gets_a_card_that_names_the_diagram_until_another_is_chosen(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    let (mut project, model) = project_with(|model| {
        vec![
            BlockKind::Diagram {
                model: model.clone(),
                width: 1.0,
                crop: DiagramCrop::Whole,
            },
            BlockKind::Diagram {
                model: ModelId::default(),
                width: 1.0,
                crop: DiagramCrop::Whole,
            },
        ]
    });
    let other = project.add_model(Diagram::new(DiagramKind::C4, "Outro"));
    open_project(cx, &workspace, project);
    let orphans = |cx: &mut VisualTestContext, workspace: &Entity<Workspace>| {
        workspace.read_with(cx, |this, _| this.orphan_blocks())
    };
    assert!(orphans(cx, &workspace).is_empty());
    workspace.update(cx, |this, _| this.doc_mut().unwrap().remove_model(&model));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.open_paper(&ModelId("m1".into()), cx)));
    settle(cx);
    let found = orphans(cx, &workspace);
    assert_eq!(found.len(), 1, "a block linked to nothing is not an orphan");
    let (block, removed) = &found[0];
    assert_eq!(*block, BlockId(1));
    assert_eq!(removed.as_ref().map(|r| r.name.as_str()), Some("Banco"));
    assert_eq!(removed.as_ref().map(|r| r.at.len()), Some(5));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.set_block_model(BlockId(1), other, cx)));
    settle(cx);
    assert!(orphans(cx, &workspace).is_empty());
}

#[gpui::test]
fn leaving_the_paper_frees_its_pages_and_returning_lays_it_out_again(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let mut project = Project::new("Notes");
    let model = project.add_model(Diagram::new(DiagramKind::Logical, "Banco"));
    let id = project.next_model_id();
    let mut paper = Paper::new(id.clone(), "Notes");
    edit::insert_block(&mut paper, None, BlockKind::paragraph("Hello world"));
    project.papers.push(paper);
    open_project(cx, &workspace, project);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.open_paper(&id, cx)));
    settle(cx);
    let laid_out =
        |cx: &mut VisualTestContext| workspace.read_with(cx, |this, _| this.paper.layout.is_some());
    assert!(laid_out(cx));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.switch_model(&model, cx)));
    settle(cx);
    assert!(!laid_out(cx));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.open_paper(&id, cx)));
    settle(cx);
    assert!(laid_out(cx));
}

#[gpui::test]
fn a_blank_document_has_no_cover(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let markup = |cx: &mut VisualTestContext, slug: &'static str| {
        cx.update(|_, cx| workspace.update(cx, |this, cx| this.new_paper_doc(slug, cx)));
        settle(cx);
        workspace.read_with(cx, |this, _| {
            let doc = this.doc().unwrap();
            let project = doc.project();
            super::markup(doc.paper().unwrap(), &project)
                .unwrap()
                .source
        })
    };
    assert!(!markup(cx, super::BLANK_TEMPLATE).contains("#cover("));
    assert!(markup(cx, "documento-de-arquitetura").contains("#cover("));
}

#[gpui::test]
fn the_start_screen_is_not_the_editor_of_the_document_left_open(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| this.new_paper_doc(super::BLANK_TEMPLATE, cx))
    });
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.editor_shown()));
    workspace.update(cx, |this, cx| this.show_home(cx));
    assert!(!workspace.read_with(cx, |this, _| this.editor_shown()));
}

#[gpui::test]
fn hovering_a_diagram_in_the_insert_picker_previews_only_after_the_delay(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let mut project = Project::new("Notes");
    let first = project.add_model(Diagram::new(DiagramKind::Flowchart, "First"));
    let second = project.add_model(Diagram::new(DiagramKind::Logical, "Second"));
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    edit::insert_block(&mut paper, None, BlockKind::paragraph("Hello"));
    project.papers.push(paper);
    open_project(cx, &workspace, project);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.open_diagram_picker(cx);
            this.hover_picker_diagram(&second, true, cx);
        })
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(cx, |this, _| this
            .paper
            .insert
            .as_ref()
            .and_then(|menu| menu.hovered.clone())),
        None
    );

    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.hover_picker_diagram(&second, false, cx);
            this.hover_picker_diagram(&first, true, cx);
        })
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(cx, |this, _| this
            .paper
            .insert
            .as_ref()
            .and_then(|menu| menu.hovered.clone())),
        None
    );

    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(cx, |this, _| this
            .paper
            .insert
            .as_ref()
            .and_then(|menu| menu.hovered.clone())),
        Some(first)
    );
}

#[gpui::test]
fn switching_aesthetic_and_template_reuses_cached_layouts_without_typing_settle(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.new_paper_doc("documento-de-arquitetura", cx)
        })
    });
    settle(cx);

    cx.update(|_, cx| workspace.update(cx, |this, cx| this.set_paper_aesthetic("corporativo", cx)));
    settle(cx);
    let rev_corp = workspace.read_with(cx, |this, _| this.doc().unwrap().rev);
    assert!(workspace.read_with(cx, |this, _| {
        this.paper.layout.as_ref().is_some_and(|l| {
            l.rev == rev_corp && l.pages.first().is_some_and(|p| p.image.is_some())
        })
    }));

    // Switching back to the first aesthetic hits the cached layout and page image immediately.
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.set_paper_aesthetic("especime", cx)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rev_spec = workspace.read_with(cx, |this, _| this.doc().unwrap().rev);
    assert!(workspace.read_with(cx, |this, _| {
        this.paper.layout.as_ref().is_some_and(|l| {
            l.rev == rev_spec && l.pages.first().is_some_and(|p| p.image.is_some())
        })
    }));

    // Switching template and returning reuses the cached template layout as well.
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.paper_step("props", |paper| {
                paper.props.template = "proposta-tecnica".to_string()
            });
            cx.notify();
        })
    });
    settle(cx);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.paper_step("props", |paper| {
                paper.props.template = "documento-de-arquitetura".to_string()
            });
            cx.notify();
        })
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rev_back = workspace.read_with(cx, |this, _| this.doc().unwrap().rev);
    assert!(workspace.read_with(cx, |this, _| {
        this.paper.layout.as_ref().is_some_and(|l| {
            l.rev == rev_back && l.pages.first().is_some_and(|p| p.image.is_some())
        })
    }));
}

#[gpui::test]
fn leaving_a_row_does_not_cancel_the_preview_of_the_row_entered_before(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let mut project = Project::new("Notes");
    let first = project.add_model(Diagram::new(DiagramKind::Flowchart, "First"));
    let second = project.add_model(Diagram::new(DiagramKind::Logical, "Second"));
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    edit::insert_block(&mut paper, None, BlockKind::paragraph("Hello"));
    project.papers.push(paper);
    open_project(cx, &workspace, project);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.open_diagram_picker(cx);
            this.hover_picker_diagram(&first, true, cx);
            // GPUI delivers the next row's enter before the previous row's leave.
            this.hover_picker_diagram(&second, true, cx);
            this.hover_picker_diagram(&first, false, cx);
        })
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(700));
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(cx, |this, _| this
            .paper
            .insert
            .as_ref()
            .and_then(|menu| menu.hovered.clone())),
        Some(second)
    );
}

#[gpui::test]
fn the_layout_key_follows_the_live_diagram_not_the_stored_one(cx: &mut TestAppContext) {
    let _ = cx;
    let mut project = Project::new("Notes");
    project.add_model(Diagram::new(DiagramKind::Logical, "Banco"));
    let mut paper = Paper::new(ModelId("m2".into()), "Notes");
    edit::insert_block(&mut paper, None, BlockKind::paragraph("Hello"));
    project.papers.push(paper.clone());
    let mut doc = Document::from_project(1, project);
    let today = cardinal_paper::Date {
        year: 2026,
        month: 1,
        day: 1,
    };
    let before = super::layout::LayoutKey::of(&doc, &paper, today);
    assert!(before == super::layout::LayoutKey::of(&doc, &paper, today));
    doc.diagram.name = "Renamed".into();
    assert!(before != super::layout::LayoutKey::of(&doc, &paper, today));
}

fn list_levels(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> Vec<Option<u8>> {
    block_kinds(cx, workspace)
        .into_iter()
        .map(|kind| match kind {
            BlockKind::ListItem { level, .. } => Some(level),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn tab_nests_a_list_item_and_shift_tab_brings_it_back(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    for text in ["one", "two"] {
        paper.push(BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: cardinal_core::model::RichText::new(text),
        });
    }
    let mut project = Project::new("Notes");
    project.papers.push(paper);
    open_project(cx, &workspace, project);
    select(
        cx,
        &workspace,
        Position::new(Target::Block(BlockId(2)), 1),
        Position::new(Target::Block(BlockId(2)), 1),
    );
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert_eq!(list_levels(cx, &workspace), [Some(0), Some(1)]);
    cx.simulate_keystrokes("shift-tab");
    settle(cx);
    assert_eq!(list_levels(cx, &workspace), [Some(0), Some(0)]);
    assert_eq!(caret(cx, &workspace), Some(at(BlockId(2), 1)));
}

#[gpui::test]
fn tab_in_a_table_walks_the_cells_and_past_the_last_adds_a_row(cx: &mut TestAppContext) {
    use cardinal_core::model::RichText;
    let (cx, workspace) = window(cx);
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    paper.push(BlockKind::Table {
        rows: vec![vec![RichText::new("a"), RichText::new("bc")]],
    });
    let mut project = Project::new("Notes");
    project.papers.push(paper);
    open_project(cx, &workspace, project);
    let cell = |column| Target::Cell {
        block: BlockId(1),
        row: 0,
        column,
    };
    select(
        cx,
        &workspace,
        Position::new(cell(0), 1),
        Position::new(cell(0), 1),
    );
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert_eq!(
        caret(cx, &workspace),
        Some(Selection::new(
            Position::new(cell(1), 0),
            Position::new(cell(1), 2)
        ))
    );
    cx.simulate_keystrokes("shift-tab");
    settle(cx);
    assert_eq!(
        caret(cx, &workspace),
        Some(Selection::new(
            Position::new(cell(0), 0),
            Position::new(cell(0), 1)
        ))
    );
    cx.simulate_keystrokes("tab tab");
    settle(cx);
    let new_row = Target::Cell {
        block: BlockId(1),
        row: 1,
        column: 0,
    };
    assert_eq!(
        caret(cx, &workspace),
        Some(Selection::caret(Position::new(new_row, 0)))
    );
    let BlockKind::Table { rows } = &block_kinds(cx, &workspace)[0] else {
        panic!("expected a table");
    };
    assert_eq!(rows.len(), 2);
    cx.simulate_keystrokes("ctrl-z");
    settle(cx);
    let BlockKind::Table { rows } = &block_kinds(cx, &workspace)[0] else {
        panic!("expected a table");
    };
    assert_eq!(rows.len(), 1);
}

#[gpui::test]
fn copy_puts_the_selection_on_the_clipboard_as_html_too(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "plain bold");
    select(
        cx,
        &workspace,
        Position::new(Target::Block(BlockId(1)), 6),
        Position::new(Target::Block(BlockId(1)), 10),
    );
    cx.simulate_keystrokes("ctrl-b ctrl-a ctrl-c");
    settle(cx);
    let item = cx.update(|_, cx| cx.read_from_clipboard()).unwrap();
    assert_eq!(item.text().as_deref(), Some("plain bold"));
    assert_eq!(
        super::clipboard::html_of(&item).as_deref(),
        Some("<p>plain <b>bold</b></p>")
    );
}

#[gpui::test]
fn pasting_html_keeps_its_headings_and_styles_and_ctrl_shift_v_only_the_text(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "");
    write_first(cx, &workspace, 0);
    let html = "<h2>Title</h2><p>a <b>bold</b> word<script>x()</script></p>";
    cx.update(|_, cx| {
        cx.write_to_clipboard(super::clipboard::item("Title\na bold word".into(), html))
    });
    cx.simulate_keystrokes("ctrl-v");
    settle(cx);
    let kinds = block_kinds(cx, &workspace);
    assert_eq!(kinds[0], BlockKind::heading(2, "Title"));
    let rich = kinds[1].rich().unwrap();
    assert_eq!(rich.text, "a bold word");
    assert!(rich.has(2..6, cardinal_core::model::Flag::Bold, false));
    cx.simulate_keystrokes("ctrl-shift-v");
    settle(cx);
    let kinds = block_kinds(cx, &workspace);
    assert_eq!(kinds.len(), 3);
    let rich = kinds[1].rich().unwrap();
    assert_eq!(rich.text, "a bold wordTitle");
    assert!(!rich.has(11..16, cardinal_core::model::Flag::Bold, false));
    assert!(matches!(kinds[2], BlockKind::Paragraph { .. }));
}

#[gpui::test]
fn with_reduced_motion_the_caret_stays_on_without_blinking(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "text");
    cx.update(|_, cx| cx.set_reduce_motion(true));
    write_first(cx, &workspace, 2);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    settle(cx);
    workspace.read_with(cx, |this, _| {
        assert!(this.paper.text.caret_on);
    });
}

#[gpui::test]
fn the_caret_stands_out_on_the_dark_sheet(cx: &mut TestAppContext) {
    use crate::theme::Tokens;
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "text");
    write_first(cx, &workspace, 2);
    let caret = |tokens: Tokens, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |this, _| {
            let map = this.paper_text_map().unwrap();
            let marks = this.paper_text_marks(&map, this.paper_caret(), true, true, &tokens);
            marks.iter().find(|mark| mark.w == 0.0).unwrap().color
        })
    };
    let light = |color: gpui::Rgba| (color.r + color.g + color.b) / 3.0;
    assert!(
        light(caret(Tokens::light(), cx)) < 0.5,
        "dark on the white sheet"
    );
    assert!(
        light(caret(Tokens::dark(), cx)) > 0.5,
        "light on the dark sheet"
    );
}

#[gpui::test]
fn the_caret_blinks_off_and_on_at_the_system_rate(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "text");
    cx.update(|_, cx| cx.set_reduce_motion(false));
    write_first(cx, &workspace, 2);
    let on =
        |cx: &mut VisualTestContext| workspace.read_with(cx, |this, _| this.paper.text.caret_on);
    assert!(on(cx));
    let Some(interval) = super::text::blink_interval() else {
        return;
    };
    cx.executor().advance_clock(interval);
    settle(cx);
    assert!(!on(cx));
    cx.executor().advance_clock(interval);
    settle(cx);
    assert!(on(cx));
}

#[gpui::test]
fn a_document_opens_at_the_top_of_its_first_page_and_scrolls_its_own_pages(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    let shown = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |this, _| {
            (
                this.paper_current_page(),
                f32::from(this.paper.scroll.offset().y),
            )
        })
    };
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.new_paper_doc("documento-de-arquitetura", cx)
        })
    });
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.current_layout().is_some()));
    assert_eq!(shown(cx), (0, 0.0));
    workspace.update(cx, |this, _| this.paper_scroll_by(2400.0));
    settle(cx);
    let (page, offset) = shown(cx);
    assert!(page >= 1 && offset < 0.0, "{page} {offset}");
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.new_paper_doc("proposta-tecnica", cx)));
    settle(cx);
    assert_eq!(shown(cx), (0, 0.0));
}

#[gpui::test]
fn a_typed_letter_is_drawn_on_its_line_before_typst_lays_it_out(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    write_first(cx, &workspace, 6);
    let target = Position::new(Target::Block(BlockId(1)), 6);
    let before = workspace.read_with(cx, |this, _| {
        this.current_layout().unwrap().text.caret(&target).unwrap()
    });
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.replace_text_in_range(None, "W", window, cx);
            this.paper_update_ahead(window);
            let ahead = this.paper_ahead().expect("the edit is drawn ahead");
            assert_eq!(ahead.edit.as_ref().map(|e| e.inserted.as_str()), Some("W"));
            let moved = Position::new(Target::Block(BlockId(1)), 7);
            let caret = ahead.map.caret(&moved).unwrap();
            assert!(caret.x > before.x);
            assert_eq!(caret.page, before.page);
            assert_eq!(this.render_ahead(before.page, this.paper_scale()).len(), 3);
        })
    });
    settle(cx);
    workspace.read_with(cx, |this, _| {
        assert!(this.paper_ahead().is_none());
        assert_eq!(this.current_layout().unwrap().rev, this.doc().unwrap().rev);
    });
}

#[test]
fn a_document_on_a_dark_screen_takes_the_dark_sheet_and_still_prints_on_white() {
    use crate::theme::Tokens;
    let panel = Tokens::dark().panel;
    let byte = |channel: f32| (channel * 255.0).round() as u8;
    assert_eq!(
        super::DARK_SHEET,
        format!(
            "#{:02x}{:02x}{:02x}",
            byte(panel.r),
            byte(panel.g),
            byte(panel.b)
        ),
        "the dark sheet is the dark theme's panel"
    );
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    edit::insert_block(&mut paper, None, BlockKind::paragraph("Texto"));
    let mut project = Project::new("Notes");
    project.papers.push(paper.clone());
    let sheet = |source: &str| {
        source
            .lines()
            .find(|line| line.starts_with("#let paper = "))
            .map(str::to_string)
    };
    let printed = super::markup(&paper, &project).unwrap();
    let light = super::markup_on_screen(&paper, &project, false).unwrap();
    let dark = super::markup_on_screen(&paper, &project, true).unwrap();
    assert_eq!(
        sheet(&printed.source).as_deref(),
        Some("#let paper = rgb(255, 255, 255)")
    );
    assert_eq!(sheet(&light.source), sheet(&printed.source));
    assert_eq!(
        sheet(&dark.source).as_deref(),
        Some("#let paper = rgb(17, 17, 17)")
    );
}

#[test]
fn a_diagram_in_a_dark_document_is_drawn_in_the_dark_palette() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "Loja");
    diagram.add(
        cardinal_core::ElementKind::Entity,
        cardinal_core::Rect::new(0.0, 0.0, 120.0, 50.0),
        "Cliente",
    );
    let mut project = Project::new("Notes");
    let model = project.add_model(diagram);
    let crop = DiagramCrop::Whole;
    let light = super::diagram_svg_in(&project, &model, &crop, false).unwrap();
    let dark = super::diagram_svg_in(&project, &model, &crop, true).unwrap();
    assert_eq!(super::diagram_svg(&project, &model, &crop).unwrap(), light);
    assert_ne!(light, dark);
}

/// The window point in the middle of the first cover text `key`.
fn cover_point(
    cx: &mut VisualTestContext,
    workspace: &Entity<Workspace>,
    key: cardinal_paper::CoverKey,
) -> gpui::Point<gpui::Pixels> {
    workspace.read_with(cx, |this, _| {
        let layout = this.current_layout().unwrap();
        let field = layout.covers.iter().find(|f| f.key == key).unwrap();
        let page = this.paper.page_bounds.borrow()[field.page];
        let scale = this.paper_scale();
        gpui::point(
            page.origin.x + gpui::px((field.x + field.w / 2.0) * scale),
            page.origin.y + gpui::px((field.y + field.h / 2.0) * scale),
        )
    })
}

fn paper_name(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> String {
    workspace.read_with(cx, |this, _| {
        this.doc()
            .and_then(|d| d.paper())
            .map(|p| p.name.clone())
            .unwrap_or_default()
    })
}

fn cover_editing(
    cx: &mut VisualTestContext,
    workspace: &Entity<Workspace>,
) -> Option<cardinal_paper::CoverKey> {
    workspace.read_with(cx, |this, _| this.paper.cover_edit.as_ref().map(|e| e.key))
}

#[gpui::test]
fn a_click_on_the_cover_title_opens_a_box_over_it_and_enter_renames_the_paper(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Hello");
    let title = cover_point(cx, &workspace, cardinal_paper::CoverKey::Title);
    click(cx, title, 1, gpui::Modifiers::default());
    assert_eq!(
        cover_editing(cx, &workspace),
        Some(cardinal_paper::CoverKey::Title)
    );
    assert_eq!(
        caret(cx, &workspace),
        None,
        "the click put no caret in the body"
    );
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Faturamento");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(paper_name(cx, &workspace), "Faturamento");
    assert_eq!(cover_editing(cx, &workspace), None);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(paper_name(cx, &workspace), "Notes");
}

/// The window point in the middle of the place the cover keeps for the empty text `key`.
fn ghost_point(
    cx: &mut VisualTestContext,
    workspace: &Entity<Workspace>,
    key: cardinal_paper::CoverKey,
) -> Option<gpui::Point<gpui::Pixels>> {
    workspace.read_with(cx, |this, _| {
        let layout = this.current_layout().unwrap();
        let field = layout.ghosts.iter().find(|g| g.field.key == key)?.field;
        let page = this.paper.page_bounds.borrow()[field.page];
        let scale = this.paper_scale();
        Some(gpui::point(
            page.origin.x + gpui::px((field.x + field.w / 2.0) * scale),
            page.origin.y + gpui::px((field.y + field.h / 2.0) * scale),
        ))
    })
}

fn paper_code(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> String {
    workspace.read_with(cx, |this, _| {
        this.doc()
            .and_then(|d| d.paper())
            .map(|p| p.props.code.clone())
            .unwrap_or_default()
    })
}

#[gpui::test]
fn a_click_where_the_empty_code_goes_types_it_there_and_clearing_it_brings_the_place_back(
    cx: &mut TestAppContext,
) {
    let code = cardinal_paper::CoverKey::Code;
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Hello");
    let place = ghost_point(cx, &workspace, code).unwrap();
    cx.simulate_mouse_move(place, None, gpui::Modifiers::default());
    assert_eq!(
        workspace.read_with(cx, |this, _| this.paper.cover_hover),
        Some(0),
        "the pointer on the cover shows its empty places"
    );
    click(cx, place, 1, gpui::Modifiers::default());
    assert_eq!(cover_editing(cx, &workspace), Some(code));
    cx.simulate_input("ERP-014");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(paper_code(cx, &workspace), "ERP-014");
    assert_eq!(ghost_point(cx, &workspace, code), None);

    let filled = cover_point(cx, &workspace, code);
    click(cx, filled, 1, gpui::Modifiers::default());
    cx.simulate_keystrokes("ctrl-a backspace enter");
    settle(cx);
    assert_eq!(paper_code(cx, &workspace), "");
    assert!(ghost_point(cx, &workspace, code).is_some());
}

#[gpui::test]
fn the_keyboard_reaches_the_place_of_an_empty_code_and_enter_types_there(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Hello");
    let reached = (0..200).any(|_| {
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let [(_, code), _] = &workspace.read(cx).paper.cover_focus;
            code.is_focused(window)
        })
    });
    assert!(reached, "the place of the code is a tab stop");
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    assert_eq!(
        cover_editing(cx, &workspace),
        Some(cardinal_paper::CoverKey::Code)
    );
}

#[gpui::test]
fn escape_closes_the_box_over_the_cover_and_keeps_the_text(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    open_paper(cx, &workspace, "Hello");
    let title = cover_point(cx, &workspace, cardinal_paper::CoverKey::Title);
    click(cx, title, 1, gpui::Modifiers::default());
    cx.simulate_input("Faturamento");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(cover_editing(cx, &workspace), None);
    assert_eq!(paper_name(cx, &workspace), "Notes");
}

#[gpui::test]
fn a_document_offers_no_export_of_the_diagram_behind_it(cx: &mut TestAppContext) {
    use crate::commands::Cmd;
    let (cx, workspace) = window(cx);
    three_paragraphs(cx, &workspace);
    workspace.read_with(cx, |this, _| {
        for cmd in [
            Cmd::ExportPng,
            Cmd::ExportSvg,
            Cmd::ExportDrawio,
            Cmd::ExportVisio,
            Cmd::ExportPowerPoint,
            Cmd::ExportExcalidraw,
            Cmd::SaveTemplate,
            Cmd::CopySvg,
        ] {
            assert!(!this.offers(&cmd));
        }
        for cmd in [Cmd::ExportPdf, Cmd::Print, Cmd::CopyImage] {
            assert!(this.offers(&cmd));
        }
    });
}

#[gpui::test]
fn diagram_commands_leave_the_hidden_diagram_alone_while_a_paper_is_open(cx: &mut TestAppContext) {
    use crate::commands::Cmd;
    use cardinal_core::{ElementKind, Rect};
    let (cx, workspace) = window(cx);
    let mut project = Project::new("Notes");
    project
        .papers
        .push(Paper::new(ModelId("m1".into()), "Notes"));
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Flow");
    diagram.add(ElementKind::Text, Rect::new(0.0, 0.0, 120.0, 60.0), "A");
    diagram.add(ElementKind::Text, Rect::new(300.0, 0.0, 120.0, 60.0), "B");
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            let mut doc = Document::from_project(this.new_doc_id(), project);
            doc.diagram = diagram;
            this.add_doc(doc, cx);
            this.open_paper(&ModelId("m1".into()), cx);
        })
    });
    settle(cx);
    let before = workspace.read_with(cx, |this, _| this.doc().map(|doc| doc.diagram.clone()));
    for cmd in [
        Cmd::SelectAll,
        Cmd::Delete,
        Cmd::Organize,
        Cmd::Cut,
        Cmd::Duplicate,
    ] {
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.run_cmd(cmd, window, cx)));
        settle(cx);
    }
    let after = workspace.read_with(cx, |this, _| this.doc().map(|doc| doc.diagram.clone()));
    assert_eq!(after, before);
}

#[gpui::test]
fn a_wheel_zoom_keeps_the_point_under_the_pointer_and_a_wide_page_scrolls_sideways(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.new_paper_doc("documento-de-arquitetura", cx)
        })
    });
    settle(cx);
    let first_page = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |this, _| {
            this.paper
                .page_bounds
                .borrow()
                .first()
                .copied()
                .unwrap_or_default()
        })
    };
    let before = first_page(cx);
    let at = gpui::point(
        before.origin.x + before.size.width * 0.6,
        before.origin.y + before.size.height * 0.3,
    );
    let share = |bounds: gpui::Bounds<gpui::Pixels>| {
        (
            f32::from(at.x - bounds.origin.x) / f32::from(bounds.size.width),
            f32::from(at.y - bounds.origin.y) / f32::from(bounds.size.height),
        )
    };
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.zoom_paper_at(3.0, at, cx)));
    settle(cx);
    settle(cx);
    let after = first_page(cx);
    assert!(after.size.width > before.size.width * 2.5);
    let (was, now) = (share(before), share(after));
    assert!(
        (was.0 - now.0).abs() < 0.01 && (was.1 - now.1).abs() < 0.01,
        "{was:?} became {now:?}"
    );
    let sideways = workspace.read_with(cx, |this, _| f32::from(this.paper.scroll.offset().x));
    assert!(sideways < 0.0, "{sideways}");
}
