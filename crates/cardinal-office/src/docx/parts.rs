//! The fixed parts of a Word package: content types, relationships, styles, numbering and settings.

use cardinal_core::Color;

use super::{Image, Line, Running, Theme};
use crate::xml::{Xml, NS_PACKAGE_RELATIONSHIPS, RELATIONSHIP};

pub(super) const NS_MAIN: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const NS_CONTENT_TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const WORD_ML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

/// The relationship id of the first picture; `rId1` to `rId3` are the styles, numbering and settings parts.
pub(super) const FIRST_IMAGE_ID: usize = 4;
/// The `w:numId` of bulleted lists. Numbered lists get one id each from the next, so each starts at 1.
pub(super) const BULLET_NUMBERING: usize = 1;
const LEVELS: usize = 9;

pub(super) fn hex(color: Color) -> String {
    format!("{:02X}{:02X}{:02X}", color.0, color.1, color.2)
}

/// A size in points as the half-points `w:sz` counts in.
pub(super) fn half_points(points: f32) -> String {
    format!("{}", (points.max(0.0) * 2.0).round() as u32)
}

pub(super) fn content_types<'a>(
    images: impl Iterator<Item = &'a Image>,
    running: &Running,
    footnotes: bool,
) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Types", &[("xmlns", NS_CONTENT_TYPES)]);
    xml.empty(
        "Default",
        &[
            ("Extension", "rels"),
            (
                "ContentType",
                "application/vnd.openxmlformats-package.relationships+xml",
            ),
        ],
    );
    xml.empty(
        "Default",
        &[("Extension", "xml"), ("ContentType", "application/xml")],
    );
    let mut seen: Vec<&str> = Vec::new();
    for image in images {
        let extension = image.format.extension();
        if seen.contains(&extension) {
            continue;
        }
        seen.push(extension);
        xml.empty(
            "Default",
            &[
                ("Extension", extension),
                ("ContentType", image.format.content_type()),
            ],
        );
    }
    let fixed = [
        ("/word/document.xml", format!("{WORD_ML}.document.main+xml")),
        ("/word/styles.xml", format!("{WORD_ML}.styles+xml")),
        ("/word/numbering.xml", format!("{WORD_ML}.numbering+xml")),
        ("/word/settings.xml", format!("{WORD_ML}.settings+xml")),
        ("/word/fontTable.xml", format!("{WORD_ML}.fontTable+xml")),
        (
            "/docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml".to_string(),
        ),
        (
            "/docProps/app.xml",
            "application/vnd.openxmlformats-officedocument.extended-properties+xml".to_string(),
        ),
    ];
    for (part, kind) in &fixed {
        xml.empty("Override", &[("PartName", part), ("ContentType", kind)]);
    }
    if footnotes {
        xml.empty(
            "Override",
            &[
                ("PartName", "/word/footnotes.xml"),
                ("ContentType", &format!("{WORD_ML}.footnotes+xml")),
            ],
        );
    }
    for part in running.parts() {
        xml.empty(
            "Override",
            &[
                ("PartName", &format!("/word/{}.xml", part.name)),
                ("ContentType", &format!("{WORD_ML}.{}+xml", part.kind)),
            ],
        );
    }
    xml.finish()
}

/// The relationship ids of [`Running::parts`], which come after the font table.
pub(super) fn running_ids(images: usize, running: &Running) -> Vec<String> {
    let first = FIRST_IMAGE_ID + images + 1;
    (first..)
        .take(running.parts().len())
        .map(|id| format!("rId{id}"))
        .collect()
}

/// The relationships of a header or footer that shows pictures, numbered from `rId1`.
pub(super) fn picture_relationships(images: &[(String, Image)]) -> Vec<u8> {
    let targets = images
        .iter()
        .map(|(name, _)| ("image", format!("media/{name}")));
    relationships_part(targets)
}

fn relationships_part<'a>(targets: impl Iterator<Item = (&'a str, String)>) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("Relationships", &[("xmlns", NS_PACKAGE_RELATIONSHIPS)]);
    for (i, (kind, target)) in targets.enumerate() {
        xml.empty(
            "Relationship",
            &[
                ("Id", &format!("rId{}", i + 1)),
                ("Type", &format!("{RELATIONSHIP}/{kind}")),
                ("Target", &target),
            ],
        );
    }
    xml.finish()
}

pub(super) fn document_relationships(
    images: &[(String, Image)],
    running: &Running,
    footnotes: bool,
) -> Vec<u8> {
    let mut targets: Vec<(&str, String)> = vec![
        ("styles", "styles.xml".to_string()),
        ("numbering", "numbering.xml".to_string()),
        ("settings", "settings.xml".to_string()),
    ];
    targets.extend(
        images
            .iter()
            .map(|(name, _)| ("image", format!("media/{name}"))),
    );
    targets.push(("fontTable", "fontTable.xml".to_string()));
    targets.extend(
        running
            .parts()
            .iter()
            .map(|part| (part.kind, format!("{}.xml", part.name))),
    );
    // Last, so that the ids of the headers and footers stay where `running_ids` counts them.
    if footnotes {
        targets.push(("footnotes", "footnotes.xml".to_string()));
    }
    relationships_part(targets.into_iter())
}

/// Declares every font of the theme with its family and pitch, so that a viewer without the font substitutes a
/// sans-serif (or a fixed-pitch face for the mono font) rather than its default serif.
pub(super) fn font_table(theme: &Theme) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("w:fonts", &[("xmlns:w", NS_MAIN)]);
    let mut declared: Vec<&str> = Vec::new();
    let fonts = [
        &theme.body_font,
        &theme.heading_font,
        &theme.display_font,
        &theme.mono_font,
    ];
    for name in fonts {
        if declared.contains(&name.as_str()) {
            continue;
        }
        declared.push(name);
        let mono = *name == theme.mono_font;
        let (family, pitch, alternative) = match (mono, serif(name)) {
            (true, _) => ("modern", "fixed", "Consolas"),
            (false, true) => ("roman", "variable", "Georgia"),
            (false, false) => ("swiss", "variable", "Arial"),
        };
        xml.start("w:font", &[("w:name", name)]);
        xml.empty("w:altName", &[("w:val", alternative)]);
        xml.empty("w:family", &[("w:val", family)]);
        xml.empty("w:pitch", &[("w:val", pitch)]).end();
    }
    xml.finish()
}

/// Whether `name` is a serif face, going by the names of the common ones.
fn serif(name: &str) -> bool {
    let name = name.to_lowercase();
    let known = [
        "georgia",
        "times",
        "garamond",
        "palatino",
        "cambria",
        "fraunces",
        "merriweather",
        "playfair",
        "lora",
        "baskerville",
    ];
    (name.contains("serif") && !name.contains("sans")) || known.iter().any(|k| name.contains(k))
}

/// Word refreshes the table of contents and the figure numbers when it opens the file.
pub(super) fn settings() -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("w:settings", &[("xmlns:w", NS_MAIN)]);
    xml.empty("w:defaultTabStop", &[("w:val", "720")]);
    xml.empty("w:updateFields", &[("w:val", "true")]);
    xml.finish()
}

/// One abstract list of bullets, one of numbers, a numbering for bullets and `ordered_lists` for numbers, each of
/// which restarts at 1.
pub(super) fn numbering(ordered_lists: usize) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("w:numbering", &[("xmlns:w", NS_MAIN)]);
    for (id, bullets) in [("0", true), ("1", false)] {
        xml.start("w:abstractNum", &[("w:abstractNumId", id)]);
        xml.empty("w:multiLevelType", &[("w:val", "hybridMultilevel")]);
        for level in 0..LEVELS {
            let (format, text) = match (bullets, level % 3) {
                (true, 1) => ("bullet", "\u{2013}".to_string()),
                (true, _) => ("bullet", "\u{2022}".to_string()),
                (false, 1) => ("lowerLetter", format!("%{}.", level + 1)),
                (false, 2) => ("lowerRoman", format!("%{}.", level + 1)),
                (false, _) => ("decimal", format!("%{}.", level + 1)),
            };
            let indent = 360 * (level + 1);
            xml.start("w:lvl", &[("w:ilvl", &level.to_string())]);
            xml.empty("w:start", &[("w:val", "1")]);
            xml.empty("w:numFmt", &[("w:val", format)]);
            xml.empty("w:lvlText", &[("w:val", &text)]);
            xml.empty("w:lvlJc", &[("w:val", "left")]);
            xml.start("w:pPr", &[]);
            xml.empty(
                "w:ind",
                &[("w:left", &indent.to_string()), ("w:hanging", "360")],
            );
            xml.end().end();
        }
        xml.end();
    }
    xml.start("w:num", &[("w:numId", &BULLET_NUMBERING.to_string())]);
    xml.empty("w:abstractNumId", &[("w:val", "0")]).end();
    for list in 0..ordered_lists {
        let id = BULLET_NUMBERING + 1 + list;
        xml.start("w:num", &[("w:numId", &id.to_string())]);
        xml.empty("w:abstractNumId", &[("w:val", "1")]);
        for level in 0..LEVELS {
            xml.start("w:lvlOverride", &[("w:ilvl", &level.to_string())]);
            xml.empty("w:startOverride", &[("w:val", "1")]).end();
        }
        xml.end();
    }
    xml.finish()
}

/// The styles of the document: the three heading levels, the cover, quotes, code, captions, the table of contents,
/// lists and tables, all from the theme.
pub(super) fn styles(theme: &Theme, running: &Running) -> Vec<u8> {
    let mut xml = Xml::new();
    xml.start("w:styles", &[("xmlns:w", NS_MAIN)]);
    let line = (240.0 * (1.0 + theme.leading.clamp(0.0, 2.0)))
        .round()
        .to_string();
    xml.start("w:docDefaults", &[]);
    xml.start("w:rPrDefault", &[]).start("w:rPr", &[]);
    fonts(&mut xml, &theme.body_font);
    size(&mut xml, theme.body_size);
    xml.end().end();
    xml.start("w:pPrDefault", &[]).start("w:pPr", &[]);
    xml.empty(
        "w:spacing",
        &[
            ("w:after", "120"),
            ("w:line", &line),
            ("w:lineRule", "auto"),
        ],
    );
    xml.end().end().end();

    let ink = hex(theme.ink);
    let muted = hex(theme.muted);
    let rule_color = hex(theme.rule);
    let rule_size = ((theme.hairline.max(0.25)) * 8.0).round().to_string();

    paragraph_style(&mut xml, "Normal", "Normal", None, true, |_| {});
    for (n, points) in theme.heading_sizes.iter().enumerate() {
        let level = n + 1;
        let id = format!("Heading{level}");
        let name = format!("heading {level}");
        paragraph_style(&mut xml, &id, &name, Some("Normal"), false, |xml| {
            xml.empty("w:next", &[("w:val", "Normal")]);
            xml.empty("w:qFormat", &[]);
            xml.start("w:pPr", &[]);
            xml.empty("w:keepNext", &[]);
            xml.empty("w:keepLines", &[]);
            xml.empty(
                "w:spacing",
                &[
                    ("w:before", &(480 - 80 * n).to_string()),
                    ("w:after", "120"),
                ],
            );
            xml.empty("w:outlineLvl", &[("w:val", &n.to_string())]);
            xml.end();
            xml.start("w:rPr", &[]);
            fonts(xml, &theme.heading_font);
            xml.empty("w:b", &[]);
            xml.empty("w:color", &[("w:val", &ink)]);
            size(xml, *points);
            xml.end();
        });
    }
    paragraph_style(&mut xml, "Title", "Title", Some("Normal"), false, |xml| {
        xml.empty("w:next", &[("w:val", "Normal")]);
        xml.empty("w:qFormat", &[]);
        xml.start("w:pPr", &[]);
        xml.empty("w:spacing", &[("w:before", "240"), ("w:after", "480")]);
        xml.end();
        xml.start("w:rPr", &[]);
        fonts(xml, &theme.display_font);
        xml.empty("w:color", &[("w:val", &ink)]);
        size(xml, theme.title_size);
        xml.end();
    });
    paragraph_style(
        &mut xml,
        "CoverTags",
        "Cover tags",
        Some("Normal"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.empty("w:spacing", &[("w:before", "1200"), ("w:after", "120")]);
            xml.end();
            xml.start("w:rPr", &[]);
            fonts(xml, &theme.mono_font);
            xml.empty("w:color", &[("w:val", &muted)]);
            size(xml, theme.small_size);
            xml.end();
        },
    );
    paragraph_style(&mut xml, "Quote", "Quote", Some("Normal"), false, |xml| {
        xml.empty("w:qFormat", &[]);
        xml.start("w:pPr", &[]);
        xml.empty("w:spacing", &[("w:before", "120"), ("w:after", "120")]);
        xml.empty("w:ind", &[("w:left", "567"), ("w:right", "567")]);
        xml.end();
        xml.start("w:rPr", &[]);
        xml.empty("w:i", &[]);
        xml.empty("w:color", &[("w:val", &muted)]);
        xml.end();
    });
    paragraph_style(
        &mut xml,
        "Callout",
        "Callout",
        Some("Normal"),
        false,
        |xml| {
            xml.empty("w:qFormat", &[]);
            xml.start("w:pPr", &[]);
            xml.empty("w:keepLines", &[]);
            xml.empty("w:spacing", &[("w:before", "120"), ("w:after", "120")]);
            xml.empty("w:ind", &[("w:left", "170"), ("w:right", "170")]);
            xml.end();
        },
    );
    paragraph_style(
        &mut xml,
        "CodeBlock",
        "Code block",
        Some("Normal"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.empty("w:keepLines", &[]);
            xml.empty(
                "w:shd",
                &[
                    ("w:val", "clear"),
                    ("w:color", "auto"),
                    ("w:fill", &hex(theme.fill)),
                ],
            );
            xml.empty(
                "w:spacing",
                &[
                    ("w:before", "120"),
                    ("w:after", "120"),
                    ("w:line", "240"),
                    ("w:lineRule", "auto"),
                ],
            );
            xml.empty("w:ind", &[("w:left", "113"), ("w:right", "113")]);
            xml.end();
            xml.start("w:rPr", &[]);
            fonts(xml, &theme.mono_font);
            size(xml, theme.small_size);
            xml.end();
        },
    );
    paragraph_style(
        &mut xml,
        "PartTitle",
        "Part title",
        Some("Normal"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.empty("w:keepNext", &[]);
            xml.empty("w:spacing", &[("w:before", "240"), ("w:after", "80")]);
            xml.end();
            xml.start("w:rPr", &[]);
            fonts(xml, &theme.heading_font);
            xml.empty("w:b", &[]);
            xml.end();
        },
    );
    paragraph_style(
        &mut xml,
        "Placeholder",
        "Placeholder",
        Some("Normal"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.empty("w:jc", &[("w:val", "center")]);
            xml.end();
            xml.start("w:rPr", &[]);
            fonts(xml, &theme.mono_font);
            xml.empty("w:color", &[("w:val", &muted)]);
            size(xml, theme.small_size);
            xml.end();
        },
    );
    paragraph_style(
        &mut xml,
        "Caption",
        "caption",
        Some("Normal"),
        false,
        |xml| {
            xml.empty("w:qFormat", &[]);
            xml.start("w:pPr", &[]);
            xml.empty("w:spacing", &[("w:before", "60"), ("w:after", "240")]);
            xml.empty("w:jc", &[("w:val", "center")]);
            xml.end();
            xml.start("w:rPr", &[]);
            fonts(xml, &theme.mono_font);
            xml.empty("w:color", &[("w:val", &muted)]);
            size(xml, theme.small_size);
            xml.end();
        },
    );
    paragraph_style(&mut xml, "Figure", "Figure", Some("Normal"), false, |xml| {
        xml.start("w:pPr", &[]);
        xml.empty("w:keepNext", &[]);
        xml.empty("w:spacing", &[("w:before", "240"), ("w:after", "0")]);
        xml.empty("w:jc", &[("w:val", "center")]);
        xml.end();
    });
    paragraph_style(
        &mut xml,
        "TOCHeading",
        "TOC Heading",
        Some("Normal"),
        false,
        |xml| {
            xml.empty("w:next", &[("w:val", "Normal")]);
            xml.start("w:pPr", &[]);
            xml.empty("w:keepNext", &[]);
            xml.empty("w:spacing", &[("w:before", "240"), ("w:after", "120")]);
            xml.end();
            xml.start("w:rPr", &[]);
            fonts(xml, &theme.heading_font);
            xml.empty("w:b", &[]);
            size(xml, theme.heading_sizes[1]);
            xml.end();
        },
    );
    for level in 1..=3_usize {
        let id = format!("TOC{level}");
        let name = format!("toc {level}");
        paragraph_style(&mut xml, &id, &name, Some("Normal"), false, |xml| {
            xml.start("w:pPr", &[]);
            xml.empty("w:spacing", &[("w:after", "60")]);
            xml.empty("w:ind", &[("w:left", &(220 * (level - 1)).to_string())]);
            xml.end();
        });
    }
    paragraph_style(
        &mut xml,
        "ListParagraph",
        "List Paragraph",
        Some("Normal"),
        false,
        |xml| {
            xml.empty("w:qFormat", &[]);
            xml.start("w:pPr", &[]);
            xml.empty("w:spacing", &[("w:after", "60")]);
            xml.end();
        },
    );
    paragraph_style(
        &mut xml,
        "TableText",
        "Table text",
        Some("Normal"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.empty(
                "w:spacing",
                &[
                    ("w:before", "40"),
                    ("w:after", "40"),
                    ("w:line", "240"),
                    ("w:lineRule", "auto"),
                ],
            );
            xml.end();
            xml.start("w:rPr", &[]);
            size(xml, theme.small_size);
            xml.end();
        },
    );
    paragraph_style(
        &mut xml,
        "TableHeader",
        "Table header",
        Some("TableText"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.empty("w:keepNext", &[]);
            xml.end();
            xml.start("w:rPr", &[]);
            xml.empty("w:b", &[]);
            xml.end();
        },
    );
    for (id, name, side, line) in [
        ("Header", "header", "w:bottom", &running.header),
        ("Footer", "footer", "w:top", &running.footer),
    ] {
        if let Some(line) = line {
            running_style(&mut xml, (id, name, side), line, theme, &rule_size);
        }
    }
    paragraph_style(
        &mut xml,
        "Divider",
        "Divider",
        Some("Normal"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.start("w:pBdr", &[]);
            xml.empty(
                "w:bottom",
                &[
                    ("w:val", "single"),
                    ("w:sz", &rule_size),
                    ("w:space", "1"),
                    ("w:color", &rule_color),
                ],
            );
            xml.end();
            xml.empty("w:spacing", &[("w:before", "240"), ("w:after", "240")]);
            xml.end();
        },
    );

    paragraph_style(
        &mut xml,
        "FootnoteText",
        "footnote text",
        Some("Normal"),
        false,
        |xml| {
            xml.start("w:pPr", &[]);
            xml.empty(
                "w:spacing",
                &[("w:after", "0"), ("w:line", "240"), ("w:lineRule", "auto")],
            );
            xml.end();
            xml.start("w:rPr", &[]);
            size(xml, theme.small_size);
            xml.end();
        },
    );
    xml.start(
        "w:style",
        &[("w:type", "character"), ("w:styleId", "FootnoteReference")],
    );
    xml.empty("w:name", &[("w:val", "footnote reference")]);
    xml.start("w:rPr", &[]);
    xml.empty("w:vertAlign", &[("w:val", "superscript")]);
    xml.end().end();

    xml.start(
        "w:style",
        &[("w:type", "character"), ("w:styleId", "Hyperlink")],
    );
    xml.empty("w:name", &[("w:val", "Hyperlink")]);
    xml.start("w:rPr", &[]);
    xml.empty("w:u", &[("w:val", "single")]);
    xml.end().end();

    xml.start(
        "w:style",
        &[
            ("w:type", "table"),
            ("w:default", "1"),
            ("w:styleId", "TableNormal"),
        ],
    );
    xml.empty("w:name", &[("w:val", "Normal Table")]);
    xml.start("w:tblPr", &[]);
    xml.empty("w:tblInd", &[("w:w", "0"), ("w:type", "dxa")]);
    xml.start("w:tblCellMar", &[]);
    for (side, width) in [
        ("top", "0"),
        ("left", "108"),
        ("bottom", "0"),
        ("right", "108"),
    ] {
        xml.empty(&format!("w:{side}"), &[("w:w", width), ("w:type", "dxa")]);
    }
    xml.end().end().end();

    xml.start(
        "w:style",
        &[("w:type", "table"), ("w:styleId", "TableGrid")],
    );
    xml.empty("w:name", &[("w:val", "Table Grid")]);
    xml.empty("w:basedOn", &[("w:val", "TableNormal")]);
    xml.start("w:tblPr", &[]);
    xml.start("w:tblBorders", &[]);
    for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        xml.empty(
            &format!("w:{side}"),
            &[
                ("w:val", "single"),
                ("w:sz", &rule_size),
                ("w:space", "0"),
                ("w:color", &rule_color),
            ],
        );
    }
    xml.end().end().end();
    xml.finish()
}

fn running_style(
    xml: &mut Xml,
    (id, name, side): (&str, &str, &str),
    line: &Line,
    theme: &Theme,
    rule_size: &str,
) {
    paragraph_style(xml, id, name, Some("Normal"), false, |xml| {
        xml.start("w:pPr", &[]);
        if let Some(rule) = line.rule {
            xml.start("w:pBdr", &[]);
            xml.empty(
                side,
                &[
                    ("w:val", "single"),
                    ("w:sz", rule_size),
                    ("w:space", "4"),
                    ("w:color", &hex(rule)),
                ],
            );
            xml.end();
        }
        xml.empty(
            "w:spacing",
            &[("w:after", "0"), ("w:line", "240"), ("w:lineRule", "auto")],
        );
        xml.end();
        xml.start("w:rPr", &[]);
        fonts(xml, &line.font);
        if line.italic {
            xml.empty("w:i", &[]);
        }
        xml.empty("w:color", &[("w:val", &hex(line.color))]);
        size(xml, theme.small_size);
        xml.end();
    });
}

pub(super) fn fonts(xml: &mut Xml, family: &str) {
    xml.empty(
        "w:rFonts",
        &[
            ("w:ascii", family),
            ("w:hAnsi", family),
            ("w:cs", family),
            ("w:eastAsia", family),
        ],
    );
}

pub(super) fn size(xml: &mut Xml, points: f32) {
    xml.empty("w:sz", &[("w:val", &half_points(points))]);
}

/// A paragraph style. `fill` writes the style's properties, in schema order, after its name and base.
fn paragraph_style(
    xml: &mut Xml,
    id: &str,
    name: &str,
    based_on: Option<&str>,
    default: bool,
    fill: impl FnOnce(&mut Xml),
) {
    let mut attributes = vec![("w:type", "paragraph"), ("w:styleId", id)];
    if default {
        attributes.push(("w:default", "1"));
    }
    xml.start("w:style", &attributes);
    xml.empty("w:name", &[("w:val", name)]);
    if let Some(base) = based_on {
        xml.empty("w:basedOn", &[("w:val", base)]);
    }
    fill(xml);
    xml.end();
}
