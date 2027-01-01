pub(crate) use cardinal_editor::offer::Offer;

use super::format_bar::ColorPop;
use crate::panels::service::bindable_shape;
use crate::workspace::Workspace;

impl Workspace {
    /// Opens the quick actions bar on its first list: the fill, else the border or line color.
    pub(crate) fn open_quick_actions(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(offer) = self.quick_offer() else {
            return;
        };
        let first = [
            (offer.fill, ColorPop::Fill),
            (offer.border, ColorPop::Border),
        ]
        .into_iter()
        .find(|(on, _)| *on)
        .map(|(_, pop)| pop);
        self.format_pop = first;
        cx.notify();
    }

    /// What the quick actions offer for the current selection, or `None` when nothing is selected.
    pub(crate) fn quick_offer(&self) -> Option<Offer> {
        let doc = self.doc()?;
        Offer::of_all(&doc.diagram, &doc.selection, |element, kind| {
            bindable_shape(element, kind).is_some()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{edit, shapes, Diagram, DiagramKind, Point};

    #[test]
    fn each_element_is_offered_what_it_takes() {
        let mut diagram = Diagram::new(DiagramKind::SystemDesign, "d");
        let at = Point::new(0.0, 0.0);
        let bucket = edit::create_shape(&mut diagram, shapes::def("sys_bucket").unwrap(), at);
        let icon = edit::create_shape(
            &mut diagram,
            shapes::def(cardinal_core::shapes::ICON_SHAPE).unwrap(),
            at,
        );
        let pic = cardinal_core::Picture::from_bytes("image/png", b"\x89PNG\r\n\x1a\nabc");
        let image = edit::create_picture(&mut diagram, pic, at, (40.0, 40.0));
        let of = |id| {
            let element = diagram.get(id).unwrap();
            Offer::of(element, bindable_shape(element, diagram.kind).is_some())
        };
        let bucket_offer = of(bucket);
        assert!(
            bucket_offer.fill && bucket_offer.border && bucket_offer.looks && !bucket_offer.line
        );
        assert_eq!(bucket_offer.service, Some(bucket));
        let icon_offer = of(icon);
        assert!(!icon_offer.fill && !icon_offer.border && icon_offer.service == Some(icon));
        let offer = of(image);
        assert!(offer.border && !offer.fill && !offer.looks && offer.corners == Some(false));
        let both = bucket_offer.and(offer);
        assert!(both.border && !both.fill && both.corners.is_none() && both.service.is_none());
    }
}
