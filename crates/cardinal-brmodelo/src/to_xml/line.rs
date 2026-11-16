//! XML for connections and their cardinality labels.
//!
//! [`line_el`] picks the brModelo class from the diagram kind, remaps line ends through [`end_id`] and writes the vertices. In logical diagrams the loader needs exactly two cardinality labels in a fixed order (end A, then end B), so missing ones are synthesized; conceptual lines carry at most one.

use cardinal_core::*;

use super::writer::{int, W};
use super::{shape_content, Ctx, HANDLE_HALF, NESTED_TEXTS};

/// Writes one cardinality label element with the brModelo tag for the diagram kind.
pub(super) fn card_el(
    xml: &mut W,
    element: &Element,
    card_label: &CardLabel,
    logical: bool,
    id: u32,
) {
    let tag = if logical {
        "LogicoCardinalidade"
    } else {
        "Cardinalidade"
    };
    xml.open(tag, &[("ID", id.to_string())]);
    let mut bounds = element.bounds;
    if bounds.w <= 0.0 || bounds.h <= 0.0 {
        bounds = Rect::new(bounds.x, bounds.y, 35.0, 15.0);
    }
    xml.rect("Bounds", bounds);
    xml.val("DisablePainted", false);
    xml.text("Texto", &element.text);
    xml.text("Observacao", &element.notes);
    xml.text("Dicionario", &element.dictionary);
    xml.element_font(element);
    if let Some(col) = element.style.text_color {
        xml.val("ForeColor", col.to_brmodelo());
    }
    xml.val("Ancorado", false);
    xml.val("TamanhoAutmatico", true);
    xml.val(
        "Card",
        cardinal_core::convert::card_ordinal(card_label.card),
    );
    xml.val("MovimentacaoManual", card_label.manual);
    xml.val("Papel", &card_label.role);
    if logical {
        xml.element_font(element);
    }
    xml.close(tag);
}

/// True when `id` names an entity or an associative entity that exists in `diagram`.
pub(super) fn is_entity(diagram: &Diagram, id: Option<ElementId>) -> bool {
    id.and_then(|i| diagram.get(i))
        .is_some_and(|e| e.kind.is_entity())
}

/// brModelo id for the `this` end of a line, or -1 when detached or dangling.
///
/// A line to an associative entity attaches to its hidden relationship when the other end is an entity. Between two associative entities the `b` end is the one redirected.
pub(super) fn end_id(
    cx: &Ctx,
    line: &Line,
    this: Option<ElementId>,
    other: Option<ElementId>,
) -> i64 {
    let Some(id) = this else { return -1 };
    if cx.diagram.get(id).is_none() {
        return -1;
    }
    if let Some(&inner) = cx.inner.get(&id) {
        let other_is_entity = is_entity(cx.diagram, other);
        // EA <-> EA: the `b` end is the associative one (as the DSL builds it).
        let both_assoc = other.is_some_and(|o| cx.inner.contains_key(&o));
        if other_is_entity && (!both_assoc || this == line.line_end.element) {
            return inner as i64;
        }
    }
    id.0 as i64
}

/// Writes a line element, including its vertices (as handle top-left corners), cardinality labels and attached text.
pub(super) fn line_el(xml: &mut W, cx: &mut Ctx, element: &Element, line: &Line) {
    let diagram = cx.diagram;
    let logical = diagram.kind == DiagramKind::Logical;
    let tag = match element.extra.get(crate::BRMODELO_CLASS).map(String::as_str) {
        Some(class)
            if !matches!(class, "Ligacao" | "LogicoLinha")
                && diagram.kind != DiagramKind::Conceptual
                && diagram.kind != DiagramKind::Logical =>
        {
            class.to_string()
        }
        _ => match diagram.kind {
            DiagramKind::Logical => "LogicoLinha",
            DiagramKind::Conceptual => "Ligacao",
            _ => "LivreLigacaoSimples",
        }
        .to_string(),
    };
    xml.open(&tag, &[("ID", element.id.0.to_string())]);
    let bound_text = diagram
        .elements
        .iter()
        .find(|t| {
            matches!(t.kind, ElementKind::Text)
                && t.parent == Some(element.id)
                && !t
                    .extra
                    .get(crate::BRMODELO_CLASS)
                    .is_some_and(|c| NESTED_TEXTS.contains(&c.as_str()))
        })
        .map(|t| t.id.0 as i64)
        .unwrap_or(-1);
    xml.empty("Tag", &[("LinhaMestre", bound_text.to_string())]);
    xml.val("DisablePainted", false);
    xml.val("Dashed", line.dashed);
    xml.val("Ancorado", false);
    xml.val("TemSetaPontaA", line.a.arrow);
    xml.val("TemSetaPontaB", line.line_end.arrow);
    xml.val("SetaAberta", line.open_arrow);
    xml.val("SetaLargura", 10);
    xml.val("Inteligente", line.smart);
    if logical {
        xml.val("SetaAutomatica", true);
    }
    if let Some(color) = element.style.text_color.or(element.style.border) {
        xml.val("ForeColor", color.to_brmodelo());
    }
    xml.val("Largura", int(line.width).max(1));
    xml.empty(
        "Ligacoes",
        &[
            (
                "PontaA",
                end_id(cx, line, line.a.element, line.line_end.element).to_string(),
            ),
            (
                "PontaB",
                end_id(cx, line, line.line_end.element, line.a.element).to_string(),
            ),
        ],
    );
    let mut pts = line.points.clone();
    if pts.len() < 2 {
        let start = line
            .a
            .element
            .and_then(|x| diagram.get(x))
            .map(layout::anchor)
            .unwrap_or_default();
        let point = line
            .line_end
            .element
            .and_then(|x| diagram.get(x))
            .map(layout::anchor)
            .unwrap_or_default();
        pts = vec![start, point];
    }
    xml.open("Pontos", &[]);
    for point in &pts {
        xml.empty(
            "Ponto",
            &[
                ("Left", int(point.x - HANDLE_HALF).to_string()),
                ("Top", int(point.y - HANDLE_HALF).to_string()),
            ],
        );
    }
    xml.close("Pontos");
    let cards: Vec<(&Element, &CardLabel)> = diagram
        .elements
        .iter()
        .filter_map(|c| match &c.kind {
            ElementKind::Cardinality(cl) if cl.line == Some(element.id) => Some((c, cl)),
            _ => None,
        })
        .collect();
    if logical {
        // Positional: first = end A, second = end B; the loader needs both.
        for at_b in [false, true] {
            match cards.iter().find(|(_, c)| c.at_b == at_b) {
                Some((ce, label)) => card_el(xml, ce, label, true, ce.id.0),
                None => {
                    let id = cx.fresh();
                    let ph = Element::new(
                        ElementId(id),
                        ElementKind::Cardinality(CardLabel::default()),
                        Rect::new(0.0, 0.0, 35.0, 15.0),
                        "",
                    );
                    let card_label = CardLabel {
                        card: if at_b { Card::ZeroMany } else { Card::OneOne },
                        at_b,
                        ..Default::default()
                    };
                    card_el(xml, &ph, &card_label, true, id);
                }
            }
        }
    }
    if diagram.kind == DiagramKind::Conceptual {
        if let Some((ce, card_label)) = cards.first() {
            card_el(xml, ce, card_label, false, ce.id.0);
        }
    }
    for text_element in diagram
        .elements
        .iter()
        .filter(|t| matches!(t.kind, ElementKind::Text) && t.parent == Some(element.id))
    {
        if let Some(text) = text_element
            .extra
            .get(crate::BRMODELO_CLASS)
            .filter(|c| NESTED_TEXTS.contains(&c.as_str()))
        {
            xml.open(text, &[("ID", text_element.id.0.to_string())]);
            shape_content(xml, text_element, true, false);
            xml.val("Alinhamento", 0);
            xml.val("CentrarVertical", true);
            xml.val(
                "Tipo",
                text_element
                    .extra
                    .get(cardinal_core::extra::TEXT_KIND)
                    .cloned()
                    .unwrap_or_else(|| "0".into()),
            );
            xml.val("Autosize", true);
            xml.val("MovimentacaoManual", false);
            xml.close(text);
        }
    }
    xml.close(&tag);
}
