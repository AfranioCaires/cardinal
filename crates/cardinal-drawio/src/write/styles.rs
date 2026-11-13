use cardinal_core::shapes::{self, Glyph, Widget};
use cardinal_core::{Bends, Element, ElementKind, Font, Line, LinePath, Marker, Style};

use crate::read::edge::{decor, shape, Decor};
use crate::read::shape::{self as read_shape, CARDINAL_SHAPE};
use crate::style::{format_color, num, StyleMap};

/// draw.io style for a shape glyph, as the closest built-in draw.io shape.
fn glyph_style(g: Glyph) -> &'static str {
    match g {
        Glyph::Rect => "rounded=0;whiteSpace=wrap;html=1;",
        Glyph::Rounded => "rounded=1;whiteSpace=wrap;html=1;",
        Glyph::Tile(_) => "rounded=1;whiteSpace=wrap;html=1;verticalAlign=bottom;spacingBottom=8;",
        Glyph::Stadium => "rounded=1;arcSize=50;whiteSpace=wrap;html=1;",
        Glyph::Ellipse => "ellipse;whiteSpace=wrap;html=1;",
        Glyph::Diamond => "rhombus;whiteSpace=wrap;html=1;",
        Glyph::Triangle => "triangle;direction=north;whiteSpace=wrap;html=1;",
        Glyph::Document => "shape=document;whiteSpace=wrap;html=1;boundedLbl=1;",
        Glyph::Documents => "shape=mxgraph.flowchart.multi-document;whiteSpace=wrap;html=1;",
        Glyph::Cylinder => "shape=cylinder3;whiteSpace=wrap;html=1;boundedLbl=1;size=15;",
        Glyph::Hexagon => "shape=hexagon;perimeter=hexagonPerimeter2;whiteSpace=wrap;html=1;size=0.2;",
        Glyph::Cloud => "ellipse;shape=cloud;whiteSpace=wrap;html=1;",
        Glyph::Component => "shape=component;align=left;spacingLeft=36;rounded=0;dashed=0;html=1;",
        Glyph::Cube => "shape=cube;whiteSpace=wrap;html=1;boundedLbl=1;backgroundOutline=1;darkOpacity=0.05;darkOpacity2=0.1;",
        Glyph::Line => "line;strokeWidth=1;html=1;",
        Glyph::Note => "shape=note;whiteSpace=wrap;html=1;size=14;",
        Glyph::Dot => "ellipse;fillColor=#000000;html=1;",
        Glyph::Bullseye => "ellipse;shape=endState;fillColor=#000000;html=1;",
        Glyph::Bar => "rounded=0;fillColor=#000000;strokeColor=none;html=1;",
        Glyph::Lane => "swimlane;startSize=24;whiteSpace=wrap;html=1;container=1;",
        Glyph::Frame => "rounded=0;whiteSpace=wrap;html=1;fillColor=none;container=1;strokeColor=#bbbbbb;verticalLabelPosition=top;verticalAlign=bottom;align=left;",
        Glyph::Bare => "text;html=1;align=center;verticalAlign=middle;whiteSpace=wrap;",
        Glyph::Class => {
            "verticalAlign=top;align=left;overflow=fill;whiteSpace=wrap;html=1;spacingLeft=4;"
        }
        Glyph::Actor => "shape=umlActor;verticalLabelPosition=bottom;verticalAlign=top;html=1;",
        Glyph::Package => {
            "shape=folder;fontStyle=1;spacingTop=10;tabWidth=40;tabHeight=14;tabPosition=left;html=1;whiteSpace=wrap;verticalAlign=top;"
        }
        Glyph::Boundary => "rounded=0;whiteSpace=wrap;html=1;verticalAlign=top;fillColor=none;",
        Glyph::Lifeline => {
            "shape=umlLifeline;perimeter=lifelinePerimeter;whiteSpace=wrap;html=1;container=1;collapsible=0;recursiveResize=0;outlineConnect=0;"
        }
        Glyph::Fragment => "shape=umlFrame;whiteSpace=wrap;html=1;",
        Glyph::Service => {
            "shape=image;verticalLabelPosition=bottom;verticalAlign=top;aspect=fixed;imageAspect=0;html=1;"
        }
        Glyph::Ui(w) => widget_style(w),
        Glyph::C4(k) => c4_style(k),
        Glyph::Dfd(k) => dfd_style(k),
        Glyph::Sticky(k) => sticky_style(k),
        Glyph::Bpmn(k) => bpmn_style(k),
        Glyph::Device(d) => device_style(d),
        Glyph::Zone => "rounded=1;arcSize=4;dashed=1;container=1;whiteSpace=wrap;html=1;verticalAlign=top;align=left;spacingLeft=8;fontStyle=1;",
        Glyph::Feature => "rounded=1;whiteSpace=wrap;html=1;align=left;spacingLeft=24;",
        Glyph::Person => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;align=left;spacingLeft=48;",
    }
}

/// draw.io style for a wireframe widget: plain boxes and labels laid out like the widget, since the exact look
/// travels in the shape id.
fn widget_style(w: Widget) -> &'static str {
    match w {
        Widget::Window | Widget::Browser | Widget::Phone | Widget::Panel | Widget::Tabs => {
            "rounded=1;arcSize=4;whiteSpace=wrap;html=1;container=1;verticalAlign=top;align=left;spacingLeft=8;"
        }
        Widget::Button => "rounded=1;whiteSpace=wrap;html=1;",
        Widget::Input | Widget::Select => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;align=left;spacingLeft=8;",
        Widget::Checkbox | Widget::Radio | Widget::Toggle => {
            "text;html=1;align=left;verticalAlign=middle;spacingLeft=22;"
        }
        Widget::Table => "rounded=0;whiteSpace=wrap;html=1;align=left;verticalAlign=top;spacingLeft=6;",
        Widget::Image => "rounded=0;whiteSpace=wrap;html=1;",
        Widget::Icon => "ellipse;whiteSpace=wrap;html=1;",
    }
}

/// Style for an element with no preserved draw.io style. `routed` tells that smart lines are drawn orthogonally, as in logical diagrams.
fn generated(e: &Element, routed: bool) -> StyleMap {
    let base = match &e.kind {
        ElementKind::Shape { shape } => {
            let mut s = StyleMap::parse(glyph_style(shapes::glyph(shape)));
            s.set(CARDINAL_SHAPE, shape.as_str());
            if let Some(sides) = e.style.sides {
                s.set("shape", "partialRectangle");
                let flag = |on: bool| if on { "1" } else { "0" };
                s.set("top", flag(sides.top));
                s.set("right", flag(sides.right));
                s.set("bottom", flag(sides.bottom));
                s.set("left", flag(sides.left));
            }
            return s;
        }
        ElementKind::Line(l) if path_of(l, routed) == LinePath::Orthogonal => {
            "edgeStyle=orthogonalEdgeStyle;rounded=0;orthogonalLoop=1;jettySize=auto;html=1;"
        }
        ElementKind::Line(_) => "rounded=0;html=1;",
        ElementKind::Entity | ElementKind::AssociativeEntity => glyph_style(Glyph::Rect),
        ElementKind::Table(_) => glyph_style(Glyph::Class),
        ElementKind::Relationship => glyph_style(Glyph::Diamond),
        ElementKind::Attribute(_) => glyph_style(Glyph::Ellipse),
        ElementKind::Specialization(_) | ElementKind::Union(_) => glyph_style(Glyph::Triangle),
        ElementKind::Text | ElementKind::Cardinality(_) | ElementKind::Legend { .. } => {
            glyph_style(Glyph::Bare)
        }
        ElementKind::Group => "group;",
    };
    StyleMap::parse(base)
}

/// The base style for `e`: the preserved one when it still describes the same shape, else a generated one.
fn base(e: &Element, routed: bool) -> StyleMap {
    let preserved = e.extra.get(crate::keys::STYLE).map(|s| StyleMap::parse(s));
    match (&e.kind, preserved) {
        (ElementKind::Shape { shape }, Some(p)) if read_shape::shape_for(&p).0 == shape => p,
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
    let rounded =
        matches!(&e.kind, ElementKind::Shape { shape } if shapes::glyph(shape) == Glyph::Rounded);
    let decoded = read_shape::element_style(&s, e.bounds, rounded);
    apply_style(&mut s, &e.style, &decoded, rounded);
    if let Some(pic) = &e.picture {
        s.set("shape", "image");
        s.set("image", format!("data:{},{}", pic.mime(), pic.base64()));
        s.set("verticalLabelPosition", "bottom");
        s.set("verticalAlign", "top");
    }
    if let Some(icon) = e.extra.get(cardinal_core::extra::ICON) {
        s.set(crate::keys::ICON, icon.as_str());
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
        apply_path(&mut s, path_of(l, routed), l.bends, l.jumps);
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
        family: read_shape::DEFAULT_FAMILY.into(),
        size: read_shape::DEFAULT_SIZE,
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
        let bits = (old & !3) | font.legacy_style();
        s.set("fontStyle", bits.to_string());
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

/// The `(arrow name, fill)` pair draw.io uses for one Cardinal line end.
fn arrow_name(arrow: bool, marker: Marker, open: bool) -> (&'static str, Option<&'static str>) {
    match marker {
        Marker::Triangle => ("block", Some("0")),
        Marker::Diamond => ("diamond", Some("0")),
        Marker::FilledDiamond => ("diamond", Some("1")),
        Marker::One => ("ERone", Some("0")),
        Marker::MandatoryOne => ("ERmandOne", Some("0")),
        Marker::Many => ("ERmany", Some("0")),
        Marker::OneOrMany => ("ERoneToMany", Some("0")),
        Marker::ZeroOrMany => ("ERzeroToMany", Some("0")),
        Marker::ZeroOrOne => ("ERzeroToOne", Some("0")),
        Marker::None if !arrow => ("none", None),
        Marker::None if open => ("open", None),
        Marker::None => ("classic", Some("1")),
    }
}

/// Sets the edge style keys for `path`, `bends` and `jumps` that differ from what `s` already says.
fn apply_path(s: &mut StyleMap, path: LinePath, bends: Bends, jumps: bool) {
    let (was_path, was_bends, was_jumps) = shape(s);
    if path != was_path {
        match path {
            LinePath::Orthogonal => s.set("edgeStyle", "orthogonalEdgeStyle"),
            LinePath::Straight => s.remove("edgeStyle"),
        }
    }
    if bends != was_bends {
        s.remove("curved");
        match bends {
            Bends::Curved => s.set("curved", "1"),
            Bends::Rounded => s.set("rounded", "1"),
            Bends::Sharp => s.set("rounded", "0"),
        }
    }
    if jumps && !was_jumps {
        s.set("jumpStyle", "arc");
    }
    if !jumps && was_jumps {
        s.remove("jumpStyle");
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
        let (name, fill) = arrow_name(arrow, marker, l.open_arrow);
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

/// The draw.io stencil of network device `d`, with its label below the picture as Cardinal draws it.
fn device_style(d: cardinal_core::shapes::Device) -> &'static str {
    use cardinal_core::shapes::Device;
    match d {
        Device::Router => "shape=mxgraph.cisco.routers.router;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Switch => "shape=mxgraph.cisco.switches.workgroup_switch;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Firewall => "shape=mxgraph.cisco.security.firewall;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Server => "shape=mxgraph.cisco.servers.fileserver;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Rack => "shape=mxgraph.rackGeneral.container;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::AccessPoint => "shape=mxgraph.cisco.wireless.wireless_transport;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Workstation => "shape=mxgraph.cisco.computers_and_peripherals.pc;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Device::Printer => "shape=mxgraph.cisco.computers_and_peripherals.printer;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
    }
}

/// The draw.io look of C4 element kind `k`.
fn c4_style(k: cardinal_core::shapes::C4) -> &'static str {
    use cardinal_core::shapes::C4;
    match k {
        C4::Person => "shape=mxgraph.c4.person2;whiteSpace=wrap;html=1;",
        C4::Database => "shape=cylinder3;whiteSpace=wrap;html=1;size=10;",
        C4::External => "rounded=1;arcSize=6;whiteSpace=wrap;html=1;fillColor=#E9ECEF;",
        C4::Boundary => "rounded=0;dashed=1;container=1;fillColor=none;whiteSpace=wrap;html=1;verticalAlign=bottom;align=left;spacingLeft=8;",
        C4::System | C4::Container | C4::Component => "rounded=1;arcSize=6;whiteSpace=wrap;html=1;",
    }
}

/// The draw.io look of data flow element kind `k`.
fn dfd_style(k: cardinal_core::shapes::Dfd) -> &'static str {
    use cardinal_core::shapes::Dfd;
    match k {
        Dfd::Entity => "rounded=0;shadow=1;whiteSpace=wrap;html=1;",
        Dfd::Process => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;",
        Dfd::Bubble => "ellipse;aspect=fixed;whiteSpace=wrap;html=1;",
        Dfd::Store => "shape=partialRectangle;right=0;whiteSpace=wrap;html=1;",
    }
}

/// The draw.io look of Event Storming sticky kind `k`: paper in the method's color, without an outline.
fn sticky_style(k: cardinal_core::shapes::Sticky) -> &'static str {
    use cardinal_core::shapes::Sticky;
    match k {
        Sticky::Event => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#FFA94D;"
        }
        Sticky::Command => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#74C0FC;"
        }
        Sticky::Actor => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#FFE066;"
        }
        Sticky::Aggregate => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#FFEC99;"
        }
        Sticky::Policy => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#D0BFFF;"
        }
        Sticky::ReadModel => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#8CE99A;"
        }
        Sticky::External => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#FCC2D7;"
        }
        Sticky::Hotspot => {
            "rounded=0;whiteSpace=wrap;html=1;shadow=1;strokeColor=none;fillColor=#F06595;"
        }
    }
}

/// The draw.io look of BPMN element kind `k`, from draw.io's BPMN stencils.
fn bpmn_style(k: cardinal_core::shapes::Bpmn) -> &'static str {
    use cardinal_core::shapes::Bpmn;
    match k {
        Bpmn::Start => "shape=mxgraph.bpmn.event;outline=standard;symbol=general;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::Intermediate => "shape=mxgraph.bpmn.event;outline=catching;symbol=general;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::End => "shape=mxgraph.bpmn.event;outline=end;symbol=terminate2;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::Task => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;",
        Bpmn::Subprocess => "rounded=1;arcSize=10;whiteSpace=wrap;html=1;",
        Bpmn::Gateway => "rhombus;whiteSpace=wrap;html=1;verticalLabelPosition=top;verticalAlign=bottom;",
        Bpmn::DataObject => "shape=note;size=12;whiteSpace=wrap;html=1;verticalLabelPosition=bottom;verticalAlign=top;",
        Bpmn::Pool | Bpmn::Lane => "swimlane;horizontal=0;startSize=30;html=1;container=1;",
    }
}
