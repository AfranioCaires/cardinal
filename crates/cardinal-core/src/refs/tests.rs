use super::*;
use crate::presentation::edit::add_slide;
use crate::presentation::{SlideDiagram, SlideLayout};
use crate::{DiagramKind, ElementKind, Rect};

struct Fixture {
    project: Project,
    sales: ModelId,
    other: ModelId,
    client: ElementId,
    pointer: ElementId,
}

fn fixture() -> Fixture {
    let mut project = Project::new("p");
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "Sales");
    let client = diagram.add(
        ElementKind::Entity,
        Rect::new(0.0, 0.0, 100.0, 50.0),
        "Client",
    );
    let sales = project.add_model(diagram);
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Flow");
    let pointer = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 100.0, 50.0), "Go");
    let other = project.add_model(diagram);
    Fixture {
        project,
        sales,
        other,
        client,
        pointer,
    }
}

fn refs(project: &Project) -> Refs<'_> {
    Refs {
        project,
        live: None,
    }
}

fn point(fixture: &mut Fixture, target: &LinkTarget) {
    let link = refs(&fixture.project).link_to(target);
    let model = fixture.project.model_mut(&fixture.other).unwrap();
    model.diagram.get_mut(fixture.pointer).unwrap().link = link;
}

#[test]
fn every_kind_of_link_reads_back_as_its_target() {
    let mut fixture = fixture();
    let paper = fixture.project.add_paper("Spec");
    let block = fixture
        .project
        .paper_mut(&paper)
        .unwrap()
        .push(BlockKind::heading(1, "Intro"));
    let targets = [
        LinkTarget::Model(fixture.sales.clone()),
        LinkTarget::Element(fixture.sales.clone(), fixture.client),
        LinkTarget::Paper(paper.clone()),
        LinkTarget::Heading(paper, block),
    ];
    for target in targets {
        let refs = refs(&fixture.project);
        let link = refs.link_to(&target);
        assert!(is_project_link(&link));
        assert_eq!(refs.resolve(&link), Some(target));
    }
}

#[test]
fn an_address_and_a_link_to_a_removed_diagram_resolve_to_nothing() {
    let mut fixture = fixture();
    let link = refs(&fixture.project).link_to(&LinkTarget::Model(fixture.sales.clone()));
    fixture.project.remove_model(&fixture.sales);
    assert_eq!(refs(&fixture.project).resolve(&link), None);
    assert_eq!(refs(&fixture.project).resolve("https://example.com"), None);
}

#[test]
fn a_diagram_is_used_by_element_links_to_it_or_into_it() {
    let mut fixture = fixture();
    let target = LinkTarget::Element(fixture.sales.clone(), fixture.client);
    point(&mut fixture, &target);
    let linking = Use::Element {
        model: fixture.other.clone(),
        element: fixture.pointer,
    };
    let refs = refs(&fixture.project);
    assert_eq!(refs.uses_of_model(&fixture.sales), vec![linking.clone()]);
    assert_eq!(
        refs.uses_of_element(&fixture.sales, fixture.client),
        vec![linking]
    );
    assert!(refs.uses_of_model(&fixture.other).is_empty());
}

#[test]
fn documents_and_slides_that_draw_an_element_use_it() {
    let mut fixture = fixture();
    let diagram = |model: &ModelId, crop| BlockKind::Diagram {
        model: model.clone(),
        width: 1.0,
        crop,
    };
    let away = DiagramCrop::Area(Rect::new(500.0, 500.0, 10.0, 10.0));
    let paper = fixture.project.add_paper("Spec");
    let document = fixture.project.paper_mut(&paper).unwrap();
    let whole = document.push(diagram(&fixture.sales, DiagramCrop::Whole));
    let cropped = document.push(diagram(&fixture.sales, away));
    let presentation = fixture.project.add_presentation("Deck");
    let deck = fixture.project.presentation_mut(&presentation).unwrap();
    let slide = add_slide(deck, 0, SlideLayout::DiagramTitle);
    deck.slide_mut(slide).unwrap().diagram = Some(SlideDiagram {
        model: fixture.sales.clone(),
        crop: DiagramCrop::Whole,
    });
    let block = |block| Use::Block {
        paper: paper.clone(),
        block,
    };
    let shown = Use::Slide {
        presentation: presentation.clone(),
        slide,
    };
    let refs = refs(&fixture.project);
    assert_eq!(
        refs.uses_of_model(&fixture.sales),
        vec![block(whole), block(cropped), shown.clone()]
    );
    assert_eq!(
        refs.uses_of_element(&fixture.sales, fixture.client),
        vec![block(whole), shown]
    );
}

#[test]
fn a_figure_link_in_a_document_uses_the_diagram() {
    let mut fixture = fixture();
    let paper = fixture.project.add_paper("Spec");
    let document = fixture.project.paper_mut(&paper).unwrap();
    let drawn = document.push(BlockKind::Diagram {
        model: fixture.sales.clone(),
        width: 1.0,
        crop: DiagramCrop::Whole,
    });
    let text = document.push(BlockKind::paragraph("See [](#fig:sales)."));
    let blocks: Vec<BlockId> = refs(&fixture.project)
        .uses_of_model(&fixture.sales)
        .into_iter()
        .filter_map(|u| match u {
            Use::Block { block, .. } => Some(block),
            _ => None,
        })
        .collect();
    assert_eq!(blocks, vec![drawn, text]);
}

#[test]
fn the_diagram_being_edited_stands_in_for_the_one_the_project_holds() {
    let fixture = fixture();
    let mut live = fixture
        .project
        .model(&fixture.other)
        .unwrap()
        .diagram
        .clone();
    let link = refs(&fixture.project).link_to(&LinkTarget::Model(fixture.sales.clone()));
    live.get_mut(fixture.pointer).unwrap().link = link;
    let refs = Refs {
        project: &fixture.project,
        live: Some((&fixture.other, &live)),
    };
    assert_eq!(refs.uses_of_model(&fixture.sales).len(), 1);
}
