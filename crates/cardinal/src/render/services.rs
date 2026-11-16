use std::borrow::Cow;

use resvg::{tiny_skia, usvg};

/// One icon of the bundled service icon packs, listed in `assets/icons/manifest.json`.
#[derive(Debug)]
pub struct ServiceIcon {
    /// `set/name`, such as `aws/ec2`; what elements store to show the icon.
    pub id: &'static str,
    /// `aws`, `azure`, `gcp` or `brands`.
    pub set: &'static str,
    /// The product name, such as `Amazon EC2`.
    pub label: &'static str,
    /// What the service does, such as `database` or `messaging`.
    pub category: &'static str,
    /// The brand color a monochrome glyph is filled with, as `#rrggbb`; `None` for icons drawn in their own colors.
    pub color: Option<&'static str>,
    /// The SVG file as shipped upstream.
    pub svg: &'static [u8],
}

/// Every bundled icon, in manifest order: grouped by set, then by category.
pub const ICONS: &[ServiceIcon] = include!(concat!(env!("OUT_DIR"), "/service_icons.rs"));

/// The icon stored as `id`, if it is bundled.
pub fn find(id: &str) -> Option<&'static ServiceIcon> {
    ICONS.iter().find(|i| i.id == id)
}

/// The service `element` is bound to: the icon it shows, when bundled.
pub fn bound(element: &cardinal_core::Element) -> Option<&'static ServiceIcon> {
    element
        .extra
        .get(cardinal_core::extra::ICON)
        .and_then(|id| find(id))
}

impl ServiceIcon {
    /// The shape that shows this service: the shape playing its part when `as_card`, else the bare icon.
    pub fn shape(&self, as_card: bool) -> &'static str {
        if as_card {
            self.role()
        } else {
            cardinal_core::shapes::ICON_SHAPE
        }
    }

    /// The system design shape that plays the part of this service, such as the bucket for object storage; the bare
    /// icon when no shape does.
    pub fn role(&self) -> &'static str {
        match self.category {
            "storage" => "sys_bucket",
            "database" => "sys_database",
            "cache" => "sys_cache",
            "messaging" => "sys_queue",
            "cdn" => "sys_cdn",
            "api" => "sys_gateway",
            "identity" | "security" => "sys_auth",
            "compute" | "containers" | "serverless" => "sys_service",
            "client" => "sys_client",
            _ => cardinal_core::shapes::ICON_SHAPE,
        }
    }

    /// The SVG text, with a monochrome glyph filled in its brand color.
    pub fn source(&self) -> Cow<'static, str> {
        let text = std::str::from_utf8(self.svg).unwrap_or_default();
        match self.color {
            Some(color) => {
                Cow::Owned(text.replacen("<svg ", &format!("<svg fill=\"{color}\" "), 1))
            }
            None => Cow::Borrowed(text),
        }
    }

    /// The icon drawn into a `w` by `h` pixel picture, fitted and centered, with premultiplied alpha.
    pub fn raster(&self, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
        let tree = usvg::Tree::from_str(&self.source(), &usvg::Options::default()).ok()?;
        let mut pix = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
        let size = tree.size();
        let k = (w as f32 / size.width()).min(h as f32 / size.height());
        let dx = (w as f32 - size.width() * k) / 2.0;
        let dy = (h as f32 - size.height() * k) / 2.0;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_row(k, 0.0, 0.0, k, dx, dy),
            &mut pix.as_mut(),
        );
        Some(pix)
    }
}

/// A copy of `diagram` whose service icons carry a draw.io style showing the icon itself, so draw.io draws them and
/// reading the file back restores them.
pub fn drawio_ready(diagram: &cardinal_core::Diagram) -> cardinal_core::Diagram {
    use base64::Engine as _;
    let mut out = diagram.clone();
    for element in &mut out.elements {
        let bare = matches!(&element.kind, cardinal_core::ElementKind::Shape { shape } if shape == cardinal_core::shapes::ICON_SHAPE);
        let Some(icon) = bound(element).filter(|_| bare) else {
            continue;
        };
        let data = base64::engine::general_purpose::STANDARD.encode(icon.source().as_bytes());
        let style = format!(
            "shape=image;verticalLabelPosition=bottom;verticalAlign=top;aspect=fixed;imageAspect=0;html=1;\
             {}={};{}={};image=data:image/svg+xml,{data};",
            cardinal_core::codec::SHAPE_KEY,
            cardinal_core::shapes::ICON_SHAPE,
            cardinal_drawio::keys::ICON,
            icon.id
        );
        element
            .extra
            .insert(cardinal_drawio::keys::STYLE.into(), style);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_and_ids_are_unique() {
        let mut ids = std::collections::HashSet::new();
        for icon in ICONS {
            assert!(ids.insert(icon.id), "{} is listed twice", icon.id);
            let pix = icon
                .raster(32, 32)
                .unwrap_or_else(|| panic!("{} does not parse", icon.id));
            assert!(
                pix.pixels().iter().any(|p| p.alpha() > 0),
                "{} draws nothing",
                icon.id
            );
        }
        assert!(ICONS.len() > 250);
    }

    #[test]
    fn icons_survive_a_draw_io_round_trip_and_carry_their_picture() {
        use cardinal_core::{edit, extra, shapes, Diagram, DiagramKind, Point};
        let mut diagram = Diagram::new(DiagramKind::SystemDesign, "icons");
        let def = shapes::def(cardinal_core::shapes::ICON_SHAPE).unwrap();
        let id = edit::create_shape(&mut diagram, def, Point::new(100.0, 100.0));
        diagram
            .get_mut(id)
            .unwrap()
            .extra
            .insert(extra::ICON.into(), "aws/ec2".into());
        let xml = cardinal_drawio::write(&[("icons", &drawio_ready(&diagram))]);
        assert!(xml.contains("image=data:image/svg+xml,"));
        let back = cardinal_drawio::read(&xml).unwrap();
        let element = &back[0].diagram.elements[0];
        assert!(
            matches!(&element.kind, cardinal_core::ElementKind::Shape { shape } if shape == cardinal_core::shapes::ICON_SHAPE)
        );
        assert_eq!(
            element.extra.get(extra::ICON).map(String::as_str),
            Some("aws/ec2")
        );
    }

    #[test]
    fn a_bound_shape_keeps_its_shape_and_service_through_draw_io() {
        use cardinal_core::{edit, extra, shapes, Diagram, DiagramKind, Point};
        let mut diagram = Diagram::new(DiagramKind::SystemDesign, "bound");
        let id = edit::create_shape(
            &mut diagram,
            shapes::def("sys_bucket").unwrap(),
            Point::new(0.0, 0.0),
        );
        diagram
            .get_mut(id)
            .unwrap()
            .extra
            .insert(extra::ICON.into(), "aws/s3".into());
        let xml = cardinal_drawio::write(&[("bound", &drawio_ready(&diagram))]);
        let back = cardinal_drawio::read(&xml).unwrap();
        let element = &back[0].diagram.elements[0];
        assert!(
            matches!(&element.kind, cardinal_core::ElementKind::Shape { shape } if shape == "sys_bucket")
        );
        assert_eq!(bound(element).map(|i| i.id), Some("aws/s3"));
    }
}
