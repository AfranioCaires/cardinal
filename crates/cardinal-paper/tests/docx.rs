#![allow(clippy::unwrap_used)] // Helpers outside #[test] build fixtures and should fail loudly.

use std::collections::HashMap;

use cardinal_core::model::{Diagram, DiagramKind, Picture, RichText, Span};
use cardinal_core::paper::{BlockKind, CalloutTone, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_interop::dsl;
use cardinal_paper::{builtin_templates, to_docx, Aesthetic, Labels, LiveLabels};
use cardinal_readers::zip;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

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
        kind: "Documento de arquitetura".into(),
        look: Default::default(),
        live: LiveLabels::default(),
        ..Labels::default()
    }
}

fn aesthetic() -> Aesthetic {
    Aesthetic::builtin("especime").unwrap().unwrap()
}

/// A grey 16 by 8 PNG with its pixels stored, not compressed.
fn png() -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        let mut crc = u32::MAX;
        for byte in &body {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            }
        }
        out.extend((!crc).to_be_bytes());
    }
    let (width, height) = (16_u32, 8_u32);
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 0, 0, 0, 0]);
    let mut raw = Vec::new();
    for _ in 0..height {
        raw.push(0);
        raw.extend(std::iter::repeat_n(0xC8_u8, width as usize));
    }
    let (mut a, mut b) = (1_u32, 0_u32);
    for byte in &raw {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    let mut zlib = vec![0x78, 0x01, 0x01];
    zlib.extend((raw.len() as u16).to_le_bytes());
    zlib.extend((!(raw.len() as u16)).to_le_bytes());
    zlib.extend(&raw);
    zlib.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn png_for(_: &ModelId, _: &DiagramCrop) -> Option<Vec<u8>> {
    Some(png())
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
        width: 0.5,
        crop: Default::default(),
    }
}

fn docx(project: &Project, paper: &Paper) -> Vec<u8> {
    to_docx(paper, project, &aesthetic(), &labels(), &png_for)
}

fn parts(package: &[u8]) -> HashMap<String, Vec<u8>> {
    zip::entries(package)
        .iter()
        .map(|entry| (entry.name.clone(), zip::extract(package, entry).unwrap()))
        .collect()
}

fn part(package: &[u8], name: &str) -> String {
    String::from_utf8(parts(package).remove(name).unwrap()).unwrap()
}

/// The attributes of every element called `tag`.
fn elements(xml: &str, tag: &str) -> Vec<HashMap<String, String>> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    loop {
        match reader.read_event().unwrap() {
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == tag => {
                found.push(
                    e.attributes()
                        .map(|a| a.unwrap())
                        .map(|a| {
                            (
                                a.key.as_ref().to_string(),
                                a.normalized_value(XmlVersion::Implicit1_0)
                                    .unwrap()
                                    .into_owned(),
                            )
                        })
                        .collect(),
                );
            }
            Event::Eof => return found,
            _ => {}
        }
    }
}

/// The text content of every element called `tag`, with entity references resolved.
fn texts(xml: &str, tag: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    let mut current: Option<String> = None;
    loop {
        match reader.read_event().unwrap() {
            Event::Start(e) if e.name().as_ref() == tag => current = Some(String::new()),
            Event::Text(t) => {
                if let Some(text) = current.as_mut() {
                    text.push_str(&t.xml_content(XmlVersion::Implicit1_0));
                }
            }
            Event::GeneralRef(reference) => {
                let name = reference.as_ref().to_string();
                let resolved = quick_xml::escape::resolve_predefined_entity(&name);
                if let (Some(text), Some(resolved)) = (current.as_mut(), resolved) {
                    text.push_str(resolved);
                }
            }
            Event::End(e) if e.name().as_ref() == tag => found.extend(current.take()),
            Event::Eof => return found,
            _ => {}
        }
    }
}

fn values(xml: &str, tag: &str, attribute: &str) -> Vec<String> {
    elements(xml, tag)
        .into_iter()
        .filter_map(|mut attributes| attributes.remove(attribute))
        .collect()
}

#[test]
fn every_part_of_a_document_is_present_and_well_formed() {
    let (project, paper) = setup(vec![
        BlockKind::heading(1, "Escopo"),
        BlockKind::paragraph("texto"),
    ]);
    let package = docx(&project, &paper);
    let parts = parts(&package);
    for name in [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "docProps/app.xml",
        "word/document.xml",
        "word/_rels/document.xml.rels",
        "word/styles.xml",
        "word/numbering.xml",
        "word/settings.xml",
    ] {
        let data = parts.get(name).unwrap_or_else(|| panic!("no part {name}"));
        let mut reader = Reader::from_str(std::str::from_utf8(data).unwrap());
        let (mut depth, mut roots) = (0_usize, 0_usize);
        loop {
            match reader.read_event().unwrap() {
                Event::Start(_) => {
                    roots += usize::from(depth == 0);
                    depth += 1;
                }
                Event::Empty(_) => roots += usize::from(depth == 0),
                Event::End(_) => depth -= 1,
                Event::Eof => break,
                _ => {}
            }
        }
        assert_eq!(roots, 1, "{name} has one root element");
    }
    assert!(package.starts_with(b"PK"));
}

#[test]
fn the_title_and_cover_tags_come_from_the_paper() {
    let (project, mut paper) = setup(vec![]);
    paper.props.code = "DOC-ARQ-014".into();
    paper.props.version = "1.3".into();
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    assert_eq!(
        texts(&document, "w:t"),
        vec![
            "DOC-ARQ-014  \u{b7}  Documento de arquitetura  \u{b7}  1.3",
            "Arquitetura"
        ]
    );
    assert!(part(&package, "docProps/core.xml").contains("<dc:title>Arquitetura</dc:title>"));
}

#[test]
fn headings_use_the_word_heading_styles() {
    let (project, paper) = setup(vec![
        BlockKind::heading(1, "Um"),
        BlockKind::heading(2, "Dois"),
        BlockKind::heading(3, "Tres"),
        BlockKind::heading(5, "Cinco"),
    ]);
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    let styles = values(&document, "w:pStyle", "w:val");
    let headings: Vec<&str> = styles
        .iter()
        .filter(|style| style.starts_with("Heading"))
        .map(String::as_str)
        .collect();
    assert_eq!(
        headings,
        vec!["Heading1", "Heading2", "Heading3", "Heading3"]
    );
    let styles_part = part(&package, "word/styles.xml");
    assert_eq!(
        values(&styles_part, "w:outlineLvl", "w:val"),
        vec!["0", "1", "2"]
    );
}

#[test]
fn the_styles_take_their_fonts_and_sizes_from_the_aesthetic() {
    let (project, paper) = setup(vec![]);
    let styles = part(&docx(&project, &paper), "word/styles.xml");
    let aesthetic = aesthetic();
    let fonts = values(&styles, "w:rFonts", "w:ascii");
    assert!(fonts.contains(&aesthetic.fonts.body));
    assert!(fonts.contains(&aesthetic.fonts.mono));
    let sizes = values(&styles, "w:sz", "w:val");
    assert!(sizes.contains(&format!("{}", (aesthetic.scale.h1 * 2.0).round())));
}

#[test]
fn a_table_has_a_header_row() {
    let row = |cells: [&str; 2]| cells.map(RichText::new).to_vec();
    let (project, paper) = setup(vec![BlockKind::Table {
        rows: vec![row(["Nome", "Tipo"]), row(["id", "INT"])],
    }]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    assert_eq!(elements(&document, "w:tblHeader").len(), 1);
    assert_eq!(elements(&document, "w:tr").len(), 2);
    assert_eq!(
        values(&document, "w:pStyle", "w:val")
            .iter()
            .filter(|style| *style == "TableHeader")
            .count(),
        2
    );
}

#[test]
fn the_table_of_contents_is_a_field_word_updates_on_open() {
    let (project, paper) = setup(vec![
        BlockKind::Toc,
        BlockKind::heading(1, "Escopo"),
        BlockKind::heading(2, "Limites"),
    ]);
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    let instructions = texts(&document, "w:instrText");
    assert_eq!(instructions.len(), 1);
    assert!(
        instructions[0].contains("TOC \\o \"1-3\""),
        "{instructions:?}"
    );
    assert_eq!(values(&document, "w:fldChar", "w:dirty"), vec!["true"]);
    assert!(texts(&document, "w:t").contains(&"Sumário".to_string()));
    assert_eq!(
        values(
            &part(&package, "word/settings.xml"),
            "w:updateFields",
            "w:val"
        ),
        vec!["true"]
    );
}

#[test]
fn an_embedded_image_has_its_relationship_and_content_type() {
    let (project, paper) = setup(vec![diagram()]);
    let package = docx(&project, &paper);
    let parts = parts(&package);
    assert_eq!(parts.get("word/media/image1.png"), Some(&png()));
    let document = part(&package, "word/document.xml");
    let embedded = values(&document, "a:blip", "r:embed");
    assert_eq!(embedded, vec!["rId4"]);
    let relationships = part(&package, "word/_rels/document.xml.rels");
    let image = elements(&relationships, "Relationship")
        .into_iter()
        .find(|r| r.get("Id") == Some(&embedded[0]))
        .unwrap();
    assert_eq!(image["Target"], "media/image1.png");
    assert!(image["Type"].ends_with("/image"));
    let types = part(&package, "[Content_Types].xml");
    let png_type = elements(&types, "Default")
        .into_iter()
        .find(|d| d.get("Extension").map(String::as_str) == Some("png"))
        .unwrap();
    assert_eq!(png_type["ContentType"], "image/png");
}

#[test]
fn a_diagram_caption_is_numbered_with_a_sequence_field() {
    let (project, paper) = setup(vec![diagram(), diagram()]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    let fields = texts(&document, "w:instrText");
    assert_eq!(fields.len(), 2);
    assert!(fields.iter().all(|field| field.contains("SEQ Figure")));
    let text = texts(&document, "w:t");
    assert!(text.contains(&"Diagrama ".to_string()), "{text:?}");
    assert!(text.contains(&" \u{2014} Vendas".to_string()), "{text:?}");
    assert!(text.contains(&"2".to_string()), "{text:?}");
}

#[test]
fn a_diagram_the_caller_cannot_draw_leaves_its_caption_and_a_placeholder() {
    let (project, paper) = setup(vec![diagram()]);
    let package = to_docx(&paper, &project, &aesthetic(), &labels(), &|_, _| None);
    let document = part(&package, "word/document.xml");
    assert!(values(&document, "a:blip", "r:embed").is_empty());
    assert!(texts(&document, "w:t").contains(&"Diagrama removido".to_string()));
}

#[test]
fn an_internal_link_has_a_matching_bookmark() {
    let (project, paper) = setup(vec![
        BlockKind::paragraph("veja [o escopo](#escopo) e [a figura](#fig:Vendas)"),
        BlockKind::heading(1, "Escopo"),
        diagram(),
    ]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    let bookmarks = values(&document, "w:bookmarkStart", "w:name");
    let anchors = values(&document, "w:hyperlink", "w:anchor");
    assert_eq!(anchors.len(), 2);
    for anchor in &anchors {
        assert!(bookmarks.contains(anchor), "{anchor} in {bookmarks:?}");
    }
    assert_eq!(
        values(&document, "w:bookmarkStart", "w:id").len(),
        values(&document, "w:bookmarkEnd", "w:id").len()
    );
}

#[test]
fn a_link_to_another_document_is_only_its_text() {
    let (project, paper) = setup(vec![BlockKind::paragraph("leia [o plano](doc:plano)")]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    assert!(values(&document, "w:hyperlink", "w:anchor").is_empty());
    assert!(texts(&document, "w:t").contains(&"o plano".to_string()));
}

#[test]
fn text_is_escaped() {
    let (project, mut paper) = setup(vec![
        BlockKind::paragraph("a < b & \"c\" </w:t>"),
        BlockKind::Code {
            lang: String::new(),
            text: "if (a < b && c > d) {}".into(),
        },
    ]);
    paper.name = "R&D <plan>".into();
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    assert!(document.contains("a &lt; b &amp; \"c\" &lt;/w:t&gt;"));
    assert!(texts(&document, "w:t").contains(&"a < b & \"c\" </w:t>".to_string()));
    assert!(texts(&document, "w:t").contains(&"R&D <plan>".to_string()));
    assert!(part(&package, "docProps/core.xml").contains("R&amp;D &lt;plan&gt;"));
}

#[test]
fn bold_and_italic_spans_become_styled_runs() {
    let mut text = RichText::new("normal forte");
    text.spans.push(Span {
        start: 7,
        end: 12,
        bold: Some(true),
        italic: Some(true),
        ..Span::default()
    });
    let (project, paper) = setup(vec![BlockKind::Paragraph { text }]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    assert_eq!(elements(&document, "w:b").len(), 1);
    assert_eq!(elements(&document, "w:i").len(), 1);
}

#[test]
fn a_footnote_becomes_a_word_footnote() {
    let mut text = RichText::new("claim.");
    let caret = text.add_note(5..5).unwrap();
    assert!(text.replace(caret..caret, "the source", &[]));
    let (project, paper) = setup(vec![BlockKind::Paragraph { text }]);
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    assert_eq!(values(&document, "w:footnoteReference", "w:id"), ["1"]);
    assert!(!texts(&document, "w:t").contains(&"the source".to_string()));
    let footnotes = part(&package, "word/footnotes.xml");
    assert_eq!(values(&footnotes, "w:footnote", "w:id"), ["-1", "0", "1"]);
    assert!(texts(&footnotes, "w:t").contains(&"the source".to_string()));
    assert!(part(&package, "word/_rels/document.xml.rels").contains("footnotes.xml"));
    assert!(part(&package, "[Content_Types].xml").contains("/word/footnotes.xml"));
}

#[test]
fn a_code_block_uses_the_monospace_style_and_keeps_its_lines() {
    let (project, paper) = setup(vec![BlockKind::Code {
        lang: "sql".into(),
        text: "select 1;\nselect 2;".into(),
    }]);
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    assert!(values(&document, "w:pStyle", "w:val").contains(&"CodeBlock".to_string()));
    assert_eq!(elements(&document, "w:br").len(), 1);
    assert_eq!(
        texts(&document, "w:t")
            .iter()
            .filter(|t| t.starts_with("select"))
            .count(),
        2
    );
}

#[test]
fn each_numbered_list_restarts_at_one() {
    let item = |ordered: bool, text: &str| BlockKind::ListItem {
        ordered,
        level: 0,
        text: RichText::new(text),
    };
    let (project, paper) = setup(vec![
        item(true, "a"),
        item(true, "b"),
        BlockKind::paragraph("entre"),
        item(true, "c"),
        item(false, "d"),
    ]);
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    assert_eq!(
        values(&document, "w:numId", "w:val"),
        vec!["2", "2", "3", "1"]
    );
    let numbering = part(&package, "word/numbering.xml");
    assert_eq!(elements(&numbering, "w:num").len(), 3);
}

#[test]
fn page_breaks_and_dividers_are_kept() {
    let (project, paper) = setup(vec![BlockKind::PageBreak, BlockKind::Divider]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    assert_eq!(values(&document, "w:br", "w:type"), vec!["page"]);
    assert!(values(&document, "w:pStyle", "w:val").contains(&"Divider".to_string()));
}

#[test]
fn the_page_takes_its_size_and_margins_from_the_aesthetic() {
    let (project, paper) = setup(vec![]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    assert_eq!(values(&document, "w:pgSz", "w:w"), vec!["11906"]);
    assert_eq!(values(&document, "w:pgSz", "w:h"), vec!["16838"]);
}

#[test]
fn live_blocks_become_tables_and_code() {
    let (project, mut paper) = setup(vec![
        BlockKind::Dictionary {
            model: ModelId::default(),
        },
        BlockKind::Ddl {
            model: ModelId::default(),
            dialect: String::new(),
        },
    ]);
    let model = project.models.first().unwrap().id.clone();
    for block in &mut paper.blocks {
        match &mut block.kind {
            BlockKind::Dictionary { model: slot } | BlockKind::Ddl { model: slot, .. } => {
                *slot = model.clone();
            }
            _ => {}
        }
    }
    let document = part(&docx(&project, &paper), "word/document.xml");
    assert!(!elements(&document, "w:tbl").is_empty());
    assert!(texts(&document, "w:t")
        .iter()
        .any(|text| text.contains("CREATE TABLE")));
}

#[test]
fn the_architecture_template_becomes_a_document_with_its_headings_and_diagrams() {
    let mut project = Project::new("Faturamento ERP");
    let context = project.add_model(Diagram::new(DiagramKind::C4, "Contexto do Faturamento"));
    let template = builtin_templates("pt-BR")
        .into_iter()
        .map(Result::unwrap)
        .find(|t| t.slug == "documento-de-arquitetura")
        .unwrap();
    let id = project.next_model_id();
    let mut paper = template.paper(id, "Faturamento ERP");
    for block in &mut paper.blocks {
        if let BlockKind::Diagram { model, .. } = &mut block.kind {
            *model = context.clone();
        }
    }
    let package = docx(&project, &paper);
    let document = part(&package, "word/document.xml");
    assert!(values(&document, "w:pStyle", "w:val").contains(&"Heading1".to_string()));
    assert!(!values(&document, "a:blip", "r:embed").is_empty());
    assert!(!texts(&document, "w:instrText").is_empty());
}

#[test]
fn the_running_header_and_footer_name_the_paper_in_capitals() {
    let (project, mut paper) = setup(vec![]);
    paper.props.code = "doc-14".into();
    let package = docx(&project, &paper);
    assert_eq!(
        texts(&part(&package, "word/header1.xml"), "w:t"),
        vec!["ARQUITETURA", "DOCUMENTO DE ARQUITETURA"]
    );
    assert!(texts(&part(&package, "word/footer1.xml"), "w:t").contains(&"DOC-14".to_string()));
}

/// The texts and fields of a header or footer part, in order, fields in braces.
fn line(package: &[u8], name: &str) -> String {
    let xml = part(package, name);
    let texts = texts(&xml, "w:t");
    let mut fields = self::texts(&xml, "w:instrText").into_iter();
    let mut out = Vec::new();
    let mut reader = Reader::from_str(&xml);
    let (mut skipping, mut shown) = (false, texts.into_iter());
    loop {
        match reader.read_event().unwrap() {
            Event::End(e) if e.name().as_ref() == "w:t" => {
                let text = shown.next().unwrap_or_default();
                if !skipping {
                    out.push(text);
                }
            }
            Event::Empty(e) if e.name().as_ref() == "w:fldChar" => {
                let kind = e.attributes().next().unwrap().unwrap().value.into_owned();
                if kind == "begin" {
                    let field = fields.next().unwrap();
                    out.push(format!("{{{}}}", field.split_whitespace().next().unwrap()));
                }
                skipping = kind != "end";
            }
            Event::Empty(e) if e.name().as_ref() == "w:tab" => {
                // The tab stop of the paragraph has a position; a tab in the text has none.
                if e.attributes().next().is_none() {
                    out.push("|".to_string());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out.concat()
}

#[test]
fn each_look_writes_the_header_and_footer_its_pages_print() {
    let (mut project, mut paper) = setup(vec![]);
    project.author = "Equipe".into();
    paper.props.code = "DOC-1".into();
    paper.props.date = "24.12.2026".into();
    let mut labels = labels();
    labels.look.page = "Página".into();
    labels.look.of = "de".into();
    labels.look.logo = "logo".into();
    // The aesthetic, its header, its footer and whether the first page repeats them.
    let looks = [
        (
            "especime",
            Some("ARQUITETURA|DOCUMENTO DE ARQUITETURA"),
            Some("DOC-1|{PAGE} / {NUMPAGES}"),
            (false, false),
        ),
        (
            "academico",
            Some("Arquitetura|24.12.2026"),
            Some("{PAGE}"),
            (false, true),
        ),
        (
            "corporativo",
            Some("LOGO  ·  40 × 12 mm|DOC-1  ·  Arquitetura"),
            Some("Equipe|Página {PAGE} de {NUMPAGES}"),
            (false, false),
        ),
        (
            "dither",
            Some("Arquitetura|DOC-1"),
            Some("DOC-1|{PAGE} / {NUMPAGES}"),
            (false, false),
        ),
        (
            "memorando",
            Some("Equipe|DOC-1"),
            Some("{PAGE}/{NUMPAGES}"),
            (true, true),
        ),
        (
            "caderno-tecnico",
            Some("Arquitetura|p. {PAGE}"),
            Some("DOC-1|24.12.2026"),
            (false, false),
        ),
        (
            "despojado",
            Some("arquitetura|{PAGE}/{NUMPAGES}"),
            None,
            (false, false),
        ),
        (
            "grade-suica",
            None,
            Some("Equipe|{PAGE} / {NUMPAGES}"),
            (false, false),
        ),
    ];
    for (name, header, footer, (header_first, footer_first)) in looks {
        let aesthetic = Aesthetic::builtin(name).unwrap().unwrap();
        let package = to_docx(&paper, &project, &aesthetic, &labels, &png_for);
        let parts = parts(&package);
        let found = |part: &str| parts.contains_key(part).then(|| line(&package, part));
        assert_eq!(found("word/header1.xml").as_deref(), header, "{name}");
        assert_eq!(found("word/footer1.xml").as_deref(), footer, "{name}");
        let document = part(&package, "word/document.xml");
        let first_page_alike =
            (header.is_none() || header_first) && (footer.is_none() || footer_first);
        assert_eq!(
            elements(&document, "w:titlePg").is_empty(),
            first_page_alike,
            "{name}"
        );
        let firsts = ["w:headerReference", "w:footerReference"]
            .iter()
            .flat_map(|tag| elements(&document, tag))
            .filter(|r| r["w:type"] == "first")
            .count();
        let expected = if first_page_alike {
            0
        } else {
            usize::from(header_first) + usize::from(footer_first)
        };
        assert_eq!(firsts, expected, "{name}");
    }
}

#[test]
fn an_svg_picture_block_is_a_png_that_carries_the_drawing() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#f00"/></svg>"##;
    let (project, paper) = setup(vec![BlockKind::Image {
        picture: Picture::from_bytes("image/svg+xml", svg),
        caption: "Figura".into(),
    }]);
    let package = docx(&project, &paper);
    let parts = parts(&package);
    assert!(parts["word/media/image1.png"].starts_with(b"\x89PNG"));
    assert_eq!(parts["word/media/image1.svg"], svg);
    let relationships = elements(
        &part(&package, "word/_rels/document.xml.rels"),
        "Relationship",
    );
    let target = |id: &str| {
        relationships
            .iter()
            .find(|r| r["Id"] == id)
            .map(|r| r["Target"].clone())
            .unwrap()
    };
    let document = part(&package, "word/document.xml");
    let blip = &elements(&document, "a:blip")[0];
    assert_eq!(target(&blip["r:embed"]), "media/image1.png");
    let vector = &elements(&document, "asvg:svgBlip")[0];
    assert_eq!(target(&vector["r:embed"]), "media/image1.svg");
    // The header's relationship ids still follow those of both pictures.
    let header = &elements(&document, "w:headerReference")[0];
    assert_eq!(target(&header["r:id"]), "header1.xml");
    assert!(part(&package, "[Content_Types].xml").contains("image/svg+xml"));
}

#[test]
fn gif_webp_and_bmp_picture_blocks_become_png() {
    for (mime, format) in [
        ("image/gif", image::ImageFormat::Gif),
        ("image/webp", image::ImageFormat::WebP),
        ("image/bmp", image::ImageFormat::Bmp),
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(6, 3, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut bytes, format)
            .unwrap();
        let (project, paper) = setup(vec![BlockKind::Image {
            picture: Picture::from_bytes(mime, bytes.get_ref()),
            caption: String::new(),
        }]);
        let package = docx(&project, &paper);
        assert!(
            parts(&package).contains_key("word/media/image1.png"),
            "{mime}"
        );
        let document = part(&package, "word/document.xml");
        assert_eq!(elements(&document, "a:blip").len(), 1, "{mime}");
    }
}

#[test]
fn the_corporate_header_shows_the_logo() {
    let (project, mut paper) = setup(vec![]);
    paper.props.logo = Some(Picture::from_bytes("image/png", &png()));
    let aesthetic = Aesthetic::builtin("corporativo").unwrap().unwrap();
    let package = to_docx(&paper, &project, &aesthetic, &labels(), &png_for);
    let parts = parts(&package);
    assert!(parts.contains_key("word/media/header1-image1.png"));
    let relationships = part(&package, "word/_rels/header1.xml.rels");
    let target = &elements(&relationships, "Relationship")[0];
    assert_eq!(target["Target"], "media/header1-image1.png");
    let header = part(&package, "word/header1.xml");
    assert_eq!(elements(&header, "a:blip")[0]["r:embed"], target["Id"]);
}

#[test]
fn a_callout_is_a_shaded_paragraph_under_its_label() {
    let (project, paper) = setup(vec![BlockKind::Callout {
        tone: CalloutTone::Danger,
        text: RichText::new("cuidado"),
    }]);
    let document = part(&docx(&project, &paper), "word/document.xml");
    assert_eq!(
        values(&document, "w:pStyle", "w:val").last().unwrap(),
        "Callout"
    );
    assert_eq!(values(&document, "w:shd", "w:fill"), ["FAE9EC"]);
    assert!(texts(&document, "w:t").contains(&"cuidado".to_string()));
}
