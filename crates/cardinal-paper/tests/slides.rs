#![allow(clippy::unwrap_used, clippy::expect_used)] // Helpers outside #[test] build fixtures and should fail loudly.

use std::collections::HashMap;
use std::fmt::Write as _;

use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::model::{Diagram, DiagramKind, ElementId, Picture, RichText};
use cardinal_core::paper::BlockKind;
use cardinal_core::presentation::{
    edit, Aspect, DiagramCrop, RevealStep, SlideDiagram, SlideId, SlideLayout, Transition,
};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{shapes, Point, Rect};
use cardinal_office::scene::Form;
use cardinal_office::Scene;
use cardinal_paper::{
    compile, slides_pptx, slides_typst, Aesthetic, Date, Labels, LiveLabels, Markup,
};
use cardinal_readers::zip;

const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 6,
};
const DATE: &str = "06/12/2026";

/// The container diagram of the deck: people and systems around the four containers of the billing service.
fn containers() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::C4, "Containers do Faturamento");
    let shapes = [
        (
            "c4_person",
            "Analista fiscal
Emite e acompanha as notas",
            0.0,
            0.0,
        ),
        (
            "c4_container",
            "API de Faturamento
Pedidos e regras fiscais",
            0.0,
            260.0,
        ),
        (
            "c4_database",
            "Banco de notas
Notas e eventos",
            0.0,
            520.0,
        ),
        (
            "c4_container",
            "Fila de eventos
Pedidos de emissão",
            360.0,
            260.0,
        ),
        (
            "c4_container",
            "Emissor NF-e
Assina e transmite",
            720.0,
            260.0,
        ),
        (
            "c4_external",
            "SEFAZ
Autoriza a NF-e",
            720.0,
            520.0,
        ),
        (
            "c4_external",
            "Protheus
ERP legado",
            360.0,
            0.0,
        ),
    ];
    let ids: Vec<ElementId> = shapes
        .iter()
        .map(|(shape, text, x, y)| {
            let id = create_shape(
                &mut diagram,
                shapes::def(shape).unwrap(),
                Point::new(*x, *y),
            );
            diagram.get_mut(id).unwrap().set_text((*text).into());
            id
        })
        .collect();
    for (from, to, label) in [
        (0, 1, "Usa"),
        (1, 2, "Lê e grava"),
        (1, 3, "Publica"),
        (3, 4, "Entrega"),
        (4, 5, "Transmite"),
        (1, 6, "Lê pedidos"),
    ] {
        let line = connect_shapes(&mut diagram, ids[from], ids[to]).unwrap()[0];
        diagram.get_mut(line).unwrap().text = label.into();
    }
    diagram
}

fn labels() -> Labels {
    Labels {
        callout: Default::default(),
        diagram: "Diagrama".into(),
        missing_diagram: "Diagrama removido".into(),
        empty_diagram: "Diagrama".into(),
        contents: "Sumário".into(),
        kind: String::new(),
        date_pattern: String::new(),
        version: String::new(),
        status: String::new(),
        look: Default::default(),
        live: LiveLabels::default(),
    }
}

fn especime() -> Aesthetic {
    Aesthetic::builtin("especime").unwrap().unwrap()
}

fn element(diagram: &Diagram, name: &str) -> ElementId {
    diagram
        .elements
        .iter()
        .find(|e| e.text.lines().next() == Some(name))
        .unwrap_or_else(|| panic!("no element {name}"))
        .id
}

fn bullets(items: &[&str]) -> Vec<BlockKind> {
    items
        .iter()
        .map(|item| BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: RichText::new(item),
        })
        .collect()
}

/// The "Faturamento ERP" deck of the slide boards: twelve slides, a C4 container diagram with three reveal steps,
/// notes, durations and transitions.
fn faturamento() -> (Project, ModelId) {
    let mut project = Project::new("Faturamento ERP");
    project.author = "Equipe de Plataforma".into();
    let diagram = containers();
    let ids = |names: &[&str]| -> Vec<ElementId> {
        names.iter().map(|name| element(&diagram, name)).collect()
    };
    let core = ids(&["API de Faturamento", "Banco de notas"]);
    let emission = ids(&["Fila de eventos", "Emissor NF-e"]);
    let outside = ids(&["Analista fiscal", "Protheus", "SEFAZ"]);
    let core_area = {
        let bounds: Vec<Rect> = diagram
            .elements
            .iter()
            .filter(|e| core.contains(&e.id) || emission.contains(&e.id))
            .map(|e| e.bounds)
            .collect();
        let first = bounds[0];
        bounds
            .iter()
            .fold(first, |all, b| all.union(b))
            .inflate(40.0)
    };
    let model = project.add_model(diagram);
    let id = project.add_presentation("Emitir NF-e fora do Protheus");
    let presentation = project.presentation_mut(&id).unwrap();
    presentation.props.aesthetic = "especime".into();

    let mut add = |layout: SlideLayout, title: &str, body: Vec<BlockKind>| -> SlideId {
        let slide = edit::add_slide(presentation, usize::MAX, layout);
        let target = presentation.slide_mut(slide).unwrap();
        target.title = RichText::new(title);
        for kind in body {
            target.push(kind);
        }
        target.duration = 60;
        slide
    };
    let cover = add(
        SlideLayout::Title,
        "Emitir NF-e fora do Protheus",
        vec![BlockKind::paragraph(
            "Proposta de arquitetura para o faturamento",
        )],
    );
    let why = add(
        SlideLayout::TitleText,
        "Por que sair do Protheus para emitir NF-e",
        bullets(&[
            "A emissão para quando o ERP para: 4 paradas no último trimestre",
            "Cada mudança fiscal espera a janela de atualização do Protheus",
            "O time fiscal não vê o retorno da SEFAZ sem abrir chamado",
        ]),
    );
    add(
        SlideLayout::TitleText,
        "O que muda para o time fiscal",
        vec![
            BlockKind::paragraph("A nota sai do mesmo pedido, sem redigitação."),
            BlockKind::Quote {
                text: RichText::new("Rejeição da SEFAZ aparece no painel em segundos."),
            },
        ],
    );
    let context = add(SlideLayout::DiagramTitle, "Contexto", Vec::new());
    let containers = add(SlideLayout::DiagramTitle, "Containers", Vec::new());
    let sync = add(
        SlideLayout::TwoColumns,
        "Emissão síncrona × assíncrona",
        bullets(&["Resposta na hora", "Trava o pedido se a SEFAZ demora"]),
    );
    let nucleus = add(
        SlideLayout::TwoColumns,
        "Núcleo do faturamento",
        bullets(&[
            "API recebe o pedido",
            "Fila desacopla a emissão",
            "Emissor assina e transmite",
        ]),
    );
    add(
        SlideLayout::TitleText,
        "Contingência e retorno da SEFAZ",
        [
            "Fila guarda o pedido",
            "Emissor tenta de novo",
            "Painel avisa o fiscal",
        ]
        .iter()
        .map(|item| BlockKind::ListItem {
            ordered: true,
            level: 0,
            text: RichText::new(item),
        })
        .collect(),
    );
    add(
        SlideLayout::TitleText,
        "Riscos",
        vec![BlockKind::Table {
            rows: vec![
                vec![RichText::new("Risco"), RichText::new("Plano")],
                vec![
                    RichText::new("Certificado vence"),
                    RichText::new("Alerta 30 dias antes"),
                ],
                vec![
                    RichText::new("SEFAZ fora do ar"),
                    RichText::new("Contingência SVC"),
                ],
            ],
        }],
    );
    let before = add(
        SlideLayout::TwoColumns,
        "Antes e depois",
        vec![
            BlockKind::heading(2, "Hoje"),
            BlockKind::paragraph("Nota emitida dentro do Protheus, em lote."),
        ],
    );
    add(
        SlideLayout::TitleText,
        "Cronograma",
        bullets(&[
            "Janeiro: API e banco",
            "Fevereiro: emissor em homologação",
            "Março: produção com 10% dos pedidos",
        ]),
    );
    let questions = add(SlideLayout::Title, "Perguntas", Vec::new());

    let whole = |model: &ModelId| SlideDiagram {
        model: model.clone(),
        crop: DiagramCrop::Whole,
    };
    let slide = presentation.slide_mut(context).unwrap();
    slide.diagram = Some(whole(&model));
    let slide = presentation.slide_mut(containers).unwrap();
    slide.diagram = Some(whole(&model));
    slide.steps = [
        ("Núcleo", core),
        ("Emissão", emission),
        ("Externos", outside),
    ]
    .into_iter()
    .map(|(name, elements)| RevealStep {
        name: name.into(),
        layers: Vec::new(),
        elements,
    })
    .collect();
    slide.notes =
        "Começar pelo núcleo: API e banco.\nDepois a emissão, por último quem está fora.".into();
    slide.duration = 180;
    let slide = presentation.slide_mut(nucleus).unwrap();
    slide.diagram = Some(SlideDiagram {
        model,
        crop: DiagramCrop::Area(core_area),
    });
    let slide = presentation.slide_mut(sync).unwrap();
    for item in ["Pedido não espera a SEFAZ", "Retorno chega pelo painel"] {
        slide.push_aside(BlockKind::ListItem {
            ordered: false,
            level: 0,
            text: RichText::new(item),
        });
    }
    let slide = presentation.slide_mut(before).unwrap();
    slide.push_aside(BlockKind::heading(2, "Depois"));
    slide.push_aside(BlockKind::paragraph(
        "Nota emitida pelo serviço, pedido a pedido.",
    ));
    presentation.slide_mut(cover).unwrap().notes = "Apresentar o problema em uma frase.".into();
    presentation.slide_mut(why).unwrap().transition = Some(Transition::Cut);
    presentation.slide_mut(questions).unwrap().transition = Some(Transition::Smooth { ms: 1200 });
    (project, id)
}

/// A plain SVG of `scene`: boxes, ellipses and lines with their text, enough to show a diagram on a slide.
fn scene_svg(scene: &Scene) -> Vec<u8> {
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{0}" height="{1}" viewBox="0 0 {0} {1}" font-family="Inter">"#,
        scene.width, scene.height
    );
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    for node in &scene.nodes {
        let b = node.bounds;
        let fill = node.fill.map_or("none".to_string(), |c| c.to_hex());
        let stroke = node.stroke.map_or("none".to_string(), |c| c.to_hex());
        match node.form {
            Form::Ellipse => write!(
                svg,
                r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}" stroke="{stroke}"/>"#,
                b.x + b.w / 2.0,
                b.y + b.h / 2.0,
                b.w / 2.0,
                b.h / 2.0
            ),
            Form::Text => Ok(()),
            _ => write!(
                svg,
                r#"<rect x="{}" y="{}" width="{}" height="{}" rx="6" fill="{fill}" stroke="{stroke}"/>"#,
                b.x, b.y, b.w, b.h
            ),
        }
        .unwrap();
        let lines: Vec<&str> = node.text.lines().collect();
        let size = node.font.size.max(8.0);
        let top = b.y + b.h / 2.0 - (lines.len() as f32 - 1.0) * size * 0.6;
        for (i, line) in lines.iter().enumerate() {
            write!(
                svg,
                r#"<text x="{}" y="{}" font-size="{size}" text-anchor="middle" fill="{}">{}</text>"#,
                b.x + b.w / 2.0,
                top + i as f32 * size * 1.2 + size * 0.35,
                node.text_color.to_hex(),
                escape(line)
            )
            .unwrap();
        }
    }
    for connector in &scene.connectors {
        let points: Vec<String> = connector
            .points
            .iter()
            .map(|p| format!("{},{}", p.x, p.y))
            .collect();
        write!(
            svg,
            r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="{}"/>"#,
            points.join(" "),
            connector.color.to_hex(),
            connector.width
        )
        .unwrap();
    }
    svg.push_str("</svg>");
    svg.into_bytes()
}

fn markup(project: &Project, id: &ModelId) -> Markup {
    let presentation = project.presentation(id).unwrap();
    let svg = |model: &ModelId, crop: &DiagramCrop| {
        let diagram = &project.model(model)?.diagram;
        let scene = match crop {
            DiagramCrop::Whole => Scene::of(diagram),
            DiagramCrop::Area(area) => Scene::of_area(diagram, *area),
        };
        Some(scene_svg(&scene))
    };
    slides_typst(
        presentation,
        project,
        &especime(),
        &labels(),
        DATE,
        &svg,
        &|_, _| None,
    )
}

fn pptx(project: &Project, id: &ModelId) -> Vec<u8> {
    let presentation = project.presentation(id).unwrap();
    slides_pptx(
        presentation,
        project,
        &especime(),
        &labels(),
        DATE,
        Transition::Smooth { ms: 800 },
        &|_, _| None,
    )
}

fn parts(package: &[u8]) -> HashMap<String, String> {
    zip::entries(package)
        .iter()
        .map(|entry| {
            let bytes = zip::extract(package, entry).unwrap();
            (
                entry.name.clone(),
                String::from_utf8_lossy(&bytes).into_owned(),
            )
        })
        .collect()
}

#[test]
fn pdf_has_one_page_per_slide() {
    let (project, id) = faturamento();
    let pages = compile(&markup(&project, &id), TODAY).unwrap();
    assert_eq!(pages.len(), 12);
    let (width, height) = pages.page_size(0).unwrap();
    assert!((width - 960.0).abs() < 0.5 && (height - 540.0).abs() < 0.5);
    let text = pages.text();
    assert!(text.contains("Por que sair do Protheus para emitir NF-e"));
    assert!(text.contains("04 / 12"));
}

#[test]
fn a_standard_deck_has_four_by_three_pages() {
    let (mut project, id) = faturamento();
    project.presentation_mut(&id).unwrap().props.aspect = Aspect::Standard;
    let pages = compile(&markup(&project, &id), TODAY).unwrap();
    let (width, height) = pages.page_size(3).unwrap();
    assert!((width / height - 4.0 / 3.0).abs() < 0.01);
}

#[test]
fn a_removed_diagram_prints_its_placeholder() {
    let (mut project, id) = faturamento();
    let model = project.models[0].id.clone();
    project.remove_model(&model);
    let pages = compile(&markup(&project, &id), TODAY).unwrap();
    assert!(pages.text().contains("DIAGRAMA REMOVIDO"));
}

#[test]
fn pptx_has_notes_for_a_slide_with_notes() {
    let (project, id) = faturamento();
    let parts = parts(&pptx(&project, &id));
    let notes = parts.get("ppt/notesSlides/notesSlide5.xml").unwrap();
    assert!(notes.contains("Começar pelo núcleo: API e banco."));
    assert!(parts
        .get("ppt/slides/_rels/slide5.xml.rels")
        .unwrap()
        .contains("notesSlide5.xml"));
    assert!(!parts.contains_key("ppt/notesSlides/notesSlide2.xml"));
    assert!(parts.contains_key("ppt/notesMasters/notesMaster1.xml"));
}

#[test]
fn pptx_has_a_slide_per_slide_with_its_title_and_transition() {
    let (project, id) = faturamento();
    let parts = parts(&pptx(&project, &id));
    let slides = parts
        .keys()
        .filter(|name| name.starts_with("ppt/slides/slide"))
        .count();
    assert_eq!(slides, 12);
    let why = parts.get("ppt/slides/slide2.xml").unwrap();
    assert!(why.contains("Por que sair do Protheus para emitir NF-e"));
    assert!(why.contains("<p:cut/>"));
    assert!(parts
        .get("ppt/slides/slide3.xml")
        .unwrap()
        .contains("<p:fade/>"));
}

#[test]
fn pptx_draws_a_diagram_without_a_picture_as_editable_shapes() {
    let (project, id) = faturamento();
    let parts = parts(&pptx(&project, &id));
    let containers = parts.get("ppt/slides/slide5.xml").unwrap();
    assert!(containers.contains("Emissor NF-e"));
    assert!(containers.contains("<p:cxnSp>"));
}

#[test]
fn pptx_embeds_the_picture_the_caller_draws() {
    let (project, id) = faturamento();
    let presentation = project.presentation(&id).unwrap();
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\x90\0\0\0\xc8\x08\x06\0\0\0".to_vec();
    let package = slides_pptx(
        presentation,
        &project,
        &especime(),
        &labels(),
        DATE,
        Transition::Cut,
        &|_, _| Some(png.clone()),
    );
    let parts = parts(&package);
    assert!(parts.contains_key("ppt/media/image1.png"));
    assert!(parts
        .get("ppt/slides/slide4.xml")
        .unwrap()
        .contains("<p:pic>"));
}

/// Writes the sample deck as PDF and PPTX into the folder `CARDINAL_SLIDES_OUT` names. Run it on purpose:
/// `CARDINAL_SLIDES_OUT=… cargo test -p cardinal-paper --test slides -- --ignored`.
#[test]
#[ignore]
fn writes_the_sample_outputs() {
    let folder = std::env::var("CARDINAL_SLIDES_OUT").expect("CARDINAL_SLIDES_OUT");
    let (project, id) = faturamento();
    let pdf = compile(&markup(&project, &id), TODAY)
        .unwrap()
        .pdf()
        .unwrap();
    std::fs::write(format!("{folder}/sample.pdf"), pdf).unwrap();
    std::fs::write(format!("{folder}/sample.pptx"), pptx(&project, &id)).unwrap();
}

#[test]
fn pptx_writes_a_table_as_a_table() {
    let (project, id) = faturamento();
    let parts = parts(&pptx(&project, &id));
    let risks = parts.get("ppt/slides/slide9.xml").unwrap();
    assert_eq!(risks.matches("<a:tbl>").count(), 1);
    assert_eq!(risks.matches("<a:gridCol ").count(), 2);
    assert_eq!(risks.matches("<a:tr ").count(), 3);
    assert!(risks.contains("Certificado vence"));
}

#[test]
fn pptx_builds_the_reveal_steps_on_click_even_with_a_picture_at_hand() {
    let (project, id) = faturamento();
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\x90\0\0\0\xc8\x08\x06\0\0\0".to_vec();
    let package = slides_pptx(
        project.presentation(&id).unwrap(),
        &project,
        &especime(),
        &labels(),
        DATE,
        Transition::Cut,
        &|_, _| Some(png.clone()),
    );
    let parts = parts(&package);
    let containers = parts.get("ppt/slides/slide5.xml").unwrap();
    // The first of the three steps shows from the start, so the other two take a click each.
    assert_eq!(containers.matches("nodeType=\"clickEffect\"").count(), 2);
    assert!(containers.contains("<p:timing>"));
    assert!(!containers.contains("<p:pic>"));
    assert!(!parts
        .get("ppt/slides/slide4.xml")
        .unwrap()
        .contains("<p:timing>"));
}

#[test]
fn pptx_keeps_the_pictures_and_diagrams_of_a_text_layout() {
    let (mut project, id) = faturamento();
    let model = project.models[0].id.clone();
    let presentation = project.presentation_mut(&id).unwrap();
    let slide = presentation.slides[2].id;
    presentation
        .slide_mut(slide)
        .unwrap()
        .push(BlockKind::Diagram {
            model,
            width: 0.5,
            crop: DiagramCrop::Whole,
        });
    let slide = parts(&pptx(&project, &id))
        .remove("ppt/slides/slide3.xml")
        .unwrap();
    assert!(slide.contains("Emissor NF-e"));
    assert!(slide.contains("<p:cxnSp>"));
    assert!(slide.contains("Diagrama 1"));
}

/// The deck with `picture` added to its third slide, as `.pptx` parts.
fn with_picture(mime: &str, bytes: &[u8]) -> HashMap<String, String> {
    let (mut project, id) = faturamento();
    let presentation = project.presentation_mut(&id).unwrap();
    let slide = presentation.slides[2].id;
    presentation
        .slide_mut(slide)
        .unwrap()
        .push(BlockKind::Image {
            picture: Picture::from_bytes(mime, bytes),
            caption: "Figura".into(),
        });
    parts(&pptx(&project, &id))
}

#[test]
fn pptx_shows_an_svg_picture_as_a_png_that_carries_the_drawing() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#f00"/><text y="10">oi</text></svg>"##;
    let parts = with_picture("image/svg+xml", svg);
    assert!(parts["ppt/media/image1.png"].contains("PNG"));
    assert_eq!(parts["ppt/media/image2.svg"].as_bytes(), svg);
    let relationships = &parts["ppt/slides/_rels/slide3.xml.rels"];
    assert!(relationships.contains(r#"Id="rId2""#) && relationships.contains("media/image1.png"));
    assert!(relationships.contains(r#"Id="rId3""#) && relationships.contains("media/image2.svg"));
    let slide = &parts["ppt/slides/slide3.xml"];
    assert!(slide.contains(r#"<a:blip r:embed="rId2"><a:extLst>"#));
    assert!(slide.contains("asvg:svgBlip"));
    assert!(slide.contains(r#"r:embed="rId3""#));
    assert!(parts["[Content_Types].xml"].contains("image/svg+xml"));
}

#[test]
fn pptx_turns_gif_webp_and_bmp_pictures_into_png() {
    for (mime, format) in [
        ("image/gif", image::ImageFormat::Gif),
        ("image/webp", image::ImageFormat::WebP),
        ("image/bmp", image::ImageFormat::Bmp),
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(6, 3, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut bytes, format)
            .unwrap();
        let parts = with_picture(mime, bytes.get_ref());
        assert!(parts.contains_key("ppt/media/image1.png"), "{mime}");
        assert!(parts["ppt/slides/slide3.xml"].contains("<p:pic>"), "{mime}");
    }
}
