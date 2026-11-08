//! Cardinality notations and how a cardinality is written in each.
//!
//! The notation is a per-diagram setting stored in `Diagram::extra` under [`KEY`], not part of the element data, so the
//! same model can be shown in any notation that suits its kind. Diagrams written
//! in earlier versions used Portuguese keys and values (`notacao`, `pe_de_galinha`); they are still read, and rewritten in the
//! new spelling the next time the notation is set.

use cardinal_core::{Card, CardLabel, Diagram, DiagramKind};
use cardinal_i18n::tr;

/// Name of the `Diagram::extra` entry that holds the notation.
pub const KEY: &str = "notation";
const LEGACY_KEY: &str = "notacao";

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

    fn legacy_name(self) -> &'static str {
        match self {
            Notation::CrowsFoot => "pe_de_galinha",
            other => other.name(),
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

    /// The notation of `d`. Missing, unknown or unsuitable values (for example Chen on a logical diagram) give [`Notation::MinMax`].
    pub fn of(d: &Diagram) -> Notation {
        d.extra
            .get(KEY)
            .or_else(|| d.extra.get(LEGACY_KEY))
            .and_then(|v| {
                Notation::ALL
                    .into_iter()
                    .find(|n| n.name() == v || n.legacy_name() == v)
            })
            .filter(|n| n.fits(d.kind))
            .unwrap_or_default()
    }

    /// Stores this notation in `d`. `MinMax`, the default, is stored as the absence of the entry so untouched diagrams stay unchanged.
    pub fn set(self, d: &mut Diagram) {
        match self {
            Notation::MinMax => {
                d.extra.remove(LEGACY_KEY);
                d.extra.remove(KEY)
            }
            n => {
                d.extra.remove(LEGACY_KEY);
                d.extra.insert(KEY.into(), n.name().into())
            }
        };
    }
}

fn uml(c: Card) -> &'static str {
    match c {
        Card::ZeroOne => "0..1",
        Card::OneOne => "1",
        Card::ZeroMany => "0..*",
        Card::OneMany => "1..*",
    }
}

fn max(c: Card) -> &'static str {
    match c {
        Card::ZeroOne | Card::OneOne => "1",
        Card::ZeroMany | Card::OneMany => "N",
    }
}

/// The text to print next to a line end for cardinality `c` under notation `n`, followed by the role name when there is one.
///
/// Returns `None` when there is nothing to print, which is the case for crow's-foot without a role since its symbol carries the meaning.
pub fn card_text(c: &CardLabel, n: Notation) -> Option<String> {
    let role = c.role.trim();
    let base = match n {
        Notation::MinMax => c.card.label(),
        Notation::Chen => max(c.card),
        Notation::Uml => uml(c.card),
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
        let d = cardinal_legacy::open(
            include_bytes!("../../../cardinal-legacy/fixtures/rich.brM3"),
            "rich",
        )
        .expect("fixture")
        .diagram;
        let labels: Vec<(Card, String)> = d
            .elements
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Cardinality(c) => {
                    Some((c.card, card_text(c, Notation::Chen).unwrap()))
                }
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
        let mut d = Diagram::new(DiagramKind::Conceptual, "x");
        Notation::CrowsFoot.set(&mut d);
        assert_eq!(Notation::of(&d), Notation::MinMax);
        Notation::Chen.set(&mut d);
        assert_eq!(Notation::of(&d), Notation::Chen);
        Notation::MinMax.set(&mut d);
        assert!(d.extra.is_empty());
    }

    #[test]
    fn old_notation_key_still_loads() {
        let mut d = Diagram::new(DiagramKind::Conceptual, "x");
        d.extra.insert("notacao".into(), "chen".into());
        assert_eq!(Notation::of(&d), Notation::Chen);
        Notation::MinMax.set(&mut d);
        assert!(d.extra.is_empty());

        let mut logical = Diagram::new(DiagramKind::Logical, "y");
        logical
            .extra
            .insert("notacao".into(), "pe_de_galinha".into());
        assert_eq!(Notation::of(&logical), Notation::CrowsFoot);
    }
}
