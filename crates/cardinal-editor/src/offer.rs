//! What the quick actions (the format bar's style buttons and the canvas menu) offer a selection, and the colours they
//! offer it.

use cardinal_core::shapes::Glyph;
use cardinal_core::{extra, rgb, Color, DiagramKind, Element, ElementId, ElementKind};

/// Ready-made looks as fill, border and text, the same pairs draw.io offers.
pub const LOOKS: [(Color, Color, Color); 8] = [
    (rgb(0xdae8fc), rgb(0x6c8ebf), rgb(0x1a1a1a)),
    (rgb(0xd5e8d4), rgb(0x82b366), rgb(0x1a1a1a)),
    (rgb(0xffe6cc), rgb(0xd79b00), rgb(0x1a1a1a)),
    (rgb(0xfff2cc), rgb(0xd6b656), rgb(0x1a1a1a)),
    (rgb(0xf8cecc), rgb(0xb85450), rgb(0x1a1a1a)),
    (rgb(0xe1d5e7), rgb(0x9673a6), rgb(0x1a1a1a)),
    (rgb(0xf5f5f5), rgb(0x666666), rgb(0x333333)),
    (rgb(0x232f3e), rgb(0x232f3e), rgb(0xffffff)),
];

/// The fills offered after the theme's own: those of the looks.
pub const LOOK_FILLS: [Color; 8] = [
    LOOKS[0].0, LOOKS[1].0, LOOKS[2].0, LOOKS[3].0, LOOKS[4].0, LOOKS[5].0, LOOKS[6].0, LOOKS[7].0,
];

/// The border, line and text colours offered after the theme's own.
pub const INKS: [Color; 8] = [
    rgb(0x1a1a1a),
    rgb(0x6c8ebf),
    rgb(0x82b366),
    rgb(0xd79b00),
    rgb(0xb85450),
    rgb(0x9673a6),
    rgb(0x666666),
    rgb(0xffffff),
];

/// Text colours offered after the theme's own.
pub const TEXT_COLORS: [Color; 7] = [
    rgb(0x1a1a1a),
    rgb(0x6c8ebf),
    rgb(0x82b366),
    rgb(0xd79b00),
    rgb(0xb85450),
    rgb(0x9673a6),
    rgb(0x888888),
];

/// Highlighter colours.
pub const HIGHLIGHTS: [Color; 5] = [
    rgb(0xfff2a8),
    rgb(0xc9f2c7),
    rgb(0xcfe3ff),
    rgb(0xffd6d1),
    rgb(0xe8d9f5),
];

/// The line widths the line list offers.
pub const LINE_WIDTHS: [f32; 4] = [1.0, 1.5, 2.5, 4.0];

/// What the quick actions offer for a selection: only what every selected element takes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Offer {
    pub fill: bool,
    /// The border of shapes and images, or the color of lines.
    pub border: bool,
    /// The ready-made looks, which set fill and border together.
    pub looks: bool,
    /// Width, dash and arrows: every element is a line.
    pub line: bool,
    /// Whether the corners are round, when every element is an image.
    pub corners: Option<bool>,
    /// The one shape whose cloud service can be chosen.
    pub service: Option<ElementId>,
}

impl Offer {
    /// Whether there is anything to offer besides text formatting.
    pub fn any(&self) -> bool {
        self.fill
            || self.border
            || self.looks
            || self.line
            || self.corners.is_some()
            || self.service.is_some()
    }

    /// What `element` takes, where `service` says whether its cloud service can be chosen.
    ///
    /// Lines take a color and their pen; images a border and their corners; a bare service icon only its service,
    /// since it is drawn in the service's own colors; text, cardinalities, legends and groups nothing of their own;
    /// every other element fill, border and looks.
    pub fn of(element: &Element, service: bool) -> Self {
        let service = service.then_some(element.id);
        if element.picture.is_some() {
            return Self {
                border: true,
                corners: Some(extra::rounded(&element.extra)),
                ..Self::default()
            };
        }
        if element.glyph() == Some(Glyph::Service) {
            return Self {
                service,
                ..Self::default()
            };
        }
        match &element.kind {
            ElementKind::Line(_) => Self {
                border: true,
                line: true,
                ..Self::default()
            },
            ElementKind::Text
            | ElementKind::Cardinality(_)
            | ElementKind::Legend { .. }
            | ElementKind::Group => Self::default(),
            _ => Self {
                fill: true,
                border: true,
                looks: true,
                service,
                ..Self::default()
            },
        }
    }

    /// What both `self` and `offer` take.
    pub fn and(self, offer: Self) -> Self {
        Self {
            fill: self.fill && offer.fill,
            border: self.border && offer.border,
            looks: self.looks && offer.looks,
            line: self.line && offer.line,
            corners: self.corners.zip(offer.corners).map(|(a, b)| a && b),
            service: None,
        }
    }

    /// What every element of `ids` in `diagram` takes, or `None` when none of them is there; `service` tells which
    /// elements can have their service chosen in a diagram of the given kind.
    pub fn of_all(
        diagram: &cardinal_core::Diagram,
        ids: &[ElementId],
        service: impl Fn(&Element, DiagramKind) -> bool,
    ) -> Option<Self> {
        let mut all = ids
            .iter()
            .filter_map(|id| diagram.get(*id))
            .map(|e| Offer::of(e, service(e, diagram.kind)));
        let first = all.next()?;
        Some(all.fold(first, Offer::and))
    }
}

#[cfg(test)]
mod tests {
    use cardinal_core::{edit, Diagram, Point};

    use super::*;

    #[test]
    fn a_shape_and_a_line_share_only_the_border() {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "f");
        let process = cardinal_core::shapes::def("flow_process").unwrap();
        let from = edit::create_shape(&mut diagram, process, Point::new(0.0, 0.0));
        let to = edit::create_shape(&mut diagram, process, Point::new(300.0, 0.0));
        let line = edit::connect(&mut diagram, from, to).unwrap()[0];
        assert!(diagram.get(line).unwrap().line().is_some());
        let shape = Offer::of_all(&diagram, &[from], |_, _| false).unwrap();
        assert!(shape.fill && shape.border && shape.looks && !shape.line);
        let both = Offer::of_all(&diagram, &[from, line], |_, _| false).unwrap();
        assert!(both.border && !both.fill && !both.looks && !both.line);
        assert!(Offer::of_all(&diagram, &[], |_, _| false).is_none());
    }
}
