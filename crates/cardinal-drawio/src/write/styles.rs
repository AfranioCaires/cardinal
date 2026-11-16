use cardinal_core::shapes::{self, Glyph};
use cardinal_core::{Element, ElementKind, Font, Line, LinePath, Style};

use crate::codec::edge::{apply_shape, arrow_name, decor, Decor, End};
use crate::codec::shape::{self as codec, glyph_style};
use crate::style::{format_color, num, StyleMap};

/// Style for an element with no preserved draw.io style. `routed` tells that smart lines are drawn orthogonally, as in logical diagrams.
fn generated(element: &Element, routed: bool) -> StyleMap {
    let glyph = match &element.kind {
        ElementKind::Shape { shape } => {
            let mut style_map = glyph_style(shapes::glyph(shape));
            style_map.set(cardinal_core::codec::SHAPE_KEY, shape.as_str());
            if let Some(sides) = element.style.sides {
                codec::write_sides(&mut style_map, sides);
            }
            return style_map;
        }
        ElementKind::Line(line) if path_of(line, routed) == LinePath::Orthogonal => {
            return StyleMap::parse(
                "edgeStyle=orthogonalEdgeStyle;rounded=0;orthogonalLoop=1;jettySize=auto;html=1;",
            );
        }
        ElementKind::Line(_) => return StyleMap::parse("rounded=0;html=1;"),
        ElementKind::Group => return StyleMap::parse("group;"),
        ElementKind::Entity | ElementKind::AssociativeEntity => Glyph::Rect,
        ElementKind::Table(_) => Glyph::Class,
        ElementKind::Relationship => Glyph::Diamond,
        ElementKind::Attribute(_) => Glyph::Ellipse,
        ElementKind::Specialization(_) | ElementKind::Union(_) => Glyph::Triangle,
        ElementKind::Text | ElementKind::Cardinality(_) | ElementKind::Legend { .. } => Glyph::Bare,
    };
    glyph_style(glyph)
}

/// The base style for `element`: the preserved one when it still describes the same shape, else a generated one.
fn base(element: &Element, routed: bool) -> StyleMap {
    let preserved = element
        .extra
        .get(crate::keys::STYLE)
        .map(|s| StyleMap::parse(s));
    match (&element.kind, preserved) {
        (ElementKind::Shape { shape }, Some(preserved))
            if codec::shape_for(&preserved).0 == shape =>
        {
            preserved
        }
        (ElementKind::Line(_) | ElementKind::Group, Some(preserved)) => preserved,
        _ => generated(element, routed),
    }
}

/// `style_map` as text, in the exact spelling of the style `element` was read with when that says the same thing.
pub(crate) fn text(element: &Element, style_map: &StyleMap) -> String {
    element
        .extra
        .get(crate::keys::STYLE)
        .filter(|p| StyleMap::parse(p) == *style_map)
        .cloned()
        .unwrap_or_else(|| style_map.to_string())
}

/// The path a line is drawn with: orthogonal when it asks for it, or when it is a smart line in a diagram whose smart lines are `routed`.
fn path_of(line: &Line, routed: bool) -> LinePath {
    if routed && line.smart && line.points.len() <= 2 {
        return LinePath::Orthogonal;
    }
    line.path
}

/// The final style string of `element`: the base style with the properties Cardinal models applied
/// wherever they differ from what the base style already says. `routed` is as in [`generated`].
pub(crate) fn style_for(element: &Element, routed: bool) -> StyleMap {
    let mut style_map = base(element, routed);
    let rounded =
        matches!(&element.kind, ElementKind::Shape { shape } if codec::rounded_glyph(shape));
    let decoded = codec::element_style(&style_map, element.bounds, rounded);
    apply_style(&mut style_map, &element.style, &decoded, rounded);
    if let Some(pic) = &element.picture {
        style_map.set("shape", "image");
        style_map.set("image", format!("data:{},{}", pic.mime(), pic.base64()));
        style_map.set("verticalLabelPosition", "bottom");
        style_map.set("verticalAlign", "top");
    }
    if let Some(icon) = element.extra.get(cardinal_core::extra::ICON) {
        style_map.set(cardinal_core::codec::ICON_KEY, icon.as_str());
    }
    if element.locked {
        style_map.set("locked", "1");
    } else {
        style_map.remove("locked");
    }
    if element.rotation != 0.0 {
        style_map.set("rotation", format!("{}", element.rotation));
    } else {
        style_map.remove("rotation");
    }
    if element
        .rich
        .as_ref()
        .is_some_and(|r| !r.spans_for(&element.text).is_empty())
    {
        style_map.set("html", "1");
    }
    if let Some(text_align) = element.style.align {
        let name = match text_align {
            cardinal_core::TextAlign::Left => "left",
            cardinal_core::TextAlign::Center => "center",
            cardinal_core::TextAlign::Right => "right",
        };
        style_map.set("align", name);
    }
    // Cells read from draw.io hold their children without `container=1` too, so only generated styles need the flag.
    let implied = style_map.has("swimlane") || element.extra.contains_key(crate::keys::STYLE);
    if element.container && !implied && !style_map.flag("container") {
        style_map.set("container", "1");
    }
    if !element.container && style_map.flag("container") {
        style_map.remove("container");
    }
    if let ElementKind::Line(line) = &element.kind {
        let (line_decor, _) = decor(&style_map);
        apply_line(&mut style_map, line, &line_decor);
        apply_shape(
            &mut style_map,
            path_of(line, routed),
            line.bends,
            line.jumps,
        );
    }
    style_map
}

fn set_color(style_map: &mut StyleMap, key: &str, cur: Option<cardinal_core::Color>) {
    match cur {
        Some(color) => style_map.set(key, format_color(color)),
        None => style_map.remove(key),
    }
}

fn apply_style(style_map: &mut StyleMap, cur: &Style, dec: &Style, rounded: bool) {
    let pairs = [
        ("fillColor", cur.fill, dec.fill),
        ("strokeColor", cur.border, dec.border),
        ("fontColor", cur.text_color, dec.text_color),
    ];
    for (key, current, decoded) in pairs {
        if current != decoded {
            set_color(style_map, key, current);
        }
    }
    if cur.gradient != dec.gradient {
        match cur.gradient {
            Some(gradient) => {
                style_map.set("fillColor", format_color(gradient.start));
                style_map.set("gradientColor", format_color(gradient.end));
            }
            None => style_map.remove("gradientColor"),
        }
    }
    if cur.alpha != dec.alpha {
        style_map.remove("fillOpacity");
        match cur.alpha {
            Some(alpha) => style_map.set("opacity", num(alpha * 100.0)),
            None => style_map.remove("opacity"),
        }
    }
    let font = cur.font.clone().unwrap_or_default();
    let dec_font = dec.font.clone().unwrap_or_else(|| Font {
        family: codec::DEFAULT_FAMILY.into(),
        size: codec::DEFAULT_SIZE,
        bold: false,
        italic: false,
    });
    if font.family != dec_font.family {
        style_map.set("fontFamily", font.family.as_str());
    }
    if font.size != dec_font.size {
        style_map.set("fontSize", num(font.size));
    }
    if (font.bold, font.italic) != (dec_font.bold, dec_font.italic) {
        let old = style_map.num("fontStyle").unwrap_or(0.0) as i32;
        style_map.set("fontStyle", codec::font_style(old, &font).to_string());
    }
    if rounded && cur.corner_radius != dec.corner_radius {
        match cur.corner_radius {
            Some(radius) => {
                style_map.set("rounded", "1");
                style_map.set("absoluteArcSize", "1");
                style_map.set("arcSize", num(radius * 2.0));
            }
            None => {
                style_map.remove("absoluteArcSize");
                style_map.remove("arcSize");
            }
        }
    }
}

fn apply_line(style_map: &mut StyleMap, line: &Line, decor: &Decor) {
    let ends = [
        (
            "endArrow",
            "endFill",
            line.line_end.arrow,
            line.line_end.marker,
            decor.b_arrow,
            decor.b_marker,
        ),
        (
            "startArrow",
            "startFill",
            line.a.arrow,
            line.a.marker,
            decor.a_arrow,
            decor.a_marker,
        ),
    ];
    for (arrow_key, fill_key, arrow, marker, d_arrow, d_marker) in ends {
        let open_changed = arrow && line.open_arrow != decor.open_arrow;
        if arrow == d_arrow && marker == d_marker && !open_changed {
            continue;
        }
        let (name, fill) = arrow_name(End {
            arrow,
            marker,
            open: line.open_arrow,
        });
        style_map.set(arrow_key, name);
        match fill {
            Some(value) => style_map.set(fill_key, value),
            None => style_map.remove(fill_key),
        }
    }
    if line.dashed && !decor.dashed {
        style_map.set("dashed", "1");
    }
    if !line.dashed && decor.dashed {
        style_map.remove("dashed");
    }
    if line.width != decor.width {
        style_map.set("strokeWidth", num(line.width));
    }
}
