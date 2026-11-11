use crate::geom::{Color, Rect};
use crate::model::*;
use crate::shapes::{self, Glyph, Sticky};

/// The Event Storming sticky note `e` is, when it is one.
pub fn sticky_of(e: &Element) -> Option<Sticky> {
    match &e.kind {
        ElementKind::Shape { shape } => match shapes::glyph(shape) {
            Glyph::Sticky(k) => Some(k),
            _ => None,
        },
        _ => None,
    }
}

/// The paper color of sticky kind `k`, as the method assigns them: orange events, blue commands, yellow actors and
/// aggregates, lilac policies, green read models, pink external systems and magenta hotspots.
pub fn color(k: Sticky) -> Color {
    match k {
        Sticky::Event => Color(0xff, 0xa9, 0x4d, 255),
        Sticky::Command => Color(0x74, 0xc0, 0xfc, 255),
        Sticky::Actor => Color(0xff, 0xe0, 0x66, 255),
        Sticky::Aggregate => Color(0xff, 0xec, 0x99, 255),
        Sticky::Policy => Color(0xd0, 0xbf, 0xff, 255),
        Sticky::ReadModel => Color(0x8c, 0xe9, 0x9a, 255),
        Sticky::External => Color(0xfc, 0xc2, 0xd7, 255),
        Sticky::Hotspot => Color(0xf0, 0x65, 0x95, 255),
    }
}

/// The catalogue shape of sticky kind `k`.
pub fn shape_id(k: Sticky) -> &'static str {
    match k {
        Sticky::Event => "es_event",
        Sticky::Command => "es_command",
        Sticky::Actor => "es_actor",
        Sticky::Aggregate => "es_aggregate",
        Sticky::Policy => "es_policy",
        Sticky::ReadModel => "es_read_model",
        Sticky::External => "es_external",
        Sticky::Hotspot => "es_hotspot",
    }
}

/// Turns sticky note `e` into kind `k`, at that kind's size around the same center, keeping its text.
pub fn set_kind(e: &mut Element, k: Sticky) {
    let Some(def) = shapes::def(shape_id(k)) else {
        return;
    };
    let c = e.bounds.center();
    let (w, h) = def.size;
    e.kind = ElementKind::Shape {
        shape: def.id.into(),
    };
    e.bounds = Rect::new((c.x - w / 2.0).round(), (c.y - h / 2.0).round(), w, h);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::create_shape;
    use crate::geom::Point;

    #[test]
    fn every_sticky_has_its_own_shape_and_color_and_can_change_kind() {
        for k in Sticky::ALL {
            let def = shapes::def(shape_id(k)).unwrap();
            assert_eq!(def.glyph, Glyph::Sticky(k));
            assert_eq!(def.kind, DiagramKind::EventStorming);
        }
        let colors: std::collections::HashSet<_> = Sticky::ALL
            .into_iter()
            .map(|k| (color(k).0, color(k).1, color(k).2))
            .collect();
        assert_eq!(colors.len(), Sticky::ALL.len());

        let mut d = Diagram::new(DiagramKind::EventStorming, "t");
        let id = create_shape(
            &mut d,
            shapes::def("es_event").unwrap(),
            Point::new(100.0, 100.0),
        );
        d.get_mut(id).unwrap().text = "Order placed".into();
        set_kind(d.get_mut(id).unwrap(), Sticky::Aggregate);
        let e = d.get(id).unwrap();
        assert_eq!(sticky_of(e), Some(Sticky::Aggregate));
        assert_eq!(e.text, "Order placed");
        assert_eq!(e.bounds.center(), Point::new(100.0, 100.0));
    }
}
