#![allow(clippy::unwrap_used)] // Helpers outside #[test] build fixtures and should fail loudly.

use std::time::{Duration, Instant};

use cardinal_core::model::{Diagram, DiagramKind, Flag, Mark, RichText};
use cardinal_core::paper::{edit, BlockKind, CalloutTone, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_paper::{
    builtin_templates, compile, sections, to_typst, Aesthetic, CalloutLabels, Date, Labels,
    LiveLabels, Markup,
};

const DIAGRAM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="120" viewBox="0 0 240 120">
<rect x="10" y="30" width="80" height="60" fill="#f4f4f4" stroke="#0a0a0a"/>
<rect x="150" y="30" width="80" height="60" fill="#f4f4f4" stroke="#0a0a0a"/>
<line x1="90" y1="60" x2="150" y2="60" stroke="#0a0a0a"/>
</svg>"##;

const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 4,
};

fn labels() -> Labels {
    Labels {
        diagram: "Diagrama".into(),
        missing_diagram: "Diagrama removido".into(),
        empty_diagram: "Diagrama".into(),
        contents: "Sumário".into(),
        kind: "Documento de arquitetura".into(),
        date_pattern: "[day]/[month]/[year]".into(),
        version: "versão".into(),
        status: "Rascunho".into(),
        callout: Default::default(),
        look: Default::default(),
        live: LiveLabels::default(),
    }
}

fn especime() -> Aesthetic {
    Aesthetic::builtin("especime").unwrap().unwrap()
}

fn svg_for(_: &ModelId, _: &DiagramCrop) -> Option<Vec<u8>> {
    Some(DIAGRAM.as_bytes().to_vec())
}

fn markup(paper: &Paper, project: &Project) -> Markup {
    to_typst(paper, project, &especime(), &labels(), &svg_for)
}

/// A project with two diagrams and the architecture template, its diagram slots linked to them.
fn architecture() -> (Project, ModelId) {
    let mut project = Project::new("Faturamento ERP");
    project.author = "Equipe de Plataforma".into();
    let context = project.add_model(Diagram::new(DiagramKind::C4, "Contexto do Faturamento"));
    let containers = project.add_model(Diagram::new(DiagramKind::C4, "Containers"));
    let template = builtin_templates("pt-BR")
        .into_iter()
        .map(Result::unwrap)
        .find(|t| t.slug == "documento-de-arquitetura")
        .unwrap();
    let id = project.next_model_id();
    let mut paper = template.paper(id.clone(), "Faturamento ERP");
    let mut models = [context, containers].into_iter();
    for block in &mut paper.blocks {
        if let BlockKind::Diagram { model, .. } = &mut block.kind {
            *model = models.next().unwrap();
        }
    }
    project.papers.push(paper);
    (project, id)
}

#[test]
fn every_template_compiles_to_a_pdf_in_under_a_second() {
    let project = Project::new("p");
    let every = ["en", "es", "it", "pt-BR"]
        .into_iter()
        .flat_map(builtin_templates);
    for template in every {
        let template = template.unwrap();
        let paper = template.paper(ModelId("m1".into()), &template.title);
        let start = Instant::now();
        let pages = compile(&markup(&paper, &project), TODAY).unwrap();
        let bytes = pages.pdf().unwrap();
        let elapsed = start.elapsed();
        assert!(bytes.starts_with(b"%PDF"), "{}", template.slug);
        assert!(!pages.is_empty(), "{}", template.slug);
        assert!(
            elapsed < Duration::from_secs(1),
            "{} took {elapsed:?}",
            template.slug
        );
    }
}

#[test]
fn the_architecture_template_numbers_its_linked_diagrams() {
    let (project, id) = architecture();
    let paper = project.paper(&id).unwrap();
    let markup = markup(paper, &project);
    assert!(markup
        .source
        .contains("Diagrama 1 — Contexto do Faturamento"));
    assert!(markup.source.contains("Diagrama 2 — Containers"));
    assert_eq!(
        markup
            .files
            .iter()
            .filter(|(path, _)| path.ends_with(".svg"))
            .count(),
        2
    );
    let pages = compile(&markup, TODAY).unwrap();
    assert!(pages.len() >= 3, "got {} pages", pages.len());
    let text = pages.text();
    assert!(text.contains("Diagrama 2 — Containers"));
    assert!(text.contains("04/12/2026"), "the cover shows today's date");

    if let Ok(path) = std::env::var("CARDINAL_PAPER_PDF") {
        std::fs::write(path, pages.pdf().unwrap()).unwrap();
    }
}

#[test]
fn a_removed_diagram_shows_a_placeholder_and_takes_no_number() {
    let (mut project, id) = architecture();
    let first = project
        .paper(&id)
        .unwrap()
        .linked_models()
        .next()
        .unwrap()
        .clone();
    project.remove_model(&first);
    let paper = project.paper(&id).unwrap();
    let markup = markup(paper, &project);
    assert!(markup
        .source
        .contains("#placeholder(\"Diagrama removido\", height: 150pt)"));
    assert!(markup.source.contains("Diagrama 1 — Containers"));
    assert!(compile(&markup, TODAY).is_ok());
}

#[test]
fn user_text_with_typst_syntax_stays_text() {
    let tricky =
        r#"# * _ $x$ @ref <label> \ [link] "quote" // not a comment /* nor this */ `raw` = - + ~"#;
    let mut paper = Paper::new(ModelId("m1".into()), tricky);
    let heading = paper.push(BlockKind::heading(1, tricky));
    edit::mark(&mut paper, heading, 2..5, Mark::Set(Flag::Bold, true));
    paper.push(BlockKind::paragraph(tricky));
    paper.push(BlockKind::ListItem {
        ordered: true,
        level: 0,
        text: cardinal_core::model::RichText::new(tricky),
    });
    paper.push(BlockKind::Code {
        lang: "rust\"".into(),
        text: tricky.into(),
    });
    let pages = compile(&markup(&paper, &Project::new("p")), TODAY).unwrap();
    let text: String = pages.text().split_whitespace().collect();
    let expected: String = tricky.split_whitespace().collect();
    assert!(
        text.matches(&expected).count() >= 3,
        "the text came out as {text}"
    );
}

#[test]
fn every_block_reports_where_it_starts_in_reading_order() {
    let (project, id) = architecture();
    let paper = project.paper(&id).unwrap();
    let pages = compile(&markup(paper, &project), TODAY).unwrap();
    let marks = pages.block_marks();
    let order: Vec<_> = marks.iter().map(|m| m.block).collect();
    let expected: Vec<_> = paper.blocks.iter().map(|b| b.id).collect();
    assert_eq!(order, expected);
    assert!(
        marks.iter().all(|m| m.page >= 1),
        "nothing starts on the cover"
    );
    let (width, height) = pages.page_size(1).unwrap();
    assert!((width - 595.3).abs() < 1.0 && (height - 841.9).abs() < 1.0);
    for mark in &marks {
        assert!(
            mark.x > 0.0 && mark.x < width && mark.y > 0.0 && mark.y < height,
            "{mark:?}"
        );
    }
    let introduction = paper
        .blocks
        .iter()
        .position(
            |b| matches!(&b.kind, BlockKind::Heading { text, .. } if text.text == "Introdução"),
        )
        .unwrap();
    assert!(
        marks[introduction].page > marks[0].page,
        "the page break moves the introduction on"
    );
}

#[test]
fn a_logo_goes_on_the_cover() {
    let mut paper = Paper::new(ModelId("m1".into()), "Com logo");
    let logo = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#0a0a0a"/></svg>"##;
    paper.props.logo = Some(cardinal_core::model::Picture::from_bytes(
        "image/svg+xml",
        logo.as_bytes(),
    ));
    let markup = markup(&paper, &Project::new("p"));
    assert!(markup.files.iter().any(|(path, _)| path == "/logo.svg"));
    assert!(compile(&markup, TODAY).is_ok());
    let plain = to_typst(
        &Paper::new(ModelId("m1".into()), "x"),
        &Project::new("p"),
        &especime(),
        &labels(),
        &svg_for,
    );
    assert!(plain.source.contains("#let doc-logo = none"));
}

#[test]
fn reports_a_typst_error() {
    let markup = Markup {
        source: "#nope(".into(),
        files: Vec::new(),
        ..Markup::default()
    };
    assert!(matches!(
        compile(&markup, TODAY),
        Err(cardinal_paper::PaperError::Compile(_))
    ));
}

#[test]
fn sections_list_the_top_headings_with_the_page_they_start_on() {
    let (project, id) = architecture();
    let paper = project.paper(&id).unwrap();
    let pages = compile(&markup(paper, &project), TODAY).unwrap();
    let found = sections(paper, &pages.block_marks());
    let headings = paper
        .blocks
        .iter()
        .filter(|b| matches!(&b.kind, BlockKind::Heading { level: 1, text } if !text.text.trim().is_empty()))
        .count();
    assert_eq!(found.len(), headings);
    assert!(
        found.iter().all(|(_, page)| *page >= 2),
        "the cover holds no section: {found:?}"
    );
    assert!(found.windows(2).all(|w| w[0].1 <= w[1].1));
}

#[test]
fn every_template_in_every_language_lays_out_its_sections_after_the_cover() {
    let project = Project::new("p");
    for language in ["en", "es", "it", "pt-BR"] {
        let templates = builtin_templates(language);
        assert_eq!(templates.len(), 20, "{language}");
        for template in templates {
            let template = template.unwrap();
            let id = format!("{language}/{}", template.slug);
            let paper = template.paper(ModelId("m1".into()), &template.name);
            let labels = Labels {
                kind: template.kind.clone(),
                ..labels()
            };
            let markup = to_typst(&paper, &project, &especime(), &labels, &svg_for);
            let pages = compile(&markup, TODAY).unwrap_or_else(|e| panic!("{id}: {e}"));
            let headings = paper
                .blocks
                .iter()
                .filter(|b| {
                    matches!(&b.kind, BlockKind::Heading { level: 1, text } if !text.text.trim().is_empty())
                })
                .count();
            let found = sections(&paper, &pages.block_marks());
            assert_eq!(found.len(), headings, "{id}: {found:?}");
            assert!(
                found
                    .iter()
                    .all(|(_, page)| *page >= 2 && *page <= pages.len()),
                "{id}: {found:?}"
            );
            assert!(found.windows(2).all(|w| w[0].1 <= w[1].1), "{id}");
            if template.slug == "em-branco" {
                assert!(pages.len() <= 2, "{id}: {} pages", pages.len());
            } else {
                assert!(
                    (2..=14).contains(&pages.len()),
                    "{id}: {} pages",
                    pages.len()
                );
                assert!(!template.category.is_empty(), "{id} has no category");
                assert!(!template.code.is_empty(), "{id} has no code");
            }

            if let Ok(dir) = std::env::var("CARDINAL_PAPER_TEMPLATE_SVG") {
                let dir = std::path::Path::new(&dir).join(language);
                std::fs::create_dir_all(&dir).unwrap();
                for index in 0..pages.len().min(3) {
                    let name = format!("{}-{index}.svg", template.slug);
                    std::fs::write(dir.join(name), pages.svg(index).unwrap()).unwrap();
                }
            }
        }
    }
}

#[test]
fn a_cropped_diagram_asks_for_its_area_in_every_export() {
    use std::cell::RefCell;
    let (mut project, id) = architecture();
    let area = DiagramCrop::Area(cardinal_core::Rect::new(1.0, 2.0, 30.0, 40.0));
    let mut paper = project.paper(&id).unwrap().clone();
    for block in &mut paper.blocks {
        if let BlockKind::Diagram { crop, .. } = &mut block.kind {
            *crop = area;
        }
    }
    project.papers.clear();
    project.papers.push(paper.clone());
    let asked = RefCell::new(Vec::new());
    let svg = |_: &ModelId, crop: &DiagramCrop| {
        asked.borrow_mut().push(*crop);
        Some(DIAGRAM.as_bytes().to_vec())
    };
    to_typst(&paper, &project, &especime(), &labels(), &svg);
    cardinal_paper::to_html(&paper, &project, &especime(), &labels(), &svg);
    let asked = asked.into_inner();
    assert!(!asked.is_empty());
    assert!(asked.iter().all(|crop| *crop == area));
}

#[test]
fn a_document_without_a_cover_has_one_page_less() {
    let (project, id) = architecture();
    let paper = project.paper(&id).unwrap();
    let with = compile(
        &markup(paper, &project),
        Date {
            year: 2026,
            month: 12,
            day: 6,
        },
    )
    .unwrap();
    let without_markup = cardinal_paper::to_typst_with_cover(
        paper,
        &project,
        &especime(),
        &labels(),
        &svg_for,
        false,
    );
    assert!(!without_markup.source.contains("#cover("));
    let without = compile(
        &without_markup,
        Date {
            year: 2026,
            month: 12,
            day: 6,
        },
    )
    .unwrap();
    assert_eq!(without.len() + 1, with.len());
}

#[test]
fn every_bundled_aesthetic_lays_out_a_whole_document() {
    let (project, id) = architecture();
    let paper = project.paper(&id).unwrap();
    assert_eq!(Aesthetic::builtin_slugs().count(), 8);
    for slug in Aesthetic::builtin_slugs() {
        let mut paper = paper.clone();
        paper.props.aesthetic = slug.to_string();
        let aesthetic = Aesthetic::builtin(slug).unwrap().unwrap();
        let markup = to_typst(&paper, &project, &aesthetic, &labels(), &svg_for);
        let pages = compile(
            &markup,
            Date {
                year: 2026,
                month: 12,
                day: 6,
            },
        )
        .unwrap_or_else(|error| panic!("{slug}: {error}"));
        assert!(pages.len() > 1, "{slug}");
    }
}

#[test]
fn a_layout_no_longer_wanted_is_not_compiled() {
    let mut paper = Paper::new(ModelId("m1".into()), "Notes");
    edit::insert_block(&mut paper, None, BlockKind::paragraph("Hello"));
    let markup = markup(&paper, &Project::new("Notes"));
    assert!(cardinal_paper::compile_if(&markup, TODAY, || false).is_none());
    let pages = cardinal_paper::compile_if(&markup, TODAY, || true)
        .unwrap()
        .unwrap();
    assert!(!pages.is_empty());
}

#[test]
fn a_callout_calls_the_look_with_its_tone_and_label_in_every_aesthetic() {
    let project = Project::new("p");
    let mut paper = Paper::new(ModelId("m1".into()), "doc");
    for tone in CalloutTone::ALL {
        paper.push(BlockKind::Callout {
            tone,
            text: RichText::new("texto"),
        });
    }
    let labels = Labels {
        callout: CalloutLabels {
            note: "Nota".into(),
            ..Default::default()
        },
        ..labels()
    };
    for slug in Aesthetic::builtin_slugs() {
        let aesthetic = Aesthetic::builtin(slug).unwrap().unwrap();
        let markup = to_typst(&paper, &project, &aesthetic, &labels, &svg_for);
        assert!(markup
            .source
            .contains("#callout(rgb(29, 78, 216), \"Nota\")["));
        compile(&markup, TODAY).unwrap_or_else(|e| panic!("{slug}: {e}"));
    }
}

#[test]
fn a_footnote_is_numbered_in_typst_and_listed_at_the_end_of_the_html() {
    let project = Project::new("p");
    let mut paper = Paper::new(ModelId("m1".into()), "doc");
    for (body, heading) in [("in the title", true), ("in the text", false)] {
        let mut text = RichText::new("Claim");
        let caret = text.add_note(5..5).unwrap();
        assert!(text.replace(caret..caret, body, &[]));
        paper.push(if heading {
            BlockKind::Heading { level: 1, text }
        } else {
            BlockKind::Paragraph { text }
        });
    }
    paper.push(BlockKind::Toc);
    let written = markup(&paper, &project);
    assert_eq!(written.source.matches("#footnote[").count(), 2);
    compile(&written, TODAY).unwrap();
    let html = cardinal_paper::to_html(&paper, &project, &especime(), &labels(), &svg_for);
    assert!(html.contains("href=\"#fn:2\">2</a></sup>"));
    assert!(html.contains("<li id=\"fn:1\">in the title "));
    assert!(html.contains("<li id=\"fn:2\">in the text "));
    assert!(!html.contains("Claimin the title"));
}
