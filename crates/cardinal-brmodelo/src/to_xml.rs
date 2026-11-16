//! Writes a [`Diagram`] as brModelo 3 XML.
//!
//! [`to_xml`] emits a `<DIAGRAMA>` document brModelo 3 can open and [`crate::open_xml`] can read back. brModelo 3's loader reads integers with `Integer.valueOf` and fails on some missing nodes, so every element is written with the full property set the Java writer produces, using integral coordinates. `writer` holds the escaping and indentation helpers, `line` writes connections with their cardinality labels, and `table` writes logical tables and constraints.
//!
//! Two structures differ between the formats. An associative entity here is one element but two in XML, so a hidden relationship id is allocated for it and line ends that should attach to it are redirected. Cardinality labels are not top-level elements in XML; they are written inside the line they belong to.

use std::collections::{HashMap, HashSet};

use cardinal_core::*;

use line::line_el;
use table::table_el;
use writer::{int, W};

mod line;
mod table;
#[cfg(test)]
mod tests;
mod writer;

// Line vertices are stored as the top-left of a 6 px handle.
const HANDLE_HALF: f32 = 3.0;

const NESTED_TEXTS: &[&str] = &["FluxTexto", "TextoAtividade", "LivreTextoApenso"];

struct Ctx<'a> {
    diagram: &'a Diagram,
    next: u32,
    inner: HashMap<ElementId, u32>,
}

impl Ctx<'_> {
    fn fresh(&mut self) -> u32 {
        let id = self.next;
        self.next += 1;
        id
    }
}

fn shape_content(xml: &mut W, element: &Element, bounds: bool, dictionary: bool) {
    if bounds {
        xml.rect("Bounds", element.bounds);
    }
    xml.val("DisablePainted", false);
    xml.text("Texto", &element.text);
    xml.text("Observacao", &element.notes);
    if dictionary {
        xml.text("Dicionario", &element.dictionary);
    }
    xml.element_font(element);
    if let Some(color) = element.style.text_color {
        xml.val("ForeColor", color.to_brmodelo());
    }
    xml.val("Ancorado", false);
}

fn text_el(xml: &mut W, element: &Element) {
    xml.open("Texto", &[("ID", element.id.0.to_string())]);
    shape_content(xml, element, true, true);
    if let Some(element_id) = element.parent {
        xml.empty("Tag", &[("LinhaMestre", element_id.0.to_string())]);
    }
    xml.text(
        "Titulo",
        element
            .extra
            .get(cardinal_core::extra::TITLE)
            .map(String::as_str)
            .unwrap_or(""),
    );
    xml.val(
        "PaintTitulo",
        element
            .extra
            .get(cardinal_core::extra::TITLE)
            .is_some_and(|t| !t.is_empty()),
    );
    xml.val("Alinhamento", 0);
    xml.val("CentrarVertical", false);
    xml.val(
        "Tipo",
        element
            .extra
            .get(cardinal_core::extra::TEXT_KIND)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(1),
    );
    xml.val(
        "BackColor",
        element
            .style
            .fill
            .unwrap_or(Color(255, 255, 204, 255))
            .to_brmodelo(),
    );
    xml.val("Sombra", false);
    xml.val("CorSombra", "128,128,128,255");
    xml.val("Gradiente", false);
    xml.val("GradienteStartColor", "255,255,255,255");
    xml.val("GradienteEndColor", "204,204,204,255");
    xml.val("GradientePinteDetalhe", false);
    xml.val("GradienteCorDetalhe", "0,0,0,255");
    xml.val("GDirecao", 0);
    xml.val("Alfa", 100);
    xml.val("Autosize", false);
    xml.val("MovimentacaoManual", false);
    xml.close("Texto");
}

fn element(xml: &mut W, cx: &mut Ctx, element: &Element) {
    let diagram = cx.diagram;
    let id = element.id.0.to_string();
    match &element.kind {
        ElementKind::Entity => {
            xml.open("Entidade", &[("ID", id)]);
            shape_content(xml, element, true, true);
            xml.val(
                "AtributosOcultos",
                element
                    .extra
                    .get(cardinal_core::extra::HIDDEN_ATTRIBUTES)
                    .cloned()
                    .unwrap_or_default(),
            );
            xml.close("Entidade");
        }
        ElementKind::AssociativeEntity => {
            xml.open("EntidadeAssociativa", &[("ID", id)]);
            shape_content(xml, element, true, true);
            xml.val(
                "AtributosOcultos",
                element
                    .extra
                    .get(cardinal_core::extra::HIDDEN_ATTRIBUTES)
                    .cloned()
                    .unwrap_or_default(),
            );
            let inner = cx.inner[&element.id];
            xml.open("Relacionamento", &[("ID", inner.to_string())]);
            xml.val("DisablePainted", false);
            xml.text(
                "Texto",
                element
                    .extra
                    .get(cardinal_core::extra::RELATIONSHIP)
                    .map(String::as_str)
                    .unwrap_or(""),
            );
            xml.text("Observacao", "");
            xml.text("Dicionario", "");
            xml.element_font(element);
            xml.val("Ancorado", false);
            xml.close("Relacionamento");
            xml.close("EntidadeAssociativa");
        }
        ElementKind::Relationship => {
            xml.open("Relacionamento", &[("ID", id)]);
            shape_content(xml, element, true, true);
            xml.close("Relacionamento");
        }
        ElementKind::Attribute(attribute) => {
            xml.open("Atributo", &[("ID", id)]);
            shape_content(xml, element, true, true);
            xml.val("DirecaoFromInspector", attribute.direction);
            xml.val("Autosize", true);
            xml.val("Identificador", attribute.identifier);
            xml.val("Opcional", attribute.optional);
            xml.val("Multivalorado", attribute.multivalued);
            xml.val("CardMinFromString", &attribute.card_min);
            xml.val("CardMaxFromString", &attribute.card_max);
            xml.val("TipoAtributo", &attribute.data_type);
            xml.close("Atributo");
        }
        ElementKind::Specialization(specialization) | ElementKind::Union(specialization) => {
            let tag = if matches!(element.kind, ElementKind::Union(_)) {
                "Uniao"
            } else {
                "Especializacao"
            };
            xml.open(tag, &[("ID", id)]);
            shape_content(xml, element, true, true);
            xml.val("Direcao", specialization.direction.min(3));
            let general = specialization
                .general
                .filter(|g| diagram.get(*g).is_some())
                .map(|g| g.0 as i64)
                .unwrap_or(-1);
            xml.empty("Ocupado01", &[("ID", general.to_string())]);
            xml.empty("Ocupado02", &[("ID", "-1".into())]);
            xml.empty("Ocupado03", &[("ID", "-1".into())]);
            xml.val("Parcial", !specialization.total);
            xml.close(tag);
        }
        ElementKind::Table(logical_table) => table_el(xml, diagram, element, logical_table),
        ElementKind::Line(connection) => line_el(xml, cx, element, connection),
        ElementKind::Text => {
            let nested = element
                .parent
                .is_some_and(|p| diagram.get(p).is_some_and(|x| x.line().is_some()))
                && element
                    .extra
                    .get(crate::BRMODELO_CLASS)
                    .is_some_and(|c| NESTED_TEXTS.contains(&c.as_str()));
            if !nested {
                text_el(xml, element);
            }
        }
        ElementKind::Legend { items } => {
            xml.open("Legenda", &[("ID", id)]);
            shape_content(xml, element, true, true);
            xml.text("Diagrama", diagram.kind.label());
            xml.val("Tipo", 0);
            xml.open("Itens", &[]);
            for it in items {
                xml.empty(
                    "ItemLegenda",
                    &[
                        ("Cor", it.color.unwrap_or(Color::BLACK).to_brmodelo()),
                        ("Tag", "0".into()),
                        ("Texto", it.text.clone()),
                    ],
                );
            }
            xml.close("Itens");
            xml.close("Legenda");
        }
        ElementKind::Shape { shape } => {
            let class = cardinal_core::shapes::brmodelo_class(shape);
            let tag: String = class
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            if tag.is_empty() {
                return;
            }
            xml.open(&tag, &[("ID", id)]);
            shape_content(xml, element, true, true);
            xml.close(&tag);
        }
        // The brModelo format has no groups; their members are written on their own.
        ElementKind::Cardinality(_) | ElementKind::Group => {}
    }
}

fn hex_id(name: &str) -> String {
    // Deterministic stand-in for the brModelo random UniversalUnicID, which the old app regenerates on load.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in name.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let text = format!("{hash:016X}");
    format!(
        "{}-{}-{}-{}-{}-{}-{}",
        &text[0..4],
        &text[4..6],
        &text[6..10],
        &text[10..12],
        &text[12..14],
        &text[14..16],
        &text[0..2]
    )
}

/// Serializes `diagram` to XML text. Duplicate element ids are written once, and shapes without a brModelo class are
/// skipped.
pub fn to_xml(diagram: &Diagram) -> String {
    let mut cx = Ctx {
        diagram,
        next: diagram.elements.iter().map(|e| e.id.0).max().unwrap_or(0) + 1,
        inner: HashMap::new(),
    };
    for entity in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::AssociativeEntity))
    {
        let id = cx.fresh();
        cx.inner.insert(entity.id, id);
    }
    let info = cx.fresh();
    let mut xml = W {
        text: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>"),
        depth: 0,
    };
    xml.text.push_str(&format!(
        "<DIAGRAMA ID=\"{info}\" TIPO=\"{}\" UniversalUnicID=\"{}\">",
        diagram.kind.brmodelo_name(),
        hex_id(&diagram.name)
    ));
    xml.depth = 1;
    xml.open("InfoDiagrama", &[("ID", info.to_string())]);
    xml.val("Versao", "3.3.1");
    xml.text("Autores", &diagram.author);
    xml.text("Observacao", &diagram.notes);
    let ext = layout::extent(diagram).unwrap_or_default();
    xml.val("Width", int(ext.right().max(800.0) + 40.0));
    xml.val("Height", int(ext.bottom().max(600.0) + 40.0));
    xml.val("Alinhamento_v", 50);
    xml.val("Alinhamento_h", 60);
    xml.val("Zoom", 100);
    // Lines take this font when the old app creates them (their own XML has none).
    xml.font(&Font::default());
    xml.empty("Localizacao", &[("Left", "0".into()), ("Top", "0".into())]);
    xml.val("Realce", false);
    if diagram.kind == DiagramKind::Logical {
        xml.val(
            "SeparatorSQL",
            cardinal_core::extra::statement_separator(&diagram.extra).to_string(),
        );
        xml.val(
            "Prefixo",
            cardinal_core::extra::schema_prefix(&diagram.extra).to_string(),
        );
    }
    xml.close("InfoDiagrama");
    let mut seen = HashSet::new();
    for diagram_element in &diagram.elements {
        if seen.insert(diagram_element.id) {
            element(&mut xml, &mut cx, diagram_element);
        }
    }
    xml.depth = 0;
    xml.text.push_str("\n</DIAGRAMA>\n");
    xml.text
}
