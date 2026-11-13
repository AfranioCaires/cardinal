use cardinal_core::shapes::Glyph;
use cardinal_core::{extra, DiagramKind, Element, ElementId, ElementKind};

use super::format_bar::ColorPop;
use crate::panels::service::service_shape;
use crate::render::services;
use crate::workspace::Workspace;

/// What the quick actions offer for a selection: only what every selected element takes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Offer {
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

    /// What `e` takes, in a diagram of kind `kind`.
    ///
    /// Lines take a color and their pen; images a border and their corners; a bare service icon only its service,
    /// since it is drawn in the service's own colors; text, cardinalities, legends and groups nothing of their own;
    /// every other element fill, border and looks.
    pub fn of(e: &Element, kind: DiagramKind) -> Self {
        let service = service_shape(e)
            .filter(|_| kind == DiagramKind::SystemDesign || services::bound(e).is_some())
            .map(|_| e.id);
        let bare = matches!(&e.kind, ElementKind::Shape { shape }
            if cardinal_core::shapes::glyph(shape) == Glyph::Service);
        if e.picture.is_some() {
            let round = e.extra.get(extra::EDGES).is_some_and(|v| v == "round");
            return Self {
                border: true,
                corners: Some(round),
                ..Self::default()
            };
        }
        if bare {
            return Self {
                service,
                ..Self::default()
            };
        }
        match &e.kind {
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

    /// What both `self` and `o` take.
    fn and(self, o: Self) -> Self {
        Self {
            fill: self.fill && o.fill,
            border: self.border && o.border,
            looks: self.looks && o.looks,
            line: self.line && o.line,
            corners: self.corners.zip(o.corners).map(|(a, b)| a && b),
            service: None,
        }
    }
}

impl Workspace {
    /// Opens the quick actions bar on its first list: the fill, else the border or line color.
    pub(crate) fn open_quick_actions(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(o) = self.quick_offer() else { return };
        let first = [(o.fill, ColorPop::Fill), (o.border, ColorPop::Border)]
            .into_iter()
            .find(|(on, _)| *on)
            .map(|(_, pop)| pop);
        self.format_pop = first;
        cx.notify();
    }

    /// What the quick actions offer for the current selection, or `None` when nothing is selected.
    pub(crate) fn quick_offer(&self) -> Option<Offer> {
        let doc = self.doc()?;
        let kind = doc.diagram.kind;
        let mut all = doc
            .selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .map(|e| Offer::of(e, kind));
        let first = all.next()?;
        Some(all.fold(first, Offer::and))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{edit, shapes, Diagram, Point};

    #[test]
    fn each_element_is_offered_what_it_takes() {
        let mut d = Diagram::new(DiagramKind::SystemDesign, "d");
        let at = Point::new(0.0, 0.0);
        let bucket = edit::create_shape(&mut d, shapes::def("sys_bucket").unwrap(), at);
        let icon = edit::create_shape(&mut d, shapes::def("sys_icon").unwrap(), at);
        let pic = cardinal_core::Picture::from_bytes("image/png", b"\x89PNG\r\n\x1a\nabc");
        let image = edit::create_picture(&mut d, pic, at, (40.0, 40.0));
        let of = |id| Offer::of(d.get(id).unwrap(), d.kind);
        let b = of(bucket);
        assert!(b.fill && b.border && b.looks && !b.line);
        assert_eq!(b.service, Some(bucket));
        let i = of(icon);
        assert!(!i.fill && !i.border && i.service == Some(icon));
        let p = of(image);
        assert!(p.border && !p.fill && !p.looks && p.corners == Some(false));
        let both = b.and(p);
        assert!(both.border && !both.fill && both.corners.is_none() && both.service.is_none());
    }
}
