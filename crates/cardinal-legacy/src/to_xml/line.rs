//! XML for connections and their cardinality labels.
//!
//! [`line_el`] picks the legacy class from the diagram kind, remaps line ends through [`end_id`] and writes the vertices. In logical diagrams the loader needs exactly two cardinality labels in a fixed order (end A, then end B), so missing ones are synthesized; conceptual lines carry at most one.

use cardinal_core::*;

use super::writer::{color, int, W};
use super::{shape_content, Ctx, HANDLE_HALF, NESTED_TEXTS};

/// Writes one cardinality label element with the legacy tag for the diagram kind.
pub(super) fn card_el(w: &mut W, e: &Element, c: &CardLabel, logical: bool, id: u32) {
    let tag = if logical {
        "LogicoCardinalidade"
    } else {
        "Cardinalidade"
    };
    w.open(tag, &[("ID", id.to_string())]);
    let mut b = e.bounds;
    if b.w <= 0.0 || b.h <= 0.0 {
        b = Rect::new(b.x, b.y, 35.0, 15.0);
    }
    w.rect("Bounds", b);
    w.val("DisablePainted", false);
    w.text("Texto", &e.text);
    w.text("Observacao", &e.notes);
    w.text("Dicionario", &e.dictionary);
    w.font(e);
    if let Some(col) = e.style.text_color {
        w.val("ForeColor", color(col));
    }
    w.val("Ancorado", false);
    w.val("TamanhoAutmatico", true);
    w.val("Card", cardinal_core::convert::card_ordinal(c.card));
    w.val("MovimentacaoManual", c.manual);
    w.val("Papel", &c.role);
    if logical {
        w.font(e);
    }
    w.close(tag);
}

/// True when `id` names an entity or an associative entity that exists in `d`.
pub(super) fn is_entity(d: &Diagram, id: Option<ElementId>) -> bool {
    id.and_then(|i| d.get(i))
        .is_some_and(|e| matches!(e.kind, ElementKind::Entity | ElementKind::AssociativeEntity))
}

/// Legacy id for the `this` end of a line, or -1 when detached or dangling.
///
/// A line to an associative entity attaches to its hidden relationship when the other end is an entity. Between two associative entities the `b` end is the one redirected.
pub(super) fn end_id(cx: &Ctx, l: &Line, this: Option<ElementId>, other: Option<ElementId>) -> i64 {
    let Some(id) = this else { return -1 };
    if cx.d.get(id).is_none() {
        return -1;
    }
    if let Some(&inner) = cx.inner.get(&id) {
        let other_is_entity = is_entity(cx.d, other);
        // EA <-> EA: the `b` end is the associative one (as the DSL builds it).
        let both_assoc = other.is_some_and(|o| cx.inner.contains_key(&o));
        if other_is_entity && (!both_assoc || this == l.b.element) {
            return inner as i64;
        }
    }
    id.0 as i64
}

/// Writes a line element, including its vertices (as handle top-left corners), cardinality labels and attached text.
pub(super) fn line_el(w: &mut W, cx: &mut Ctx, e: &Element, l: &Line) {
    let d = cx.d;
    let logical = d.kind == DiagramKind::Logical;
    let tag = match e.extra.get("legacy_class").map(String::as_str) {
        Some(c)
            if !matches!(c, "Ligacao" | "LogicoLinha")
                && d.kind != DiagramKind::Conceptual
                && d.kind != DiagramKind::Logical =>
        {
            c.to_string()
        }
        _ => match d.kind {
            DiagramKind::Logical => "LogicoLinha",
            DiagramKind::Conceptual => "Ligacao",
            _ => "LivreLigacaoSimples",
        }
        .to_string(),
    };
    w.open(&tag, &[("ID", e.id.0.to_string())]);
    let bound_text = d
        .elements
        .iter()
        .find(|t| {
            matches!(t.kind, ElementKind::Text)
                && t.parent == Some(e.id)
                && !t
                    .extra
                    .get("legacy_class")
                    .is_some_and(|c| NESTED_TEXTS.contains(&c.as_str()))
        })
        .map(|t| t.id.0 as i64)
        .unwrap_or(-1);
    w.empty("Tag", &[("LinhaMestre", bound_text.to_string())]);
    w.val("DisablePainted", false);
    w.val("Dashed", l.dashed);
    w.val("Ancorado", false);
    w.val("TemSetaPontaA", l.a.arrow);
    w.val("TemSetaPontaB", l.b.arrow);
    w.val("SetaAberta", l.open_arrow);
    w.val("SetaLargura", 10);
    w.val("Inteligente", l.smart);
    if logical {
        w.val("SetaAutomatica", true);
    }
    if let Some(c) = e.style.text_color.or(e.style.border) {
        w.val("ForeColor", color(c));
    }
    w.val("Largura", int(l.width).max(1));
    w.empty(
        "Ligacoes",
        &[
            (
                "PontaA",
                end_id(cx, l, l.a.element, l.b.element).to_string(),
            ),
            (
                "PontaB",
                end_id(cx, l, l.b.element, l.a.element).to_string(),
            ),
        ],
    );
    let mut pts = l.points.clone();
    if pts.len() < 2 {
        let a =
            l.a.element
                .and_then(|x| d.get(x))
                .map(layout::anchor)
                .unwrap_or_default();
        let b =
            l.b.element
                .and_then(|x| d.get(x))
                .map(layout::anchor)
                .unwrap_or_default();
        pts = vec![a, b];
    }
    w.open("Pontos", &[]);
    for p in &pts {
        w.empty(
            "Ponto",
            &[
                ("Left", int(p.x - HANDLE_HALF).to_string()),
                ("Top", int(p.y - HANDLE_HALF).to_string()),
            ],
        );
    }
    w.close("Pontos");
    let cards: Vec<(&Element, &CardLabel)> = d
        .elements
        .iter()
        .filter_map(|c| match &c.kind {
            ElementKind::Cardinality(cl) if cl.line == Some(e.id) => Some((c, cl)),
            _ => None,
        })
        .collect();
    if logical {
        // Positional: first = end A, second = end B; the loader needs both.
        for at_b in [false, true] {
            match cards.iter().find(|(_, c)| c.at_b == at_b) {
                Some((ce, c)) => card_el(w, ce, c, true, ce.id.0),
                None => {
                    let id = cx.fresh();
                    let ph = Element::new(
                        ElementId(id),
                        ElementKind::Cardinality(CardLabel::default()),
                        Rect::new(0.0, 0.0, 35.0, 15.0),
                        "",
                    );
                    let c = CardLabel {
                        card: if at_b { Card::ZeroMany } else { Card::OneOne },
                        at_b,
                        ..Default::default()
                    };
                    card_el(w, &ph, &c, true, id);
                }
            }
        }
    }
    if d.kind == DiagramKind::Conceptual {
        if let Some((ce, c)) = cards.first() {
            card_el(w, ce, c, false, ce.id.0);
        }
    }
    for t in d
        .elements
        .iter()
        .filter(|t| matches!(t.kind, ElementKind::Text) && t.parent == Some(e.id))
    {
        if let Some(c) = t
            .extra
            .get("legacy_class")
            .filter(|c| NESTED_TEXTS.contains(&c.as_str()))
        {
            w.open(c, &[("ID", t.id.0.to_string())]);
            shape_content(w, t, true, false);
            w.val("Alinhamento", 0);
            w.val("CentrarVertical", true);
            w.val(
                "Tipo",
                t.extra
                    .get(cardinal_core::extra::TEXT_KIND)
                    .cloned()
                    .unwrap_or_else(|| "0".into()),
            );
            w.val("Autosize", true);
            w.val("MovimentacaoManual", false);
            w.close(c);
        }
    }
    w.close(&tag);
}
