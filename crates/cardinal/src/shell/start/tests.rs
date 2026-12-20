use cardinal_core::space::Recent;
use cardinal_core::DiagramKind;
use gpui::{point, px, Entity, TestAppContext, VisualTestContext};

use super::peek::PeekKey;
use super::StartTab;
use crate::shell::modal::tests::{settle, window};
use crate::templates::Template;
use crate::workspace::Workspace;

fn search(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, text: &str) {
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.start
                .search
                .update(cx, |state, cx| state.set_value(text, window, cx))
        })
    });
    settle(cx);
}

#[gpui::test]
fn every_destination_draws(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    for tab in [
        StartTab::All,
        StartTab::Examples,
        StartTab::Recent,
        StartTab::Mine,
        StartTab::Documents,
    ] {
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.set_start_tab(tab, window, cx))
        });
        settle(cx);
        search(cx, &workspace, "zzzz-nothing");
        search(cx, &workspace, "");
    }
}

#[gpui::test]
fn a_template_preview_opens_over_the_examples_and_closes_again(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let template = Template::ALL[0];
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.set_start_tab(StartTab::Examples, window, cx);
            this.open_peek(PeekKey::Example(template), point(px(300.0), px(200.0)), cx);
        })
    });
    settle(cx);
    let open = workspace.read_with(cx, |this, _| {
        this.start
            .peek
            .as_ref()
            .is_some_and(|p| p.key == PeekKey::Example(template))
    });
    assert!(open);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.close_peek(cx)));
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));
}

#[gpui::test]
fn a_closed_preview_fades_out_before_it_is_dropped(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let key = PeekKey::Example(Template::ALL[0]);
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.open_peek(key.clone(), point(px(300.0), px(200.0)), cx);
            this.open_peek(
                PeekKey::Example(Template::ALL[1]),
                point(px(300.0), px(200.0)),
                cx,
            );
        })
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.close_peek(cx)));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this.start.leaving.is_some()));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this.start.leaving.is_none()));
}

#[gpui::test]
fn escape_closes_a_preview(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.set_start_tab(StartTab::Examples, window, cx);
            this.open_peek(
                PeekKey::Example(Template::ALL[0]),
                point(px(300.0), px(200.0)),
                cx,
            );
        })
    });
    settle(cx);
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));
}

#[gpui::test]
fn using_a_document_template_from_its_preview_creates_the_document(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let slug = "documento-de-arquitetura";
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.open_peek(PeekKey::Paper(slug.into()), point(px(300.0), px(200.0)), cx);
        })
    });
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_some()));
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.close_peek(cx);
            this.new_paper_doc(slug, cx);
        })
    });
    settle(cx);
    assert_eq!(workspace.read_with(cx, |this, _| this.docs.len()), 1);
    assert!(workspace.read_with(cx, |this, _| this
        .doc()
        .is_some_and(|d| !d.project_ref().papers.is_empty())));
}

#[gpui::test]
fn enter_in_the_search_creates_the_first_kind_that_matches(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let query = DiagramKind::Flowchart.label();
    let first = super::catalog::kinds_matching(query).first().copied();
    search(cx, &workspace, query);
    cx.update(|window, cx| workspace.update(cx, |this, cx| this.start_enter(window, cx)));
    settle(cx);
    let kind = workspace.read_with(cx, |this, _| this.doc().map(|d| d.diagram.kind));
    assert!(first.is_some());
    assert_eq!(kind, first);
}

#[gpui::test]
fn recent_files_are_filtered_by_name_and_the_missing_ones_are_marked(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    cx.update(|_, cx| {
        workspace.update(cx, |this, _| {
            this.settings.recent = vec![
                Recent {
                    path: "C:/nowhere/Contratos 2024.cardinal".into(),
                    imported: false,
                    kind: Some(DiagramKind::Logical),
                },
                Recent {
                    path: "C:/nowhere/Rede da filial.drawio".into(),
                    imported: true,
                    kind: Some(DiagramKind::Network),
                },
            ]
        })
    });
    let (all, found, missing) = workspace.read_with(cx, |this, _| {
        let found = this.recent_matching("contratos");
        (
            this.recent_matching("").len(),
            found.iter().map(|r| r.name.clone()).collect::<Vec<_>>(),
            found.iter().all(|r| r.missing),
        )
    });
    assert_eq!(all, 2);
    assert_eq!(found, ["Contratos 2024.cardinal"]);
    assert!(missing);
}

#[gpui::test]
fn switching_destination_clears_the_search(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    search(cx, &workspace, "flow");
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.set_start_tab(StartTab::Recent, window, cx)
        })
    });
    settle(cx);
    let query = workspace.read_with(cx, |this, cx| this.start.search.read(cx).value());
    assert_eq!(query.as_ref(), "");
}

#[gpui::test]
fn the_documents_section_draws_one_card_per_template_on_a_single_row(cx: &mut TestAppContext) {
    let (cx, _workspace) = window(cx);
    settle(cx);
    let templates = cardinal_paper::builtin_templates(cardinal_i18n::language()).len();
    assert!(templates > 2);
    let first = cx.debug_bounds("paper-card-0").expect("first card drawn");
    let second = cx.debug_bounds("paper-card-1").expect("second card drawn");
    assert_eq!(first.origin.y, second.origin.y);
    assert_eq!(first.size.width, second.size.width);
}

#[gpui::test]
fn the_start_screen_names_the_workspace_and_its_folder(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let root = std::env::temp_dir().join(format!("cardinal-caption-{}", std::process::id()));
    workspace.update(cx, |this, _| {
        this.settings.space_name = "Faculdade".to_string();
        this.settings.space = Some(root.clone());
    });
    settle(cx);
    let (name, path) = workspace.read_with(cx, |this, _| this.space_caption());
    assert_eq!(name, "Faculdade");
    assert_eq!(path, Some(root.display().to_string()));
}

#[gpui::test]
fn hovering_a_card_opens_the_preview_only_after_the_intent_delay(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    let key = PeekKey::Example(Template::ALL[0]);
    let bounds = gpui::Bounds::new(
        point(px(100.0), px(100.0)),
        gpui::size(px(200.0), px(150.0)),
    );
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.peek_card_hover(key.clone(), bounds, true, cx)
        })
    });
    // Passing through before PREVIEW_DELAY (450 ms) must not open the preview.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));

    // Leaving and re-entering resets the intent timer.
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.peek_card_hover(key.clone(), bounds, false, cx);
            this.peek_card_hover(key.clone(), bounds, true, cx);
        })
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));

    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this
        .start
        .peek
        .as_ref()
        .is_some_and(|p| p.key == key)));
}

/// Turns the mouse wheel one notch down at `at`, through the window's own event dispatch.
fn wheel(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.update(|window, cx| {
        let event = gpui::ScrollEvent {
            position: at,
            delta: gpui::ScrollDelta::Lines(point(0.0, -3.0)),
            modifiers: gpui::Modifiers::default(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        };
        window.dispatch_event(gpui::PlatformInput::Scroll(event), cx);
    });
    settle(cx);
}

#[gpui::test]
fn the_wheel_over_an_open_preview_closes_it_instead_of_being_swallowed(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.set_start_tab(StartTab::Examples, window, cx);
            this.open_peek(
                PeekKey::Example(Template::ALL[0]),
                point(px(400.0), px(300.0)),
                cx,
            );
        })
    });
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_some()));
    wheel(cx, point(px(500.0), px(400.0)));
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));
}

#[gpui::test]
fn a_card_that_scrolls_under_the_pointer_does_not_open_its_preview(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.set_start_tab(StartTab::Examples, window, cx)
        })
    });
    settle(cx);
    let key = PeekKey::Example(Template::ALL[0]);
    let bounds = gpui::Bounds::new(
        point(px(400.0), px(300.0)),
        gpui::size(px(200.0), px(150.0)),
    );
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.peek_card_hover(key.clone(), bounds, true, cx)
        })
    });
    wheel(cx, point(px(500.0), px(400.0)));
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.peek_card_hover(key.clone(), bounds, true, cx)
        })
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    wheel(cx, point(px(500.0), px(400.0)));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(650));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));
}

#[gpui::test]
fn moving_to_another_card_while_a_preview_is_open_or_just_closed_opens_it_at_once(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    let bounds = gpui::Bounds::new(
        point(px(100.0), px(100.0)),
        gpui::size(px(200.0), px(150.0)),
    );
    let first = PeekKey::Example(Template::ALL[0]);
    let second = PeekKey::Example(Template::ALL[1]);
    let third = PeekKey::Example(Template::ALL[2]);
    let hover = |cx: &mut gpui::VisualTestContext, key: &PeekKey, on: bool| {
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                this.peek_card_hover(key.clone(), bounds, on, cx)
            })
        });
        cx.run_until_parked();
    };
    let shown = |cx: &mut gpui::VisualTestContext| {
        workspace.read_with(cx, |this, _| {
            this.start.peek.as_ref().map(|p| p.key.clone())
        })
    };
    hover(cx, &first, true);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    assert_eq!(shown(cx), Some(first.clone()));

    hover(cx, &first, false);
    hover(cx, &second, true);
    assert_eq!(shown(cx), Some(second.clone()));

    // Off every card: the preview closes after its close delay, and a card entered just after opens at once.
    hover(cx, &second, false);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(350));
    cx.run_until_parked();
    assert_eq!(shown(cx), None);
    hover(cx, &third, true);
    assert_eq!(shown(cx), Some(third.clone()));

    // Once the grace has passed, the next card waits for the rest again.
    hover(cx, &third, false);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1000));
    cx.run_until_parked();
    assert_eq!(shown(cx), None);
    hover(cx, &first, true);
    assert_eq!(shown(cx), None);
}

#[gpui::test]
fn clicking_the_architecture_document_template_opens_it_directly(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    settle(cx);
    let card = cx
        .debug_bounds("paper-card-1")
        .expect("architecture template card drawn");
    cx.simulate_click(card.center(), gpui::Modifiers::none());
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));
    assert!(!workspace.read_with(cx, |this, _| this.any_modal_open()));
    assert_eq!(workspace.read_with(cx, |this, _| this.docs.len()), 1);
    assert!(
        workspace.read_with(cx, |this, _| this.doc().is_some_and(|d| d
            .paper()
            .is_some_and(|p| p.props.template == "documento-de-arquitetura")))
    );
}

#[gpui::test]
fn clicking_an_example_template_opens_a_copy_directly_and_hovering_a_document_template_previews(
    cx: &mut TestAppContext,
) {
    let (cx, workspace) = window(cx);
    settle(cx);

    let key = PeekKey::Paper("documento-de-arquitetura".into());
    let bounds = cx
        .debug_bounds("paper-card-1")
        .expect("architecture template card drawn");
    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            this.peek_card_hover(key.clone(), bounds, true, cx)
        })
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));

    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |this, _| this
        .start
        .peek
        .as_ref()
        .is_some_and(|p| p.key == key)));

    cx.update(|_, cx| {
        workspace.update(cx, |this, cx| this.new_from_template(Template::ALL[0], cx))
    });
    settle(cx);
    assert!(workspace.read_with(cx, |this, _| this.start.peek.is_none()));
    assert_eq!(workspace.read_with(cx, |this, _| this.docs.len()), 1);
}

#[test]
fn the_kinds_grid_drops_columns_before_names_are_cut() {
    use super::{fit_columns, KIND_GRID_BLEED, KIND_GRID_GAP, KIND_ROW_MIN_W};
    let content = |window: f32| window - 220.0 - 80.0 + KIND_GRID_BLEED;
    assert_eq!(
        fit_columns(content(1360.0), KIND_ROW_MIN_W, KIND_GRID_GAP, 3, 6),
        6
    );
    assert_eq!(
        fit_columns(content(1024.0), KIND_ROW_MIN_W, KIND_GRID_GAP, 3, 6),
        4
    );
    assert_eq!(
        fit_columns(content(880.0), KIND_ROW_MIN_W, KIND_GRID_GAP, 3, 6),
        3
    );
    assert_eq!(fit_columns(4000.0, KIND_ROW_MIN_W, KIND_GRID_GAP, 3, 6), 6);
    assert_eq!(
        fit_columns(f32::NAN, KIND_ROW_MIN_W, KIND_GRID_GAP, 3, 6),
        3
    );
}

#[gpui::test]
fn an_example_opened_from_the_start_screen_closes_without_asking_to_save(
    cx: &mut gpui::TestAppContext,
) {
    let (cx, workspace) = window(cx);
    for template in Template::ALL {
        cx.update(|_, cx| workspace.update(cx, |this, cx| this.new_from_template(template, cx)));
        settle(cx);
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        settle(cx);
        let dirty = workspace.read_with(cx, |this, _| this.doc().is_some_and(|doc| doc.dirty));
        assert!(
            !dirty,
            "{} is marked changed right after it opened",
            template.label()
        );
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                if let Some(i) = this.active {
                    this.close_tab(i, window, cx);
                }
            })
        });
        settle(cx);
        assert!(!workspace.read_with(cx, |this, _| this.any_modal_open()));
    }
}
