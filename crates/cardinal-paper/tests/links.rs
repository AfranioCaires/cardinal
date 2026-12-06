#![allow(clippy::unwrap_used)] // Helpers outside #[test] build fixtures and should fail loudly.

use cardinal_core::model::RichText;
use cardinal_core::paper::{BlockId, BlockKind, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_interop::dsl;
use cardinal_paper::{
    broken_links, compile, to_html, to_markdown, to_typst, Aesthetic, Date, Labels, Markup,
};

const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 5,
};

const SALES: &str = r#"
model logical "Vendas"

table pedido {
  id: INT pk;
}
"#;

fn labels() -> Labels {
    Labels {
        diagram: "Diagrama".into(),
        contents: "Sumário".into(),
        missing_diagram: "Diagrama removido".into(),
        ..Labels::default()
    }
}

fn aesthetic() -> Aesthetic {
    Aesthetic::builtin("especime").unwrap().unwrap()
}

fn svg(_: &ModelId, _: &DiagramCrop) -> Option<Vec<u8>> {
    Some(b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"></svg>".to_vec())
}

/// A project with the "Vendas" model and a second paper called "Plano", and a paper that holds `blocks`.
fn setup(blocks: Vec<BlockKind>) -> (Project, Paper) {
    let mut project = Project::new("p");
    let model = project.add_model(dsl::parse(SALES).unwrap().diagram);
    project.add_paper("Plano");
    let mut paper = Paper::new(ModelId("m99".into()), "Arquitetura");
    for kind in blocks {
        let kind = match kind {
            BlockKind::Diagram { width, .. } => BlockKind::Diagram {
                model: model.clone(),
                width,
                crop: Default::default(),
            },
            other => other,
        };
        paper.push(kind);
    }
    (project, paper)
}

fn diagram() -> BlockKind {
    BlockKind::Diagram {
        model: ModelId::default(),
        width: 1.0,
        crop: Default::default(),
    }
}

/// The text with runs of white space as one space, as links split the text Typst extracts.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn typst(project: &Project, paper: &Paper) -> Markup {
    to_typst(paper, project, &aesthetic(), &labels(), &svg)
}

fn html(project: &Project, paper: &Paper) -> String {
    to_html(paper, project, &aesthetic(), &labels(), &svg)
}

#[test]
fn a_heading_link_resolves_in_the_typst_output() {
    let (project, paper) = setup(vec![
        BlockKind::paragraph("veja [o escopo](#escopo-do-projeto)"),
        BlockKind::heading(1, "Escopo do Projeto"),
    ]);
    let markup = typst(&project, &paper);
    assert!(markup.source.contains("#underline(link(<sec-2>)"));
    assert!(markup.source.contains("<sec-2>"));
    let text = flat(&compile(&markup, TODAY).unwrap().text());
    assert!(text.contains("veja o escopo"), "{text}");
    assert!(!text.contains("](#"), "{text}");
}

#[test]
fn a_figure_reference_with_an_empty_label_reads_the_figure_number() {
    let (project, paper) = setup(vec![diagram(), BlockKind::paragraph("ver [](#fig:vendas)")]);
    let markup = typst(&project, &paper);
    assert!(markup.source.contains("<fig-1>"));
    let text = flat(&compile(&markup, TODAY).unwrap().text());
    assert!(text.contains("ver Diagrama 1"), "{text}");
    assert!(text.contains("Diagrama 1 — Vendas"), "{text}");
}

#[test]
fn a_link_to_another_document_is_underlined_but_does_not_jump_in_the_pdf() {
    let (project, paper) = setup(vec![BlockKind::paragraph("leia [o plano](doc:plano)")]);
    let markup = typst(&project, &paper);
    assert!(!markup.source.contains("link("));
    let text = flat(&compile(&markup, TODAY).unwrap().text());
    assert!(text.contains("leia o plano"), "{text}");
}

#[test]
fn a_broken_link_is_drawn_as_text_and_reported() {
    let (project, paper) = setup(vec![
        BlockKind::paragraph("[a](#nada) [b](#fig:Outro) [c](doc:Ninguem) [d](#escopo)"),
        BlockKind::heading(1, "Escopo"),
    ]);
    let targets: Vec<String> = broken_links(&paper, &project)
        .into_iter()
        .map(|link| link.target)
        .collect();
    assert_eq!(targets, vec!["#nada", "#fig:Outro", "doc:Ninguem"]);
    let broken = broken_links(&paper, &project);
    assert_eq!(broken.first().map(|b| b.block), Some(BlockId(1)));
    assert_eq!(broken.first().map(|b| b.label.as_str()), Some("a"));
    let markup = typst(&project, &paper);
    assert_eq!(markup.source.matches("link(").count(), 1);
    compile(&markup, TODAY).unwrap();
}

#[test]
fn links_in_table_cells_are_checked_too() {
    let (project, paper) = setup(vec![BlockKind::Table {
        rows: vec![vec![RichText::new("[x](#nada)")]],
    }]);
    assert_eq!(broken_links(&paper, &project).len(), 1);
}

#[test]
fn the_markdown_keeps_links_as_written() {
    let (project, paper) = setup(vec![BlockKind::paragraph(
        "[a](#fig:Vendas) e [b](doc:Plano)",
    )]);
    let text = to_markdown(&paper, &project, &labels()).lines.join("\n");
    assert_eq!(text, "[a](#fig:Vendas) e [b](doc:Plano)");
}

#[test]
fn the_html_escapes_text() {
    let (project, paper) = setup(vec![
        BlockKind::paragraph("<script>alert(\"x\")</script> & mais"),
        BlockKind::heading(1, "A <b> tag"),
    ]);
    let page = html(&project, &paper);
    assert!(!page.contains("<script>"));
    assert!(page.contains("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; mais"));
    assert!(page.contains("A &lt;b&gt; tag"));
}

#[test]
fn the_html_gives_headings_ids() {
    let (project, paper) = setup(vec![BlockKind::heading(2, "Visão Geral")]);
    assert!(html(&project, &paper).contains("<h2 id=\"visão-geral\">Visão Geral</h2>"));
}

#[test]
fn the_html_links_to_headings_and_figures_as_anchors() {
    let (project, paper) = setup(vec![
        BlockKind::heading(1, "Escopo"),
        BlockKind::paragraph("[ir](#escopo) [fig](#fig:Vendas) [doc](doc:Plano)"),
        diagram(),
    ]);
    let page = html(&project, &paper);
    assert!(page.contains("<a href=\"#escopo\">ir</a>"));
    assert!(page.contains("<a href=\"#fig:3\">fig</a>"));
    assert!(page.contains("<figure id=\"fig:3\">"));
    assert!(page.contains(" doc"), "a document link is only text");
    assert!(!page.contains("href=\"#doc"));
}

#[test]
fn the_html_table_of_contents_links_each_heading() {
    let (project, paper) = setup(vec![
        BlockKind::Toc,
        BlockKind::heading(1, "Escopo"),
        BlockKind::heading(2, "Limites"),
    ]);
    let page = html(&project, &paper);
    assert!(page.contains("<li class=\"toc-1\"><a href=\"#escopo\">Escopo</a></li>"));
    assert!(page.contains("<li class=\"toc-2\"><a href=\"#limites\">Limites</a></li>"));
    assert!(page.contains("Sumário"));
}

#[test]
fn the_html_inlines_the_diagram_svg_and_the_aesthetic_tokens() {
    let (project, paper) = setup(vec![diagram()]);
    let page = html(&project, &paper);
    assert!(page.contains("<svg xmlns"));
    assert!(!page.contains("<?xml"));
    assert!(page.contains("Diagrama 1 — Vendas"));
    assert!(page.contains("--ink: #0a0a0a"));
}

#[test]
fn the_html_nests_list_items_by_level() {
    let item = |level: u8, text: &str| BlockKind::ListItem {
        ordered: false,
        level,
        text: RichText::new(text),
    };
    let (project, paper) = setup(vec![item(0, "a"), item(1, "b"), item(0, "c")]);
    assert!(html(&project, &paper).contains("<ul><li>a<ul><li>b</li></ul></li><li>c</li></ul>"));
}

#[test]
fn a_broken_link_is_underlined_with_dashes_and_a_found_one_is_not() {
    let (project, paper) = setup(vec![BlockKind::paragraph("[a](#nada) [b](doc:plano)")]);
    let source = typst(&project, &paper).source;
    assert_eq!(source.matches("#B42318").count(), 1);
    assert!(source.contains("#underline[#\"b\"]"), "{source}");
}

#[test]
fn the_link_targets_list_figures_sections_and_other_documents() {
    let (project, paper) = setup(vec![BlockKind::heading(1, "Escopo do Projeto"), diagram()]);
    let targets = cardinal_paper::link_targets(&paper, &project);
    assert_eq!(targets.figures.len(), 1);
    assert_eq!(targets.figures[0].target, "#fig:Vendas");
    assert_eq!(targets.sections[0].target, "#escopo-do-projeto");
    assert_eq!(targets.documents.len(), 1);
    assert_eq!(targets.documents[0].target, "doc:Plano");
}

#[test]
fn a_link_leads_to_its_block_or_its_document_and_a_broken_one_to_nothing() {
    use cardinal_paper::Destination;
    let (project, paper) = setup(vec![BlockKind::heading(1, "Escopo"), diagram()]);
    let at = |target| cardinal_paper::destination_of(&paper, &project, target);
    assert_eq!(at("#escopo"), Some(Destination::Block(BlockId(1))));
    assert_eq!(at("#fig:vendas"), Some(Destination::Block(BlockId(2))));
    assert!(matches!(at("doc:Plano"), Some(Destination::Document(_))));
    assert_eq!(at("#nada"), None);
    let links = cardinal_paper::links_of("a [b](#escopo) c");
    assert_eq!(links[0].target, "#escopo");
    assert_eq!(links[0].label, 3..4);
}
