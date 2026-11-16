//! Cardinality notations and how a cardinality is written in each.
//!
//! The notation is a per-diagram setting stored in `Diagram::extra` under [`KEY`], not part of the element data, so the
//! same model can be shown in any notation that suits its kind.

use cardinal_core::{Card, CardLabel, Diagram, DiagramKind};
use cardinal_i18n::tr;

/// Name of the `Diagram::extra` entry that holds the notation.
pub const KEY: &str = cardinal_core::extra::NOTATION;

/// How cardinalities and relationships are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notation {
    /// Heuser's `(min, max)` pair, such as `(0,n)`. Available for every diagram kind.
    #[default]
    MinMax,
    /// Only the maximum on each side, `1` or `N`, as in Chen's original notation. Conceptual diagrams only.
    Chen,
    /// Symbols on the line ends instead of text. Logical diagrams only.
    CrowsFoot,
    /// UML multiplicity such as `0..*` and `1..*`. Logical diagrams only.
    Uml,
}

impl Notation {
    const ALL: [Notation; 4] = [
        Notation::MinMax,
        Notation::Chen,
        Notation::CrowsFoot,
        Notation::Uml,
    ];

    /// Stable identifier stored in files; never translate or rename it.
    pub fn name(self) -> &'static str {
        match self {
            Notation::MinMax => "min_max",
            Notation::Chen => "chen",
            Notation::CrowsFoot => "crows_foot",
            Notation::Uml => "uml",
        }
    }

    /// Localized name for menus.
    pub fn label(self) -> &'static str {
        match self {
            Notation::MinMax => tr!("render.notation.min_max"),
            Notation::Chen => tr!("render.notation.chen"),
            Notation::CrowsFoot => tr!("render.notation.crows_foot"),
            Notation::Uml => tr!("render.notation.uml"),
        }
    }

    /// True when the notation can be used with diagrams of `kind`.
    pub fn fits(self, kind: DiagramKind) -> bool {
        match self {
            Notation::MinMax => true,
            Notation::Chen => kind == DiagramKind::Conceptual,
            Notation::CrowsFoot | Notation::Uml => kind == DiagramKind::Logical,
        }
    }

    /// The notations offered for `kind`, in menu order.
    pub fn for_kind(kind: DiagramKind) -> Vec<Notation> {
        Notation::ALL.into_iter().filter(|n| n.fits(kind)).collect()
    }

    /// The notation of `diagram`. Missing, unknown or unsuitable values (for example Chen on a logical diagram) give [`Notation::MinMax`].
    pub fn of(diagram: &Diagram) -> Notation {
        diagram
            .extra
            .get(KEY)
            .and_then(|v| Notation::ALL.into_iter().find(|n| n.name() == v))
            .filter(|n| n.fits(diagram.kind))
            .unwrap_or_default()
    }

    /// Stores this notation in `diagram`. `MinMax`, the default, is stored as the absence of the entry so untouched diagrams stay unchanged.
    pub fn set(self, diagram: &mut Diagram) {
        match self {
            Notation::MinMax => diagram.extra.remove(KEY),
            n => diagram.extra.insert(KEY.into(), n.name().into()),
        };
    }
}

fn uml(card: Card) -> &'static str {
    match card {
        Card::ZeroOne => "0..1",
        Card::OneOne => "1",
        Card::ZeroMany => "0..*",
        Card::OneMany => "1..*",
    }
}

fn max(card: Card) -> &'static str {
    match card {
        Card::ZeroOne | Card::OneOne => "1",
        Card::ZeroMany | Card::OneMany => "N",
    }
}

/// The text to print next to a line end for cardinality `card_label` under notation `notation`, followed by the role name when there is one.
///
/// Returns `None` when there is nothing to print, which is the case for crow's-foot without a role since its symbol carries the meaning.
pub fn card_text(card_label: &CardLabel, notation: Notation) -> Option<String> {
    let role = card_label.role.trim();
    let base = match notation {
        Notation::MinMax => card_label.card.label(),
        Notation::Chen => max(card_label.card),
        Notation::Uml => uml(card_label.card),
        Notation::CrowsFoot => "",
    };
    match (base, role) {
        ("", "") => None,
        ("", r) => Some(r.to_string()),
        (b, "") => Some(b.to_string()),
        (b, r) => Some(format!("{b} {r}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::ElementKind;

    #[test]
    fn chen_keeps_each_maximum_on_its_own_side() {
        let diagram = cardinal_brmodelo::open(
            include_bytes!("../../../cardinal-brmodelo/fixtures/rich.brM3"),
            "rich",
        )
        .expect("fixture")
        .diagram;
        let labels: Vec<(Card, String)> = diagram
            .elements
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Cardinality(cardinality) => Some((
                    cardinality.card,
                    card_text(cardinality, Notation::Chen).unwrap(),
                )),
                _ => None,
            })
            .collect();
        assert!(!labels.is_empty());
        for (card, text) in labels {
            let many = matches!(card, Card::ZeroMany | Card::OneMany);
            assert_eq!(text, if many { "N" } else { "1" });
        }
    }

    #[test]
    fn unknown_or_unfit_notation_falls_back() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "x");
        Notation::CrowsFoot.set(&mut diagram);
        assert_eq!(Notation::of(&diagram), Notation::MinMax);
        Notation::Chen.set(&mut diagram);
        assert_eq!(Notation::of(&diagram), Notation::Chen);
        Notation::MinMax.set(&mut diagram);
        assert!(diagram.extra.is_empty());
    }

    /// A diagram saved with the old Portuguese key and value.
    fn loaded(kind: DiagramKind, value: &str) -> Diagram {
        let mut json = serde_json::to_value(Diagram::new(kind, "x")).unwrap();
        json["extra"] = serde_json::json!({ KEY: value });
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn saved_notation_loads() {
        let mut diagram = loaded(DiagramKind::Conceptual, "chen");
        assert_eq!(Notation::of(&diagram), Notation::Chen);
        Notation::MinMax.set(&mut diagram);
        assert!(diagram.extra.is_empty());

        let logical = loaded(DiagramKind::Logical, "crows_foot");
        assert_eq!(Notation::of(&logical), Notation::CrowsFoot);
    }
}
