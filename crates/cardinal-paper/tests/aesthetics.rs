#![allow(clippy::unwrap_used)] // Helpers outside #[test] build fixtures and should fail loudly.

use cardinal_core::model::RichText;
use cardinal_core::paper::{BlockKind, Cover, Paper, Status};
use cardinal_core::project::{ModelId, Project};
use cardinal_paper::{
    compile, to_typst, Aesthetic, CoverGhost, CoverKey, Date, GhostShape, Labels, LookLabels, Pages,
};

const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 3,
};

const TIMELINE: [(&str, &str); 6] = [
    ("13:58", "Deploy da API de Faturamento 4.18.0 em Campinas."),
    (
        "14:06",
        "Primeira nota fica em Em emissão por mais de 5 min.",
    ),
    (
        "14:11",
        "Alerta fila_nfe_idade acima de 300 s dispara para o plantão.",
    ),
    (
        "14:26",
        "Causa achada: campo serie enviado como texto pela 4.18.0.",
    ),
    ("14:31", "Rollback para 4.17.2 iniciado."),
    (
        "14:53",
        "Fila vazia. 1.191 notas autorizadas, 93 descartadas.",
    ),
];

const ACTIONS: [(&str, &str, &str, &str); 3] = [
    (
        "Fila de mensagens mortas para nfe.emitir.",
        "Thiago N. Bastos",
        "10 dez.",
        "Concluída",
    ),
    (
        "Teste de contrato API e Emissor no CI.",
        "Renata Albuquerque",
        "17 dez.",
        "Em andamento",
    ),
    (
        "Deploy canário só em Campinas por 30 min.",
        "Felipe Sant'Anna",
        "20 dez.",
        "Aberta",
    ),
];

fn row(cells: &[&str]) -> Vec<RichText> {
    cells.iter().map(|cell| RichText::new(cell)).collect()
}

/// The incident report every aesthetic of the acervo shows: a cover figure, a timeline, a cause and actions.
fn incident() -> Paper {
    let mut paper = Paper::new(ModelId("m1".into()), "Notas presas em emissão");
    paper.props.code = "INC-2026-118".into();
    paper.props.version = "1.0".into();
    paper.props.highlight = "47 min".into();
    paper.props.status = Status::Approved;
    paper.props.cover = Cover::Light;
    paper.push(BlockKind::paragraph(
        "Uma versão da API mandou a série da nota como texto; o Emissor recusou em silêncio e a fila parou por 47 minutos.",
    ));
    paper.push(BlockKind::heading(1, "Linha do tempo"));
    let mut rows = vec![row(&["Hora", "Evento"])];
    rows.extend(TIMELINE.iter().map(|(time, what)| row(&[time, what])));
    paper.push(BlockKind::Table { rows });
    paper.push(BlockKind::heading(1, "Causa raiz"));
    paper.push(BlockKind::paragraph(
        "A versão 4.18.0 trocou o serializador e passou a mandar a série como texto. O Emissor rejeitou a mensagem sem fazer ack, então nada apareceu nos erros.",
    ));
    paper.push(BlockKind::Quote {
        text: RichText::new("O teste de contrato entre a API e o Emissor não existia."),
    });
    paper.push(BlockKind::heading(1, "Ações"));
    let mut rows = vec![row(&["Ação", "Responsável", "Prazo", "Situação"])];
    rows.extend(
        ACTIONS
            .iter()
            .map(|(what, who, due, state)| row(&[what, who, due, state])),
    );
    paper.push(BlockKind::Table { rows });
    paper.push(BlockKind::ListItem {
        ordered: false,
        level: 0,
        text: RichText::new("Aviso automático ao Fiscal acima de 100 notas presas."),
    });
    paper.push(BlockKind::ListItem {
        ordered: false,
        level: 0,
        text: RichText::new("Revisar a ADR-007 com o caso de mensagem rejeitada."),
    });
    paper
}

fn labels() -> Labels {
    Labels {
        diagram: "Diagrama".into(),
        missing_diagram: "Diagrama removido".into(),
        empty_diagram: "Diagrama".into(),
        contents: "Sumário".into(),
        kind: "Relatório de incidente".into(),
        date_pattern: "[day].[month].[year]".into(),
        version: "versão".into(),
        status: "Encerrado".into(),
        look: LookLabels {
            from: "De".into(),
            to: "Para".into(),
            subject: "Assunto".into(),
            date: "Data".into(),
            code: "Código".into(),
            author: "Elaborado por".into(),
            control: "Controle do documento".into(),
            state: "Situação".into(),
            summary: "Resumo".into(),
            logo: "Logo".into(),
            page: "Página".into(),
            of: "de".into(),
        },
        ..Labels::default()
    }
}

fn render(slug: &str) -> Pages {
    render_paper(slug, &incident(), false)
}

fn render_paper(slug: &str, paper: &Paper, dark: bool) -> Pages {
    let mut aesthetic = Aesthetic::builtin(slug).unwrap().unwrap();
    if dark {
        aesthetic = aesthetic.on_dark("#111111");
    }
    let mut project = Project::new("Incidentes");
    project.author = "Santa Helena Distribuidora".into();
    let markup = to_typst(
        paper,
        &project,
        &aesthetic,
        &labels(),
        &|_: &ModelId, _: &cardinal_core::presentation::DiagramCrop| None,
    );
    compile(&markup, TODAY).unwrap_or_else(|e| panic!("{slug}: {e}"))
}

#[test]
fn every_aesthetic_lays_out_the_incident_report() {
    for slug in Aesthetic::builtin_slugs() {
        let pages = render(slug);
        let text = pages.text().to_lowercase();
        assert!(text.contains("notas presas"), "{slug}");
        assert!(text.contains("linha do tempo"), "{slug}");
        assert!(text.contains("14:26"), "{slug}");
        assert!(!pages.is_empty(), "{slug}");
        if let Ok(dir) = std::env::var("CARDINAL_AESTHETICS_OUT") {
            std::fs::write(format!("{dir}/{slug}.pdf"), pages.pdf().unwrap()).unwrap();
        }
    }
}

#[test]
fn every_aesthetic_marks_the_title_of_its_cover_with_the_box_it_is_drawn_in() {
    for slug in Aesthetic::builtin_slugs() {
        let pages = render(slug);
        let fields = pages.cover_fields();
        let title = fields
            .iter()
            .find(|f| f.key == CoverKey::Title)
            .unwrap_or_else(|| panic!("{slug}: no title field in {fields:?}"));
        assert_eq!(title.page, 0, "{slug}");
        let (w, h) = pages.page_size(0).unwrap();
        for field in &fields {
            assert!(field.w > 1.0 && field.h > 1.0, "{slug}: {field:?}");
            assert!(field.size > 4.0, "{slug}: {field:?}");
            assert!(
                field.x >= 0.0 && field.x + field.w <= w + 0.5,
                "{slug}: {field:?}"
            );
            assert!(
                field.y >= 0.0 && field.y + field.h <= h + 0.5,
                "{slug}: {field:?}"
            );
        }
    }
}

#[test]
fn the_specimen_cover_marks_every_tag_that_comes_from_the_paper() {
    let fields = render("especime").cover_fields();
    for key in [
        CoverKey::Code,
        CoverKey::Version,
        CoverKey::Date,
        CoverKey::Status,
    ] {
        assert!(fields.iter().any(|f| f.key == key), "{key:?} in {fields:?}");
    }
}

#[test]
fn the_corporate_cover_marks_the_control_block() {
    let fields = render("corporativo").cover_fields();
    let title = fields.iter().find(|f| f.key == CoverKey::Title).unwrap();
    let code = fields.iter().rfind(|f| f.key == CoverKey::Code).unwrap();
    assert!(code.y > title.y, "the control block sits under the title");
    assert!(title.size > code.size * 2.0, "{title:?} against {code:?}");
}

#[test]
fn a_long_title_is_marked_over_every_line_it_wraps_to() {
    let aesthetic = Aesthetic::builtin("especime").unwrap().unwrap();
    let mut paper = incident();
    paper.name =
        "Arquitetura do faturamento eletrônico de notas fiscais do ERP da distribuidora".into();
    let markup = to_typst(
        &paper,
        &Project::new("p"),
        &aesthetic,
        &labels(),
        &|_: &ModelId, _: &cardinal_core::presentation::DiagramCrop| None,
    );
    let pages = compile(&markup, TODAY).unwrap();
    let short = render("especime").cover_fields();
    let short = short.iter().find(|f| f.key == CoverKey::Title).unwrap();
    let fields = pages.cover_fields();
    let long = fields.iter().find(|f| f.key == CoverKey::Title).unwrap();
    let (w, _) = pages.page_size(0).unwrap();
    assert!(long.w < w, "{long:?}");
    assert!(long.h > short.h * 1.5, "{long:?} wraps against {short:?}");
}

#[test]
fn the_memorando_has_no_cover_page_and_leads_with_from_and_to() {
    let pages = render("memorando");
    let first = pages.text();
    assert!(first.contains("De"));
    assert!(first.contains("Assunto"));
    assert_eq!(
        pages.block_marks().first().map(|m| m.page),
        Some(0),
        "the first block starts on page 1"
    );
}

#[test]
fn the_cover_of_grade_suica_leads_with_the_figure() {
    let pages = render("grade-suica");
    let text = pages.text();
    assert!(text.contains("47"));
    assert!(text.contains("min"));
}

#[test]
fn the_corporate_cover_shows_the_control_block_and_the_logo_box_when_there_is_no_logo() {
    let text = render("corporativo").text();
    assert!(text.contains("Controle do documento"));
    assert!(text.contains("INC-2026-118"));
    assert!(text.contains("LOGO"));
}

#[test]
fn the_academic_page_sets_the_first_paragraph_as_the_abstract() {
    let text = render("academico").text();
    assert!(text.contains("Resumo."));
}

#[test]
fn a_dither_document_embeds_one_bit_pictures() {
    let aesthetic = Aesthetic::builtin("dither").unwrap().unwrap();
    let markup = to_typst(
        &incident(),
        &Project::new("p"),
        &aesthetic,
        &labels(),
        &|_: &ModelId, _: &cardinal_core::presentation::DiagramCrop| None,
    );
    let paths: Vec<_> = markup.files.iter().map(|(path, _)| path.as_str()).collect();
    assert!(paths.contains(&"/dither/figure.png"));
    assert!(paths.contains(&"/dither/strip.png"));
}

/// The incident report without its code and its version.
fn unnumbered() -> Paper {
    let mut paper = incident();
    paper.props.code.clear();
    paper.props.version.clear();
    paper
}

/// The names the ghosts of `key` draw, and whether each is where the text goes.
fn drawn(ghosts: &[CoverGhost], key: CoverKey) -> Vec<(&str, bool)> {
    ghosts
        .iter()
        .filter(|ghost| ghost.field.key == key)
        .filter_map(|ghost| match &ghost.shape {
            GhostShape::Text { text, value, .. } => Some((text.as_str(), *value)),
            GhostShape::Frame { .. } => None,
        })
        .collect()
}

#[test]
fn every_cover_keeps_a_place_for_the_code_and_the_version_it_has_not_got() {
    for (slug, code, version) in [
        (
            "academico",
            vec![("  ·  ", false), ("Código", true)],
            vec![],
        ),
        (
            "caderno-tecnico",
            vec![("Código", true)],
            vec![("VERSÃO", false), ("+", true)],
        ),
        ("corporativo", vec![("+", true)], vec![("+", true)]),
        (
            "despojado",
            vec![("código", true)],
            vec![("+", true), ("versão", false)],
        ),
        ("dither", vec![("CÓDIGO", true), ("  ·  ", false)], vec![]),
        ("especime", vec![("CÓDIGO", true)], vec![("VERSÃO", true)]),
        (
            "grade-suica",
            vec![("Código", true)],
            vec![("+", true), ("VERSÃO", false)],
        ),
        ("memorando", vec![("Código", true)], vec![]),
    ] {
        for dark in [false, true] {
            let pages = render_paper(slug, &unnumbered(), dark);
            let ghosts = pages.cover_ghosts();
            assert_eq!(drawn(&ghosts, CoverKey::Code), code, "{slug}");
            assert_eq!(drawn(&ghosts, CoverKey::Version), version, "{slug}");
            let (w, h) = pages.page_size(0).unwrap();
            for ghost in &ghosts {
                let field = &ghost.field;
                assert_eq!(field.page, 0, "{slug}: {ghost:?}");
                assert!(field.w > 1.0 && field.h > 0.0, "{slug}: {ghost:?}");
                assert!(
                    field.x >= 0.0 && field.x + field.w <= w,
                    "{slug}: {ghost:?}"
                );
                assert!(
                    field.y >= 0.0 && field.y + field.h <= h,
                    "{slug}: {ghost:?}"
                );
            }
        }
    }
}

#[test]
fn a_cover_with_its_code_and_version_has_no_ghosts() {
    for slug in Aesthetic::builtin_slugs() {
        assert_eq!(render(slug).cover_ghosts(), [], "{slug}");
    }
}

#[test]
fn an_empty_code_or_version_prints_nothing_but_the_labels_of_the_control_block() {
    for slug in Aesthetic::builtin_slugs() {
        let mut paper = Paper::new(ModelId("m1".into()), "Notas presas em emissão");
        paper.props.cover = Cover::Light;
        let text = render_paper(slug, &paper, false).text().to_lowercase();
        assert!(!text.contains('+'), "{slug}");
        assert_eq!(text.contains("versão"), slug == "corporativo", "{slug}");
    }
}

#[test]
fn the_version_note_of_the_caderno_sits_in_the_same_place_empty_and_filled() {
    let mut paper = unnumbered();
    let empty = render_paper("caderno-tecnico", &paper, false).cover_ghosts();
    let place = empty
        .iter()
        .find(|g| {
            matches!(g.shape, GhostShape::Text { value: true, .. })
                && g.field.key == CoverKey::Version
        })
        .unwrap()
        .field;
    paper.props.version = "1.0".into();
    let filled = render_paper("caderno-tecnico", &paper, false).cover_fields();
    let filled = filled.iter().find(|f| f.key == CoverKey::Version).unwrap();
    assert!(
        (place.y + place.h - filled.y - filled.h).abs() < 0.1,
        "{place:?} and {filled:?}"
    );
}

#[test]
fn ghosts_move_none_of_the_texts_the_cover_prints() {
    let mut unlabelled = labels();
    unlabelled.look.code.clear();
    let mut project = Project::new("Incidentes");
    project.author = "Santa Helena Distribuidora".into();
    for slug in ["academico", "despojado", "dither", "memorando"] {
        let aesthetic = Aesthetic::builtin(slug).unwrap().unwrap();
        let markup = to_typst(
            &unnumbered(),
            &project,
            &aesthetic,
            &unlabelled,
            &|_: &ModelId, _: &cardinal_core::presentation::DiagramCrop| None,
        );
        let bare = compile(&markup, TODAY).unwrap().cover_fields();
        let fields = render_paper(slug, &unnumbered(), false).cover_fields();
        for key in [CoverKey::Title, CoverKey::Date] {
            let place = |fields: &[cardinal_paper::CoverField]| {
                fields.iter().find(|f| f.key == key).map(|f| (f.x, f.y))
            };
            assert_eq!(place(&bare), place(&fields), "{slug} {key:?}");
        }
    }
}

#[test]
fn the_code_in_the_letterhead_of_a_memorando_changes_in_place_on_its_first_page_only() {
    let mut paper = incident();
    for _ in 0..60 {
        paper.push(BlockKind::paragraph("Aviso ao Fiscal."));
    }
    let pages = render_paper("memorando", &paper, false);
    assert!(pages.len() > 1);
    let codes: Vec<_> = pages
        .cover_fields()
        .into_iter()
        .filter(|f| f.key == CoverKey::Code)
        .map(|f| f.page)
        .collect();
    assert_eq!(codes, [0]);
}

#[test]
fn the_figure_of_grade_suica_shrinks_to_stay_on_its_band() {
    let mut paper = unnumbered();
    paper.props.highlight = "1.284.930 notas presas".into();
    let pages = render_paper("grade-suica", &paper, false);
    let fields = pages.cover_fields();
    let figure = fields
        .iter()
        .find(|f| f.key == CoverKey::Highlight)
        .unwrap();
    let (w, _) = pages.page_size(0).unwrap();
    assert!(
        figure.x + figure.w <= w - figure.x + 0.5,
        "{figure:?} on {w}"
    );
    assert!(figure.w > w * 0.5, "{figure:?} on {w}");
}

#[test]
fn a_grade_suica_without_a_figure_leads_with_its_title_once() {
    let mut paper = unnumbered();
    paper.props.highlight.clear();
    paper.name = "Migração do faturamento para o PostgreSQL".into();
    let pages = render_paper("grade-suica", &paper, false);
    let fields = pages.cover_fields();
    assert!(
        !fields.iter().any(|f| f.key == CoverKey::Highlight),
        "{fields:?}"
    );
    let long = "Arquitetura do faturamento eletrônico de notas fiscais do ERP da distribuidora ";
    paper.name = long.repeat(2);
    let tall = render_paper("grade-suica", &paper, false);
    let tall = tall.cover_fields();
    let tall = tall.iter().find(|f| f.key == CoverKey::Title).unwrap();
    assert!(tall.y + tall.h < 842.0 * 0.7, "{tall:?} stays on the band");
    let titles: Vec<_> = fields.iter().filter(|f| f.key == CoverKey::Title).collect();
    let [title] = titles.as_slice() else {
        panic!("{fields:?}")
    };
    let (w, h) = pages.page_size(0).unwrap();
    assert!(title.x + title.w <= w - title.x + 0.5, "{title:?} on {w}");
    assert!(
        title.y > 0.0 && title.y + title.h < h * 0.7,
        "{title:?} on {h}"
    );
}
