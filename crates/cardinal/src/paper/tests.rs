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

/// A project with a logical model and a paper "m1" whose blocks are `kinds`, the models' ids filled in by the caller.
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
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.paper
                .input
                .update(cx, |state, cx| state.set_value("/dicion", window, cx));
            this.paper_text_changed(window, cx);
        })
    });
    settle(cx);
    let shown = workspace.read_with(cx, |this, _| this.slash_items());
    assert_eq!(
        shown,
        [super::editor::SlashItem::Live(
            super::editor::LiveBlock::Dictionary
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
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.paper
                .input
                .update(cx, |state, cx| state.set_selected_range(4..15, cx));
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
    workspace.update(cx, |this, _| this.home_tab = true);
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
    assert!(workspace.read_with(cx, |this, _| this.paper.settle_rev.is_none()));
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
