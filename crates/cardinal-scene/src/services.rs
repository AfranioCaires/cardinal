use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::Arc;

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

/// One of the open project's own icons ([`cardinal_core::project::CustomIcon`]), ready to draw.
#[derive(Debug)]
pub struct CustomPicture {
    /// `custom/<name>`.
    pub id: String,
    pub name: String,
    pub svg: String,
    /// A hash of `svg`, which tells pictures of icons that share a name across projects apart in caches.
    stamp: u64,
}

/// What an element can show as its service: a bundled icon or one of the open project's own.
#[derive(Clone, Debug)]
pub enum Icon {
    Bundled(&'static ServiceIcon),
    Custom(Arc<CustomPicture>),
}

/// What caches of drawn icons are keyed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconKey {
    Bundled(&'static str),
    Custom(u64),
}

impl From<&'static ServiceIcon> for Icon {
    fn from(icon: &'static ServiceIcon) -> Self {
        Icon::Bundled(icon)
    }
}

impl PartialEq for Icon {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Icon {
    /// What elements store in [`cardinal_core::extra::ICON`] to show it.
    pub fn id(&self) -> &str {
        match self {
            Icon::Bundled(icon) => icon.id,
            Icon::Custom(icon) => &icon.id,
        }
    }

    /// The product name of a bundled icon, the name the user gave one of the project's own.
    pub fn label(&self) -> &str {
        match self {
            Icon::Bundled(icon) => icon.label,
            Icon::Custom(icon) => &icon.name,
        }
    }

    /// See [`ServiceIcon::role`]; the project's own icons play no part, so they are shown bare.
    pub fn role(&self) -> &'static str {
        match self {
            Icon::Bundled(icon) => icon.role(),
            Icon::Custom(_) => cardinal_core::shapes::ICON_SHAPE,
        }
    }

    /// See [`ServiceIcon::shape`].
    pub fn shape(&self, as_card: bool) -> &'static str {
        match self {
            Icon::Bundled(icon) => icon.shape(as_card),
            Icon::Custom(_) => cardinal_core::shapes::ICON_SHAPE,
        }
    }

    pub fn key(&self) -> IconKey {
        match self {
            Icon::Bundled(icon) => IconKey::Bundled(icon.id),
            Icon::Custom(icon) => IconKey::Custom(icon.stamp),
        }
    }

    /// The SVG text it is drawn from.
    pub fn source(&self) -> Cow<'_, str> {
        match self {
            Icon::Bundled(icon) => icon.source(),
            Icon::Custom(icon) => Cow::Borrowed(&icon.svg),
        }
    }

    /// The icon drawn into a `w` by `h` pixel picture, fitted and centered, with premultiplied alpha.
    pub fn raster(&self, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
        raster(&self.source(), w, h)
    }
}

/// The open project's own icons, which every drawing of a diagram resolves `custom/<name>` ids against, and the
/// document and revision they were taken from. Diagrams are only drawn on the UI thread.
#[derive(Default)]
struct Custom {
    from: Option<(u64, u64)>,
    icons: Vec<Arc<CustomPicture>>,
}

thread_local! {
    static CUSTOM: RefCell<Custom> = RefCell::default();
}

/// Makes `icons`, the own icons of document `doc` at revision `rev`, the ones `custom/<name>` ids are drawn from.
/// Cheap when nothing changed since the last call.
pub fn use_project_icons(doc: u64, rev: u64, icons: &[cardinal_core::project::CustomIcon]) {
    CUSTOM.with_borrow_mut(|custom| {
        if custom.from == Some((doc, rev)) {
            return;
        }
        custom.from = Some((doc, rev));
        let same = custom.icons.len() == icons.len()
            && custom
                .icons
                .iter()
                .zip(icons)
                .all(|(held, icon)| held.name == icon.name && held.svg == icon.svg);
        if same {
            return;
        }
        custom.icons = icons
            .iter()
            .map(|icon| {
                use std::hash::{Hash as _, Hasher as _};
                let mut hasher = std::hash::DefaultHasher::new();
                icon.svg.hash(&mut hasher);
                Arc::new(CustomPicture {
                    id: cardinal_core::extra::custom_icon_id(&icon.name),
                    name: icon.name.clone(),
                    svg: icon.svg.clone(),
                    stamp: hasher.finish(),
                })
            })
            .collect();
    });
}

/// The open project's own icons, in the order they were added.
pub fn project_icons() -> Vec<Icon> {
    CUSTOM.with_borrow(|custom| custom.icons.iter().cloned().map(Icon::Custom).collect())
}

/// The icon stored as `id`: a bundled one, or one of the open project's own, found by name ignoring case.
pub fn resolve(id: &str) -> Option<Icon> {
    let Some(name) = cardinal_core::extra::custom_icon_name(id) else {
        return find(id).map(Icon::Bundled);
    };
    let name = name.to_lowercase();
    CUSTOM.with_borrow(|custom| {
        custom
            .icons
            .iter()
            .find(|icon| icon.name.to_lowercase() == name)
            .cloned()
            .map(Icon::Custom)
    })
}

/// The service `element` is bound to: the icon it shows, when bundled or one of the open project's own.
pub fn bound(element: &cardinal_core::Element) -> Option<Icon> {
    element
        .extra
        .get(cardinal_core::extra::ICON)
        .and_then(|id| resolve(id))
}

/// The name and SVG text of the icon file `file` holding `bytes`: the file's stem and its text, when that is an SVG
/// document Cardinal draws and no larger than [`cardinal_core::project::MAX_ICON_BYTES`].
pub fn read_custom_icon(
    file: &str,
    bytes: Vec<u8>,
) -> Result<(String, String), cardinal_core::project::IconProblem> {
    if bytes.len() > cardinal_core::project::MAX_ICON_BYTES {
        return Err(cardinal_core::project::IconProblem::TooLarge);
    }
    let svg = String::from_utf8(bytes).map_err(|_| cardinal_core::project::IconProblem::NotSvg)?;
    cardinal_core::project::check_icon(&svg)?;
    if !readable(&svg) {
        return Err(cardinal_core::project::IconProblem::NotSvg);
    }
    let name = std::path::Path::new(file)
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    Ok((name, svg))
}

/// Whether `svg` is an SVG document the renderer can draw.
pub fn readable(svg: &str) -> bool {
    usvg::Tree::from_str(svg, &usvg::Options::default()).is_ok()
}

/// `svg` drawn into a `w` by `h` pixel picture, fitted and centered, with premultiplied alpha.
fn raster(svg: &str, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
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
}

/// A copy of `diagram` for tools without cardinality labels (draw.io, Excalidraw): each label becomes a text where the
/// canvas prints it, with the text the canvas prints. A crow's-foot label without a role prints nothing and is left
/// out, so no empty box is written.
pub fn cards_as_text(diagram: &cardinal_core::Diagram) -> cardinal_core::Diagram {
    use cardinal_core::ElementKind;
    let notation = crate::notation::Notation::of(diagram);
    let mut out = diagram.clone();
    out.elements.retain_mut(|element| {
        let ElementKind::Cardinality(card_label) = &element.kind else {
            return true;
        };
        let Some(text) = crate::notation::card_text(card_label, notation) else {
            return false;
        };
        element.bounds = cardinal_core::layout::card_rect(diagram, element);
        element.kind = ElementKind::Text;
        element.text = text;
        true
    });
    out
}

/// A copy of `diagram` whose service icons carry a draw.io style showing the icon itself, so draw.io draws them and
/// reading the file back restores them, and whose cardinality labels are texts ([`cards_as_text`]).
pub fn drawio_ready(diagram: &cardinal_core::Diagram) -> cardinal_core::Diagram {
    use base64::Engine as _;
    let mut out = cards_as_text(diagram);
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
            icon.id()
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

    const SQUARE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>";

    #[test]
    fn an_svg_file_becomes_an_icon_named_after_its_stem() {
        let (name, svg) = read_custom_icon("Acme Billing.svg", SQUARE.into()).unwrap();
        assert_eq!(name, "Acme Billing");
        assert_eq!(svg, SQUARE);
    }

    #[test]
    fn a_file_that_is_not_a_readable_svg_is_refused() {
        use cardinal_core::project::IconProblem;
        assert_eq!(
            read_custom_icon("notes.svg", b"plain text".to_vec()),
            Err(IconProblem::NotSvg)
        );
        assert_eq!(
            read_custom_icon("broken.svg", b"<svg".to_vec()),
            Err(IconProblem::NotSvg)
        );
    }

    #[test]
    fn an_svg_file_over_the_limit_is_refused() {
        let big = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\">{}</svg>",
            " ".repeat(cardinal_core::project::MAX_ICON_BYTES)
        );
        assert_eq!(
            read_custom_icon("big.svg", big.into_bytes()),
            Err(cardinal_core::project::IconProblem::TooLarge)
        );
    }

    #[test]
    fn cardinalities_reach_drawio_and_excalidraw_as_the_text_the_canvas_prints() {
        let diagram = cardinal_brmodelo::open(
            include_bytes!("../../cardinal-brmodelo/fixtures/rich.brM3"),
            "rich",
        )
        .expect("fixture")
        .diagram;
        let cards = diagram
            .elements
            .iter()
            .filter(|e| matches!(e.kind, cardinal_core::ElementKind::Cardinality(_)))
            .count();
        assert!(cards > 0);
        let ready = drawio_ready(&diagram);
        assert!(!ready
            .elements
            .iter()
            .any(|e| matches!(e.kind, cardinal_core::ElementKind::Cardinality(_))));
        let texts = ready
            .elements
            .iter()
            .filter(|e| e.text.starts_with('('))
            .count();
        assert_eq!(texts, cards);
        let scene = cardinal_excalidraw::write(&cards_as_text(&diagram));
        assert!(scene.contains("(0,n)") || scene.contains("(1,n)") || scene.contains("(1,1)"));
    }

    #[test]
    fn every_icon_draws_and_ids_are_unique() {
        let mut ids = std::collections::HashSet::new();
        for icon in ICONS {
            assert!(ids.insert(icon.id), "{} is listed twice", icon.id);
            let pix = Icon::from(icon)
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

    const HEXAGON: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><polygon points=\"5,0 10,3 10,7 5,10 0,7 0,3\"/></svg>";

    #[test]
    fn a_custom_icon_id_resolves_to_the_projects_icon_by_name_ignoring_case() {
        let mut project = cardinal_core::project::Project::new("p");
        project.add_icon("Hexagon", HEXAGON.into());
        use_project_icons(1, 1, &project.icons);
        let icon = resolve("custom/hexagon").unwrap();
        assert_eq!(icon.label(), "Hexagon");
        assert!(icon
            .raster(16, 16)
            .unwrap()
            .pixels()
            .iter()
            .any(|p| p.alpha() > 0));
        assert!(resolve("custom/unknown").is_none());
    }

    #[test]
    fn another_projects_icons_replace_the_ones_drawn_before() {
        let mut first = cardinal_core::project::Project::new("first");
        first.add_icon("Logo", HEXAGON.into());
        use_project_icons(10, 1, &first.icons);
        assert!(resolve("custom/Logo").is_some());
        use_project_icons(11, 1, &[]);
        assert!(resolve("custom/Logo").is_none());
    }

    #[test]
    fn only_svg_the_renderer_draws_is_readable() {
        assert!(readable(HEXAGON));
        assert!(!readable("<svg"));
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
        assert_eq!(
            bound(element).map(|i| i.id().to_string()).as_deref(),
            Some("aws/s3")
        );
    }
}
