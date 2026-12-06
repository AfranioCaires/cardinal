use cardinal_core::presentation::{SlideId, SlideLayout};
use cardinal_core::project::ModelId;
use cardinal_core::{Diagram, DiagramKind};
use gpui::{point, px, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};

use super::text::Target;
use super::SlidesFormat;
use crate::shell::modal::tests::{settle, window};
use crate::workspace::Workspace;

/// Opens a diagram, then adds a presentation to its project from the project's menu.
fn new_presentation(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) {
    workspace.update(cx, |this, cx| {
        this.open_blank(DiagramKind::Flowchart, cx);
        this.add_presentation(cx);
    });
    settle(cx);
}

fn slide_ids(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> Vec<SlideId> {
    workspace.read_with(cx, |this, _| {
        this.presentation()
            .map(|p| p.slides.iter().map(|s| s.id).collect())
            .unwrap_or_default()
    })
}

#[gpui::test]
fn creating_a_presentation_opens_it_with_a_title_slide(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    new_presentation(cx, &workspace);
    let (open, layouts, items) = workspace.read_with(cx, |this, _| {
        let doc = this.doc().unwrap();
        (
            this.slides_open(),
            this.presentation()
                .map(|p| p.slides.iter().map(|s| s.layout).collect::<Vec<_>>())
                .unwrap_or_default(),
            doc.presentations().len(),
        )
    });
    assert!(open);
    assert_eq!(layouts, [SlideLayout::Title]);
    assert_eq!(items, 1);
    assert!(cx.debug_bounds("slide-thumb-0").is_some());
}

#[gpui::test]
fn adding_a_slide_puts_the_chosen_layout_after_the_one_shown(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    new_presentation(cx, &workspace);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.run_cmd(
                crate::commands::Cmd::AddSlide(SlideLayout::DiagramTitle),
                window,
                cx,
            )
        })
    });
    settle(cx);
    let (layouts, shown) = workspace.read_with(cx, |this, _| {
        let presentation = this.presentation().unwrap();
        (
            presentation
                .slides
                .iter()
                .map(|s| s.layout)
                .collect::<Vec<_>>(),
            this.slide_index(),
        )
    });
    assert_eq!(layouts, [SlideLayout::Title, SlideLayout::DiagramTitle]);
    assert_eq!(shown, Some(1));
    assert!(cx.debug_bounds("slide-thumb-1").is_some());
}

#[gpui::test]
fn dragging_a_thumbnail_below_another_moves_the_slide(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    new_presentation(cx, &workspace);
    for layout in [SlideLayout::TitleText, SlideLayout::Blank] {
        workspace.update(cx, |this, cx| this.add_slide(layout, cx));
    }
    settle(cx);
    let before = slide_ids(cx, &workspace);
    let first = cx
        .debug_bounds("slide-thumb-0")
        .expect("first thumbnail drawn");
    let last = cx
        .debug_bounds("slide-thumb-2")
        .expect("last thumbnail drawn");
    let from = first.center();
    let to = point(last.center().x, last.bottom() - px(2.0));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    for step in 1..=6 {
        let y = from.y + (to.y - from.y) * (step as f32 / 6.0);
        cx.simulate_mouse_move(point(from.x, y), MouseButton::Left, Modifiers::none());
    }
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    settle(cx);
    let after = slide_ids(cx, &workspace);
    assert_eq!(after, [before[1], before[2], before[0]]);
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(slide_ids(cx, &workspace), before);
}

#[gpui::test]
fn a_title_written_in_place_is_one_undo_step(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    new_presentation(cx, &workspace);
    cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.slides_write(Target::Title, None, window, cx)
        })
    });
    settle(cx);
    for text in ["Pro", "Proposta"] {
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.slides
                    .title_input
                    .update(cx, |state, cx| state.set_value(text, window, cx));
                this.slides_text_changed(window, cx);
            })
        });
    }
    workspace.update(cx, |this, cx| this.slides_commit(cx));
    settle(cx);
    let title = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |this, _| {
            this.presentation().unwrap().slides[0].title.text.clone()
        })
    };
    assert_eq!(title(cx), "Proposta");
    assert!(workspace.read_with(cx, |this, _| this.doc().unwrap().dirty));
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    assert_eq!(title(cx), "");
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(true, cx)));
    settle(cx);
    assert_eq!(title(cx), "Proposta");
}

#[gpui::test]
fn the_pdf_export_has_one_page_per_slide(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    new_presentation(cx, &workspace);
    let model = workspace.update(cx, |this, cx| {
        this.add_slide(SlideLayout::DiagramTitle, cx);
        this.add_slide(SlideLayout::TitleText, cx);
        this.doc()
            .unwrap()
            .models()
            .first()
            .map(|(id, _, _)| id.clone())
    });
    let model: ModelId = model.unwrap();
    workspace.update(cx, |this, cx| {
        let slide = this.presentation().unwrap().slides[1].id;
        this.select_slide(slide, cx);
        this.slides_step("diagram", |presentation| {
            cardinal_core::presentation::edit::set_diagram(
                presentation,
                slide,
                Some(cardinal_core::presentation::SlideDiagram {
                    model,
                    crop: cardinal_core::presentation::DiagramCrop::Whole,
                }),
            )
        });
    });
    settle(cx);
    let path = std::env::temp_dir().join(format!("cardinal-slides-{}.pdf", std::process::id()));
    workspace.update(cx, |this, cx| {
        let doc = this.doc().unwrap();
        let (id, presentation) = (doc.id, doc.active_presentation.clone().unwrap());
        this.write_slides(id, &presentation, path.clone(), SlidesFormat::Pdf, cx);
    });
    cx.run_until_parked();
    settle(cx);
    let bytes = std::fs::read(&path).expect("the PDF was written");
    std::fs::remove_file(&path).ok();
    assert!(bytes.starts_with(b"%PDF"));
    let pages = workspace.read_with(cx, |this, _| {
        let doc = this.doc().unwrap();
        let markup =
            super::export::slides_markup(&doc.project(), doc.presentation().unwrap()).unwrap();
        cardinal_paper::compile(&markup, crate::paper::today())
            .unwrap()
            .len()
    });
    assert_eq!(pages, 3);
}

#[gpui::test]
fn a_project_diagram_stays_untouched_by_slide_edits(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    new_presentation(cx, &workspace);
    workspace.update(cx, |this, cx| this.add_slide(SlideLayout::TitleText, cx));
    settle(cx);
    let diagram: Diagram = workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.clone());
    cx.update(|_, cx| workspace.update(cx, |this, cx| this.undo(false, cx)));
    settle(cx);
    let (slides, now) = workspace.read_with(cx, |this, _| {
        (
            this.presentation().unwrap().slides.len(),
            this.doc().unwrap().diagram.clone(),
        )
    });
    assert_eq!(slides, 1);
    assert_eq!(now, diagram);
}
