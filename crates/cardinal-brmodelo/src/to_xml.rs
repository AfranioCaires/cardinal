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
        let v = self.next;
        self.next += 1;
        v
    }
}

fn shape_content(w: &mut W, element: &Element, bounds: bool, dictionary: bool) {
    if bounds {
        w.rect("Bounds", element.bounds);
    }
    w.val("DisablePainted", false);
    w.text("Texto", &element.text);
    w.text("Observacao", &element.notes);
    if dictionary {
        w.text("Dicionario", &element.dictionary);
    }
    w.element_font(element);
    if let Some(color) = element.style.text_color {
        w.val("ForeColor", color.to_brmodelo());
    }
    w.val("Ancorado", false);
}

fn text_el(w: &mut W, element: &Element) {
    w.open("Texto", &[("ID", element.id.0.to_string())]);
    shape_content(w, element, true, true);
    if let Some(element_id) = element.parent {
        w.empty("Tag", &[("LinhaMestre", element_id.0.to_string())]);
    }
    w.text(
        "Titulo",
        element
            .extra
            .get(cardinal_core::extra::TITLE)
            .map(String::as_str)
            .unwrap_or(""),
    );
    w.val(
        "PaintTitulo",
        element
            .extra
            .get(cardinal_core::extra::TITLE)
            .is_some_and(|t| !t.is_empty()),
    );
    w.val("Alinhamento", 0);
    w.val("CentrarVertical", false);
    w.val(
        "Tipo",
        element
            .extra
            .get(cardinal_core::extra::TEXT_KIND)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(1),
    );
    w.val(
        "BackColor",
        element
            .style
            .fill
            .unwrap_or(Color(255, 255, 204, 255))
            .to_brmodelo(),
    );
    w.val("Sombra", false);
    w.val("CorSombra", "128,128,128,255");
    w.val("Gradiente", false);
    w.val("GradienteStartColor", "255,255,255,255");
    w.val("GradienteEndColor", "204,204,204,255");
    w.val("GradientePinteDetalhe", false);
    w.val("GradienteCorDetalhe", "0,0,0,255");
    w.val("GDirecao", 0);
    w.val("Alfa", 100);
    w.val("Autosize", false);
    w.val("MovimentacaoManual", false);
    w.close("Texto");
}

fn element(w: &mut W, cx: &mut Ctx, element: &Element) {
    let diagram = cx.diagram;
    let id = element.id.0.to_string();
    match &element.kind {
        ElementKind::Entity => {
            w.open("Entidade", &[("ID", id)]);
            shape_content(w, element, true, true);
            w.val(
                "AtributosOcultos",
                element
                    .extra
                    .get(cardinal_core::extra::HIDDEN_ATTRIBUTES)
                    .cloned()
                    .unwrap_or_default(),
            );
            w.close("Entidade");
        }
        ElementKind::AssociativeEntity => {
            w.open("EntidadeAssociativa", &[("ID", id)]);
            shape_content(w, element, true, true);
            w.val(
                "AtributosOcultos",
                element
                    .extra
                    .get(cardinal_core::extra::HIDDEN_ATTRIBUTES)
                    .cloned()
                    .unwrap_or_default(),
            );
            let inner = cx.inner[&element.id];
            w.open("Relacionamento", &[("ID", inner.to_string())]);
            w.val("DisablePainted", false);
            w.text(
                "Texto",
                element
                    .extra
                    .get(cardinal_core::extra::RELATIONSHIP)
                    .map(String::as_str)
                    .unwrap_or(""),
            );
            w.text("Observacao", "");
            w.text("Dicionario", "");
            w.element_font(element);
            w.val("Ancorado", false);
            w.close("Relacionamento");
            w.close("EntidadeAssociativa");
        }
        ElementKind::Relationship => {
            w.open("Relacionamento", &[("ID", id)]);
            shape_content(w, element, true, true);
            w.close("Relacionamento");
        }
        ElementKind::Attribute(a) => {
            w.open("Atributo", &[("ID", id)]);
            shape_content(w, element, true, true);
            w.val("DirecaoFromInspector", a.direction);
            w.val("Autosize", true);
            w.val("Identificador", a.identifier);
            w.val("Opcional", a.optional);
            w.val("Multivalorado", a.multivalued);
            w.val("CardMinFromString", &a.card_min);
            w.val("CardMaxFromString", &a.card_max);
            w.val("TipoAtributo", &a.data_type);
            w.close("Atributo");
        }
        ElementKind::Specialization(s) | ElementKind::Union(s) => {
            let tag = if matches!(element.kind, ElementKind::Union(_)) {
                "Uniao"
            } else {
                "Especializacao"
            };
            w.open(tag, &[("ID", id)]);
            shape_content(w, element, true, true);
            w.val("Direcao", s.direction.min(3));
            let g = s
                .general
                .filter(|g| diagram.get(*g).is_some())
                .map(|g| g.0 as i64)
                .unwrap_or(-1);
            w.empty("Ocupado01", &[("ID", g.to_string())]);
            w.empty("Ocupado02", &[("ID", "-1".into())]);
            w.empty("Ocupado03", &[("ID", "-1".into())]);
            w.val("Parcial", !s.total);
            w.close(tag);
        }
        ElementKind::Table(t) => table_el(w, diagram, element, t),
        ElementKind::Line(l) => line_el(w, cx, element, l),
        ElementKind::Text => {
            let nested = element
                .parent
                .is_some_and(|p| diagram.get(p).is_some_and(|x| x.line().is_some()))
                && element
                    .extra
                    .get(crate::BRMODELO_CLASS)
                    .is_some_and(|c| NESTED_TEXTS.contains(&c.as_str()));
            if !nested {
                text_el(w, element);
            }
        }
        ElementKind::Legend { items } => {
            w.open("Legenda", &[("ID", id)]);
            shape_content(w, element, true, true);
            w.text("Diagrama", diagram.kind.label());
            w.val("Tipo", 0);
            w.open("Itens", &[]);
            for it in items {
                w.empty(
                    "ItemLegenda",
                    &[
                        ("Cor", it.color.unwrap_or(Color::BLACK).to_brmodelo()),
                        ("Tag", "0".into()),
                        ("Texto", it.text.clone()),
                    ],
                );
            }
            w.close("Itens");
            w.close("Legenda");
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
            w.open(&tag, &[("ID", id)]);
            shape_content(w, element, true, true);
            w.close(&tag);
        }
        // The brModelo format has no groups; their members are written on their own.
        ElementKind::Cardinality(_) | ElementKind::Group => {}
    }
}

fn hex_id(s: &str) -> String {
    // Deterministic stand-in for the brModelo random UniversalUnicID, which the old app regenerates on load.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let text = format!("{h:016X}");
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

/// Serializes `d` to XML text. Duplicate element ids are written once, and shapes without a brModelo class are skipped.
pub fn to_xml(diagram: &Diagram) -> String {
    let mut cx = Ctx {
        diagram,
        next: diagram.elements.iter().map(|e| e.id.0).max().unwrap_or(0) + 1,
        inner: HashMap::new(),
    };
    for e in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::AssociativeEntity))
    {
        let id = cx.fresh();
        cx.inner.insert(e.id, id);
    }
    let info = cx.fresh();
    let mut w = W {
        text: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>"),
        depth: 0,
    };
    w.text.push_str(&format!(
        "<DIAGRAMA ID=\"{info}\" TIPO=\"{}\" UniversalUnicID=\"{}\">",
        diagram.kind.brmodelo_name(),
        hex_id(&diagram.name)
    ));
    w.depth = 1;
    w.open("InfoDiagrama", &[("ID", info.to_string())]);
    w.val("Versao", "3.3.1");
    w.text("Autores", &diagram.author);
    w.text("Observacao", &diagram.notes);
    let ext = layout::extent(diagram).unwrap_or_default();
    w.val("Width", int(ext.right().max(800.0) + 40.0));
    w.val("Height", int(ext.bottom().max(600.0) + 40.0));
    w.val("Alinhamento_v", 50);
    w.val("Alinhamento_h", 60);
    w.val("Zoom", 100);
    // Lines take this font when the old app creates them (their own XML has none).
    w.font(&Font::default());
    w.empty("Localizacao", &[("Left", "0".into()), ("Top", "0".into())]);
    w.val("Realce", false);
    if diagram.kind == DiagramKind::Logical {
        w.val(
            "SeparatorSQL",
            cardinal_core::extra::statement_separator(&diagram.extra).to_string(),
        );
        w.val(
            "Prefixo",
            cardinal_core::extra::schema_prefix(&diagram.extra).to_string(),
        );
    }
    w.close("InfoDiagrama");
    let mut seen = HashSet::new();
    for e in &diagram.elements {
        if seen.insert(e.id) {
            element(&mut w, &mut cx, e);
        }
    }
    w.depth = 0;
    w.text.push_str("\n</DIAGRAMA>\n");
    w.text
}
