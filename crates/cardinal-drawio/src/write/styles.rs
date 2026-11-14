use cardinal_core::shapes::{self, Glyph};
use cardinal_core::{Element, ElementKind, Font, Line, LinePath, Style};

use crate::codec::edge::{apply_shape, arrow_name, decor, Decor, End};
use crate::codec::shape::{self as codec, glyph_style};
use crate::style::{format_color, num, StyleMap};

/// Style for an element with no preserved draw.io style. `routed` tells that smart lines are drawn orthogonally, as in logical diagrams.
fn generated(e: &Element, routed: bool) -> StyleMap {
    let glyph = match &e.kind {
        ElementKind::Shape { shape } => {
            let mut s = glyph_style(shapes::glyph(shape));
            s.set(cardinal_core::codec::SHAPE_KEY, shape.as_str());
            if let Some(sides) = e.style.sides {
                codec::write_sides(&mut s, sides);
            }
            return s;
        }
        ElementKind::Line(l) if path_of(l, routed) == LinePath::Orthogonal => {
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

/// The base style for `e`: the preserved one when it still describes the same shape, else a generated one.
fn base(e: &Element, routed: bool) -> StyleMap {
    let preserved = e.extra.get(crate::keys::STYLE).map(|s| StyleMap::parse(s));
    match (&e.kind, preserved) {
        (ElementKind::Shape { shape }, Some(p)) if codec::shape_for(&p).0 == shape => p,
        (ElementKind::Line(_) | ElementKind::Group, Some(p)) => p,
        _ => generated(e, routed),
    }
}

/// `s` as text, in the exact spelling of the style `e` was read with when that says the same thing.
pub(crate) fn text(e: &Element, s: &StyleMap) -> String {
    e.extra
        .get(crate::keys::STYLE)
        .filter(|p| StyleMap::parse(p) == *s)
        .cloned()
        .unwrap_or_else(|| s.to_string())
}

/// The path a line is drawn with: orthogonal when it asks for it, or when it is a smart line in a diagram whose smart lines are `routed`.
fn path_of(l: &Line, routed: bool) -> LinePath {
    if routed && l.smart && l.points.len() <= 2 {
        return LinePath::Orthogonal;
    }
    l.path
}

/// The final style string of `e`: the base style with the properties Cardinal models applied
/// wherever they differ from what the base style already says. `routed` is as in [`generated`].
pub(crate) fn style_for(e: &Element, routed: bool) -> StyleMap {
    let mut s = base(e, routed);
    let rounded = matches!(&e.kind, ElementKind::Shape { shape } if codec::rounded_glyph(shape));
    let decoded = codec::element_style(&s, e.bounds, rounded);
    apply_style(&mut s, &e.style, &decoded, rounded);
    if let Some(pic) = &e.picture {
        s.set("shape", "image");
        s.set("image", format!("data:{},{}", pic.mime(), pic.base64()));
        s.set("verticalLabelPosition", "bottom");
        s.set("verticalAlign", "top");
    }
    if let Some(icon) = e.extra.get(cardinal_core::extra::ICON) {
        s.set(cardinal_core::codec::ICON_KEY, icon.as_str());
    }
    if e.locked {
        s.set("locked", "1");
    } else {
        s.remove("locked");
    }
    if e.rotation != 0.0 {
        s.set("rotation", format!("{}", e.rotation));
    } else {
        s.remove("rotation");
    }
    if e.rich
        .as_ref()
        .is_some_and(|r| !r.spans_for(&e.text).is_empty())
    {
        s.set("html", "1");
    }
    if let Some(a) = e.style.align {
        let name = match a {
            cardinal_core::TextAlign::Left => "left",
            cardinal_core::TextAlign::Center => "center",
            cardinal_core::TextAlign::Right => "right",
        };
        s.set("align", name);
    }
    // Cells read from draw.io hold their children without `container=1` too, so only generated styles need the flag.
    let implied = s.has("swimlane") || e.extra.contains_key(crate::keys::STYLE);
    if e.container && !implied && !s.flag("container") {
        s.set("container", "1");
    }
    if !e.container && s.flag("container") {
        s.remove("container");
    }
    if let ElementKind::Line(l) = &e.kind {
        let (d, _) = decor(&s);
        apply_line(&mut s, l, &d);
        apply_shape(&mut s, path_of(l, routed), l.bends, l.jumps);
    }
    s
}

fn set_color(s: &mut StyleMap, key: &str, cur: Option<cardinal_core::Color>) {
    match cur {
        Some(c) => s.set(key, format_color(c)),
        None => s.remove(key),
    }
}

fn apply_style(s: &mut StyleMap, cur: &Style, dec: &Style, rounded: bool) {
    let pairs = [
        ("fillColor", cur.fill, dec.fill),
        ("strokeColor", cur.border, dec.border),
        ("fontColor", cur.text_color, dec.text_color),
    ];
    for (key, c, d) in pairs {
        if c != d {
            set_color(s, key, c);
        }
    }
    if cur.gradient != dec.gradient {
        match cur.gradient {
            Some(g) => {
                s.set("fillColor", format_color(g.start));
                s.set("gradientColor", format_color(g.end));
            }
            None => s.remove("gradientColor"),
        }
    }
    if cur.alpha != dec.alpha {
        s.remove("fillOpacity");
        match cur.alpha {
            Some(a) => s.set("opacity", num(a * 100.0)),
            None => s.remove("opacity"),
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
        s.set("fontFamily", font.family.as_str());
    }
    if font.size != dec_font.size {
        s.set("fontSize", num(font.size));
    }
    if (font.bold, font.italic) != (dec_font.bold, dec_font.italic) {
        let old = s.num("fontStyle").unwrap_or(0.0) as i32;
        s.set("fontStyle", codec::font_style(old, &font).to_string());
    }
    if rounded && cur.corner_radius != dec.corner_radius {
        match cur.corner_radius {
            Some(r) => {
                s.set("rounded", "1");
                s.set("absoluteArcSize", "1");
                s.set("arcSize", num(r * 2.0));
            }
            None => {
                s.remove("absoluteArcSize");
                s.remove("arcSize");
            }
        }
    }
}

fn apply_line(s: &mut StyleMap, l: &Line, d: &Decor) {
    let ends = [
        (
            "endArrow", "endFill", l.b.arrow, l.b.marker, d.b_arrow, d.b_marker,
        ),
        (
            "startArrow",
            "startFill",
            l.a.arrow,
            l.a.marker,
            d.a_arrow,
            d.a_marker,
        ),
    ];
    for (arrow_key, fill_key, arrow, marker, d_arrow, d_marker) in ends {
        let open_changed = arrow && l.open_arrow != d.open_arrow;
        if arrow == d_arrow && marker == d_marker && !open_changed {
            continue;
        }
        let (name, fill) = arrow_name(End {
            arrow,
            marker,
            open: l.open_arrow,
        });
        s.set(arrow_key, name);
        match fill {
            Some(f) => s.set(fill_key, f),
            None => s.remove(fill_key),
        }
    }
    if l.dashed && !d.dashed {
        s.set("dashed", "1");
    }
    if !l.dashed && d.dashed {
        s.remove("dashed");
    }
    if l.width != d.width {
        s.set("strokeWidth", num(l.width));
    }
}
