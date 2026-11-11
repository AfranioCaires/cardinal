//! Writes a [`Diagram`] as brModelo 3 XML.
//!
//! [`to_xml`] emits a `<DIAGRAMA>` document the legacy app can open and [`crate::open_xml`] can read back. The legacy loader reads integers with `Integer.valueOf` and fails on some missing nodes, so every element is written with the full property set the Java writer produces, using integral coordinates. `writer` holds the escaping and indentation helpers, `line` writes connections with their cardinality labels, and `table` writes logical tables and constraints.
//!
//! Two structures differ between the formats. An associative entity here is one element but two in XML, so a hidden relationship id is allocated for it and line ends that should attach to it are redirected. Cardinality labels are not top-level elements in XML; they are written inside the line they belong to.
//!
//! The legacy loader reads ints with Integer.valueOf and NPEs on some missing nodes, so every
//! element is written with the full property set the Java writer produces, with integral coordinates.

use std::collections::{HashMap, HashSet};

use cardinal_core::*;

use line::line_el;
use table::table_el;
use writer::{color, int, W};

mod line;
mod table;
#[cfg(test)]
mod tests;
mod writer;

// Line vertices are stored as the top-left of a 6 px handle.
const HANDLE_HALF: f32 = 3.0;

const NESTED_TEXTS: &[&str] = &["FluxTexto", "TextoAtividade", "LivreTextoApenso"];

struct Ctx<'a> {
    d: &'a Diagram,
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

fn shape_content(w: &mut W, e: &Element, bounds: bool, dictionary: bool) {
    if bounds {
        w.rect("Bounds", e.bounds);
    }
    w.val("DisablePainted", false);
    w.text("Texto", &e.text);
    w.text("Observacao", &e.notes);
    if dictionary {
        w.text("Dicionario", &e.dictionary);
    }
    w.font(e);
    if let Some(c) = e.style.text_color {
        w.val("ForeColor", color(c));
    }
    w.val("Ancorado", false);
}

fn text_el(w: &mut W, e: &Element) {
    w.open("Texto", &[("ID", e.id.0.to_string())]);
    shape_content(w, e, true, true);
    if let Some(p) = e.parent {
        w.empty("Tag", &[("LinhaMestre", p.0.to_string())]);
    }
    w.text(
        "Titulo",
        e.extra
            .get(cardinal_core::extra::TITLE)
            .map(String::as_str)
            .unwrap_or(""),
    );
    w.val(
        "PaintTitulo",
        e.extra
            .get(cardinal_core::extra::TITLE)
            .is_some_and(|t| !t.is_empty()),
    );
    w.val("Alinhamento", 0);
    w.val("CentrarVertical", false);
    w.val(
        "Tipo",
        e.extra
            .get(cardinal_core::extra::TEXT_KIND)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(1),
    );
    w.val(
        "BackColor",
        color(e.style.fill.unwrap_or(Color(255, 255, 204, 255))),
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

fn element(w: &mut W, cx: &mut Ctx, e: &Element) {
    let d = cx.d;
    let id = e.id.0.to_string();
    match &e.kind {
        ElementKind::Entity => {
            w.open("Entidade", &[("ID", id)]);
            shape_content(w, e, true, true);
            w.val(
                "AtributosOcultos",
                e.extra
                    .get(cardinal_core::extra::HIDDEN_ATTRIBUTES)
                    .cloned()
                    .unwrap_or_default(),
            );
            w.close("Entidade");
        }
        ElementKind::AssociativeEntity => {
            w.open("EntidadeAssociativa", &[("ID", id)]);
            shape_content(w, e, true, true);
            w.val(
                "AtributosOcultos",
                e.extra
                    .get(cardinal_core::extra::HIDDEN_ATTRIBUTES)
                    .cloned()
                    .unwrap_or_default(),
            );
            let inner = cx.inner[&e.id];
            w.open("Relacionamento", &[("ID", inner.to_string())]);
            w.val("DisablePainted", false);
            w.text(
                "Texto",
                e.extra
                    .get(cardinal_core::extra::RELATIONSHIP)
                    .map(String::as_str)
                    .unwrap_or(""),
            );
            w.text("Observacao", "");
            w.text("Dicionario", "");
            w.font(e);
            w.val("Ancorado", false);
            w.close("Relacionamento");
            w.close("EntidadeAssociativa");
        }
        ElementKind::Relationship => {
            w.open("Relacionamento", &[("ID", id)]);
            shape_content(w, e, true, true);
            w.close("Relacionamento");
        }
        ElementKind::Attribute(a) => {
            w.open("Atributo", &[("ID", id)]);
            shape_content(w, e, true, true);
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
            let tag = if matches!(e.kind, ElementKind::Union(_)) {
                "Uniao"
            } else {
                "Especializacao"
            };
            w.open(tag, &[("ID", id)]);
            shape_content(w, e, true, true);
            w.val("Direcao", s.direction.min(3));
            let g = s
                .general
                .filter(|g| d.get(*g).is_some())
                .map(|g| g.0 as i64)
                .unwrap_or(-1);
            w.empty("Ocupado01", &[("ID", g.to_string())]);
            w.empty("Ocupado02", &[("ID", "-1".into())]);
            w.empty("Ocupado03", &[("ID", "-1".into())]);
            w.val("Parcial", !s.total);
            w.close(tag);
        }
        ElementKind::Table(t) => table_el(w, d, e, t),
        ElementKind::Line(l) => line_el(w, cx, e, l),
        ElementKind::Text => {
            let nested = e
                .parent
                .is_some_and(|p| d.get(p).is_some_and(|x| x.line().is_some()))
                && e.extra
                    .get("legacy_class")
                    .is_some_and(|c| NESTED_TEXTS.contains(&c.as_str()));
            if !nested {
                text_el(w, e);
            }
        }
        ElementKind::Legend { items } => {
            w.open("Legenda", &[("ID", id)]);
            shape_content(w, e, true, true);
            w.text("Diagrama", d.kind.label());
            w.val("Tipo", 0);
            w.open("Itens", &[]);
            for it in items {
                w.empty(
                    "ItemLegenda",
                    &[
                        ("Cor", color(it.color.unwrap_or(Color::BLACK))),
                        ("Tag", "0".into()),
                        ("Texto", it.text.clone()),
                    ],
                );
            }
            w.close("Itens");
            w.close("Legenda");
        }
        ElementKind::Shape { shape } => {
            let class = cardinal_core::shapes::legacy_class(shape);
            let tag: String = class
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            if tag.is_empty() {
                return;
            }
            w.open(&tag, &[("ID", id)]);
            shape_content(w, e, true, true);
            w.close(&tag);
        }
        // The legacy format has no groups; their members are written on their own.
        ElementKind::Cardinality(_) | ElementKind::Group => {}
    }
}

fn hex_id(s: &str) -> String {
    // Deterministic stand-in for the legacy random UniversalUnicID, which the old app regenerates on load.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let x = format!("{h:016X}");
    format!(
        "{}-{}-{}-{}-{}-{}-{}",
        &x[0..4],
        &x[4..6],
        &x[6..10],
        &x[10..12],
        &x[12..14],
        &x[14..16],
        &x[0..2]
    )
}

/// Serializes `d` to XML text. Duplicate element ids are written once, and shapes without a legacy class are skipped.
pub fn to_xml(d: &Diagram) -> String {
    let mut cx = Ctx {
        d,
        next: d.elements.iter().map(|e| e.id.0).max().unwrap_or(0) + 1,
        inner: HashMap::new(),
    };
    for e in d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::AssociativeEntity))
    {
        let id = cx.fresh();
        cx.inner.insert(e.id, id);
    }
    let info = cx.fresh();
    let mut w = W {
        s: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>"),
        depth: 0,
    };
    w.s.push_str(&format!(
        "<DIAGRAMA ID=\"{info}\" TIPO=\"{}\" UniversalUnicID=\"{}\">",
        d.kind.legacy_name(),
        hex_id(&d.name)
    ));
    w.depth = 1;
    w.open("InfoDiagrama", &[("ID", info.to_string())]);
    w.val("Versao", "3.3.1");
    w.text("Autores", &d.author);
    w.text("Observacao", &d.notes);
    let ext = layout::extent(d).unwrap_or_default();
    w.val("Width", int(ext.right().max(800.0) + 40.0));
    w.val("Height", int(ext.bottom().max(600.0) + 40.0));
    w.val("Alinhamento_v", 50);
    w.val("Alinhamento_h", 60);
    w.val("Zoom", 100);
    // Lines take this font when the old app creates them (their own XML has none).
    let f = Font::default();
    w.empty(
        "Fonte",
        &[
            ("Estilo", f.legacy_style().to_string()),
            ("Nome", f.family.clone()),
            ("Tamanho", int(f.size).to_string()),
        ],
    );
    w.empty("Localizacao", &[("Left", "0".into()), ("Top", "0".into())]);
    w.val("Realce", false);
    if d.kind == DiagramKind::Logical {
        w.val(
            "SeparatorSQL",
            d.extra
                .get(cardinal_core::extra::STATEMENT_SEPARATOR)
                .cloned()
                .unwrap_or_else(|| ";".into()),
        );
        w.val(
            "Prefixo",
            d.extra
                .get(cardinal_core::extra::SCHEMA_PREFIX)
                .cloned()
                .unwrap_or_default(),
        );
    }
    w.close("InfoDiagrama");
    let mut seen = HashSet::new();
    for e in &d.elements {
        if seen.insert(e.id) {
            element(&mut w, &mut cx, e);
        }
    }
    w.depth = 0;
    w.s.push_str("\n</DIAGRAMA>\n");
    w.s
}
