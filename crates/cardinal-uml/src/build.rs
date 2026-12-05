//! Notation pieces shared by the importers, including `cardinal-astah`: UML text forms, colors, sizes, crow's
//! feet and diagram kinds.

use cardinal_core::uml::{self, SEPARATOR};
use cardinal_core::{Color, Diagram, DiagramKind, Element, ElementId, ElementKind, Marker, Rect};

/// The visibility names and their UML symbols.
const VISIBILITIES: &[(&str, &str)] = &[
    ("public", "+"),
    ("private", "-"),
    ("protected", "#"),
    ("package", "~"),
];

/// The UML symbol of a visibility name (`public`, `private`...), any case, or empty when unknown.
pub fn visibility(text: &str) -> &'static str {
    VISIBILITIES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(text))
        .map_or("", |(_, symbol)| symbol)
}

/// The visibility name of a UML symbol (`+` is `public`), the inverse of [`visibility`].
pub fn visibility_name(symbol: &str) -> Option<&'static str> {
    VISIBILITIES
        .iter()
        .find(|(_, s)| *s == symbol)
        .map(|(name, _)| *name)
}

/// A class box text: `«stereotype»` lines, the name, then each compartment after a separator. A compartment
/// that is `None` is hidden; an empty one is drawn empty.
pub fn class_text(
    stereotypes: &[&str],
    name: &str,
    compartments: &[Option<Vec<String>>],
) -> String {
    let mut lines: Vec<String> = stereotypes
        .iter()
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("«{}»", s.trim()))
        .collect();
    lines.push(name.to_string());
    for compartment in compartments.iter().flatten() {
        lines.push(SEPARATOR.to_string());
        lines.extend(compartment.iter().cloned());
    }
    lines.join("\n")
}

/// `«a»\n` before a name, or nothing.
pub fn with_stereotype(stereotype: &str, name: &str) -> String {
    if stereotype.trim().is_empty() {
        name.to_string()
    } else {
        format!("«{}»\n{name}", stereotype.trim())
    }
}

/// `name : Type` of an instance, lifeline or role; `: Type` when it has no name.
pub fn instance_text(name: &str, type_name: &str) -> String {
    match (name.is_empty(), type_name.is_empty()) {
        (_, true) => name.to_string(),
        (true, false) => format!(": {type_name}"),
        (false, false) => format!("{name} : {type_name}"),
    }
}

/// What an attribute line shows; empty parts are left out.
#[derive(Clone, Debug, Default)]
pub struct Attribute<'a> {
    /// Stereotypes, already joined (`a, b`).
    pub stereotypes: &'a str,
    /// The UML symbol, see [`visibility`].
    pub visibility: &'a str,
    pub derived: bool,
    pub name: &'a str,
    pub type_name: &'a str,
    pub multiplicity: &'a str,
    pub default: &'a str,
    pub is_static: bool,
    pub read_only: bool,
}

/// `«st» - /name: Type [0..*] = default {static} {readOnly}`. Class-scope members get UML's `{static}`, since
/// plain text cannot be underlined; a multiplicity of exactly one is not written.
pub fn attribute_text(attribute: &Attribute) -> String {
    let mut out = String::new();
    if !attribute.stereotypes.is_empty() {
        out += &format!("«{}» ", attribute.stereotypes);
    }
    if !attribute.visibility.is_empty() {
        out += attribute.visibility;
        out.push(' ');
    }
    if attribute.derived {
        out.push('/');
    }
    out += attribute.name;
    if !attribute.type_name.is_empty() {
        out += &format!(": {}", attribute.type_name);
    }
    if !attribute.multiplicity.is_empty()
        && attribute.multiplicity != "1"
        && attribute.multiplicity != "1..1"
    {
        out += &format!(" [{}]", attribute.multiplicity);
    }
    if !attribute.default.is_empty() {
        out += &format!(" = {}", attribute.default);
    }
    if attribute.is_static {
        out += " {static}";
    }
    if attribute.read_only {
        out += " {readOnly}";
    }
    out
}

/// A parameter of an [`Operation`]: `in`, `out`, `inout`, its name and type.
#[derive(Clone, Debug, Default)]
pub struct Parameter<'a> {
    pub direction: &'a str,
    pub name: &'a str,
    pub type_name: &'a str,
}

/// What an operation line shows; empty parts are left out.
#[derive(Clone, Debug, Default)]
pub struct Operation<'a> {
    pub stereotypes: &'a str,
    pub visibility: &'a str,
    pub name: &'a str,
    /// The parameters other than the return one.
    pub parameters: Vec<Parameter<'a>>,
    pub return_type: &'a str,
    pub is_abstract: bool,
    pub is_static: bool,
}

/// `«st» + name(p: T, out q: U): R {abstract} {static}`.
pub fn operation_text(operation: &Operation) -> String {
    let mut out = String::new();
    if !operation.stereotypes.is_empty() {
        out += &format!("«{}» ", operation.stereotypes);
    }
    if !operation.visibility.is_empty() {
        out += operation.visibility;
        out.push(' ');
    }
    out += operation.name;
    let args: Vec<String> = operation
        .parameters
        .iter()
        .map(|p| {
            let dir = match p.direction {
                "out" | "inout" => format!("{} ", p.direction),
                _ => String::new(),
            };
            if p.type_name.is_empty() {
                format!("{dir}{}", p.name)
            } else {
                format!("{dir}{}: {}", p.name, p.type_name)
            }
        })
        .collect();
    out += &format!("({})", args.join(", "));
    if !operation.return_type.is_empty() {
        out += &format!(": {}", operation.return_type);
    }
    if operation.is_abstract {
        out += " {abstract}";
    }
    if operation.is_static {
        out += " {static}";
    }
    out
}

/// A multiplicity range from its bounds, as UML 2 reads them: a missing bound is 1 and `-1` is `*`. Gives
/// `0..*`, `5`, `1` when both bounds say so, or nothing when neither is given.
pub fn multiplicity(lower: Option<&str>, upper: Option<&str>) -> String {
    fn bound(value: Option<&str>) -> Option<&str> {
        value
            .map(str::trim)
            .filter(|b| !b.is_empty())
            .map(|b| if b == "-1" { "*" } else { b })
    }
    match (bound(lower), bound(upper)) {
        (None, None) | (None, Some("1")) | (Some("1"), None) => String::new(),
        (Some(lower), Some(upper)) if lower == upper => lower.to_string(),
        (Some(lower), Some(upper)) => format!("{lower}..{upper}"),
        (None, Some(upper)) => format!("1..{upper}"),
        (Some(lower), None) => format!("{lower}..1"),
    }
}

/// Several multiplicity ranges, such as `1..2,5`.
pub fn multiplicity_ranges(ranges: impl IntoIterator<Item = String>) -> String {
    ranges
        .into_iter()
        .filter(|r| !r.is_empty())
        .collect::<Vec<_>>()
        .join(",")
}

/// Arrowhead and marker at an association end with aggregation `aggregation` (`shared`, `composite`...),
/// whose other end is navigable or not. UML puts the diamond at the whole and the arrow at the end the
/// association can be navigated to, drawn only when the other end cannot be.
pub fn end_look(aggregation: &str, navigable: bool, other_navigable: bool) -> (bool, Marker) {
    let marker = match aggregation {
        "shared" | "aggregate" => Marker::Diamond,
        "composite" => Marker::FilledDiamond,
        _ => Marker::None,
    };
    (
        navigable && !other_navigable && marker == Marker::None,
        marker,
    )
}

/// The label at an association end: the role name, with its visibility symbol unless public, then the
/// multiplicity.
pub fn end_label(visibility: &str, name: &str, multiplicity: &str) -> String {
    let mut parts = Vec::new();
    if !name.is_empty() {
        parts.push(if visibility.is_empty() || visibility == "+" {
            name.to_string()
        } else {
            format!("{visibility} {name}")
        });
    }
    if !multiplicity.is_empty() {
        parts.push(multiplicity.to_string());
    }
    parts.join(" ")
}

/// Transition text: `event [guard] / effect`.
pub fn transition_text(event: &str, guard: &str, effect: &str) -> String {
    let mut text = event.to_string();
    if !guard.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text += &format!("[{}]", guard.trim_matches(['[', ']']));
    }
    if !effect.is_empty() {
        text += &format!(" / {effect}");
    }
    text
}

/// A color as tools write it: `#RRGGBB` or a Java color name (`red`, `light_gray`...), quoted or not. `None`
/// when unset, malformed or the same color as one of `defaults`, which the Cardinal theme draws instead.
pub fn color(value: &str, defaults: &[&str]) -> Option<Color> {
    fn parse(value: &str) -> Option<Color> {
        let text = value.trim().trim_matches(['\'', '"']);
        let (red, green, blue) = match text.to_ascii_lowercase().as_str() {
            "black" => (0, 0, 0),
            "white" => (255, 255, 255),
            "red" => (255, 0, 0),
            "green" => (0, 255, 0),
            "blue" => (0, 0, 255),
            "yellow" => (255, 255, 0),
            "orange" => (255, 200, 0),
            "gray" | "grey" => (128, 128, 128),
            "lightgray" | "lightgrey" | "light_gray" => (192, 192, 192),
            "darkgray" | "darkgrey" | "dark_gray" => (64, 64, 64),
            "cyan" => (0, 255, 255),
            "magenta" => (255, 0, 255),
            "pink" => (255, 175, 175),
            _ if text.trim_start_matches('#').len() == 6 => return Color::from_hex(text),
            _ => return None,
        };
        Some(Color(red, green, blue, 255))
    }
    let color = parse(value)?;
    (!defaults.iter().any(|d| parse(d) == Some(color))).then_some(color)
}

/// The fills Astah gives new shapes (in `.asta` and `.axmz` files alike). Shapes left at them take the
/// Cardinal theme instead, so an import does not paint every box light yellow.
pub const ASTAH_DEFAULT_FILLS: [&str; 2] = ["#FFFFCC", "#FFFFFF"];

/// The crow's foot drawn at a relationship end with cardinality `text`.
pub fn crow(text: &str) -> Marker {
    match text.replace(' ', "").as_str() {
        "1" | "1..1" => Marker::MandatoryOne,
        "0..1" => Marker::ZeroOrOne,
        "1..*" | "1..n" => Marker::OneOrMany,
        "0..*" | "*" | "0..n" | "n" => Marker::ZeroOrMany,
        "" => Marker::None,
        _ => Marker::Many,
    }
}

/// The diagram kind a tool's diagram type names, such as `Class Diagram`, `UMLStatechartDiagram` or
/// `umldi:UMLUseCaseDiagram`; `None` when the name says nothing Cardinal draws differently.
pub fn kind_from_name(name: &str) -> Option<DiagramKind> {
    let text = name.to_ascii_lowercase().replace([' ', '_', '-'], "");
    let has = |s: &str| text.contains(s);
    let by_word = [
        ("usecase", DiagramKind::UseCase),
        ("sequence", DiagramKind::Sequence),
        ("state", DiagramKind::State),
        ("activity", DiagramKind::Activity),
        ("flowchart", DiagramKind::Flowchart),
        ("mindmap", DiagramKind::MindMap),
        ("dataflow", DiagramKind::Dfd),
        ("dfd", DiagramKind::Dfd),
    ];
    if let Some((_, kind)) = by_word.iter().find(|(word, _)| has(word)) {
        return Some(*kind);
    }
    if text == "erdiagram" || text.starts_with("er") && has("diagram") {
        return Some(DiagramKind::Logical);
    }
    let class_words = [
        "class",
        "object",
        "component",
        "deployment",
        "composite",
        "communication",
        "collaboration",
        "package",
        "profile",
        "requirementdiagram",
    ];
    class_words
        .iter()
        .any(|word| has(word))
        .then_some(DiagramKind::Class)
}

/// Whether `shape` is a class box, whose text is compartments.
pub fn is_class_shape(shape: &str) -> bool {
    cardinal_core::shapes::glyph(shape) == cardinal_core::shapes::Glyph::Class
}

/// Grows a shape so its text fits Cardinal's font: class boxes to their compartments, tables to their
/// columns, text boxes to their lines. Tools size boxes for their own fonts, so boxes only grow, and class
/// boxes and tables only in height.
pub fn fit(element: &mut Element) {
    if uml::is_class_box(element) {
        // The tool chose the width; growing it would cover the neighbours. Rows only add height.
        let (_, h) = uml::class_size(&element.text);
        element.bounds.h = element.bounds.h.max(h);
    }
    if let ElementKind::Table(table) = &element.kind {
        let (_, h) = cardinal_core::convert::estimate_table_size(&element.text, &table.fields);
        element.bounds.h = element.bounds.h.max(h);
    }
    if matches!(element.kind, ElementKind::Text) {
        fit_text(element);
    }
}

/// Grows a text element to the lines of its text: a box shorter than a line hides it.
pub fn fit_text(element: &mut Element) {
    let lines = element.text.lines().count().max(1) as f32;
    let widest = element
        .text
        .lines()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0) as f32;
    element.bounds.w = element.bounds.w.max(widest * 7.5 + 12.0);
    element.bounds.h = element.bounds.h.max(lines * 20.0 + 6.0);
}

/// Moves every element down by `factor` times its distance from the top, so boxes that grew to fit their
/// text (tables drawn with shorter rows by the tool) do not cover the ones below them. Sizes are kept.
pub fn spread(diagram: &mut Diagram, factor: f32) {
    if factor <= 1.01 {
        return;
    }
    let top = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_none())
        .map(|e| e.bounds.y)
        .fold(f32::INFINITY, f32::min);
    if !top.is_finite() {
        return;
    }
    for element in &mut diagram.elements {
        if let ElementKind::Line(line) = &mut element.kind {
            for point in &mut line.points {
                point.y = top + (point.y - top) * factor;
            }
        } else {
            element.bounds.y = top + (element.bounds.y - top) * factor;
        }
    }
}

/// The name under an icon-notation element (an interface lollipop), as a separate text. Returns the text.
pub fn icon_label(diagram: &mut Diagram, icon: ElementId, name: &str) -> Option<ElementId> {
    let rect = diagram.get(icon)?.bounds;
    if name.trim().is_empty() {
        return None;
    }
    let w = name.chars().count() as f32 * 7.5 + 12.0;
    Some(diagram.add(
        ElementKind::Text,
        Rect::new(rect.center().x - w / 2.0, rect.bottom() + 2.0, w, 22.0),
        name,
    ))
}

/// The note shape of a diagram of kind `kind`.
pub fn note_shape(kind: DiagramKind) -> &'static str {
    use cardinal_core::DiagramKind as K;
    match kind {
        K::Class => "uml_class_note",
        K::UseCase => "uml_use_case_note",
        K::Sequence => "uml_sequence_note",
        K::State => "uml_state_note",
        K::Activity | K::Flowchart => "flow_note",
        _ => "free_note",
    }
}

/// Whether Cardinal draws `shape` as a container that holds the elements placed on it.
pub fn is_container(shape: &str) -> bool {
    cardinal_core::shapes::glyph(shape).is_container()
}

/// The element of `diagram` under `point` that a line end there attaches to: the smallest non-line element whose
/// bounds, grown by `tolerance`, contain the point.
pub fn element_at(
    diagram: &Diagram,
    point: cardinal_core::Point,
    tolerance: f32,
) -> Option<ElementId> {
    diagram
        .elements
        .iter()
        .filter(|e| e.line().is_none())
        .filter(|e| {
            let rect = e.bounds;
            point.x >= rect.x - tolerance
                && point.x <= rect.right() + tolerance
                && point.y >= rect.y - tolerance
                && point.y <= rect.bottom() + tolerance
        })
        .min_by(|a, b| {
            (a.bounds.w * a.bounds.h)
                .partial_cmp(&(b.bounds.w * b.bounds.h))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|e| e.id)
}

/// Whether the diagram shape `shape` is drawn without text (pseudostates, bars, activations).
pub fn is_unlabelled(shape: &str) -> bool {
    shape.ends_with("_initial")
        || shape.ends_with("_initial_state")
        || shape.ends_with("_final")
        || shape.ends_with("_final_state")
        || shape.ends_with("fork_join")
        || shape == "uml_choice"
        || shape == "activity_decision"
        || shape == "uml_activation"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_take_names_and_skip_defaults() {
        assert_eq!(color("#ffffff", &["white"]), None);
        assert_eq!(color("'light_gray'", &[]), Some(Color(192, 192, 192, 255)));
        assert_eq!(
            color("#FF8000", &["#000000"]),
            Some(Color(255, 128, 0, 255))
        );
        assert_eq!(color("none", &[]), None);
    }

    #[test]
    fn multiplicities_follow_uml_defaults() {
        assert_eq!(multiplicity(Some("0"), Some("-1")), "0..*");
        assert_eq!(multiplicity(None, Some("*")), "1..*");
        assert_eq!(multiplicity(Some("1"), None), "");
        assert_eq!(multiplicity(Some("2"), Some("2")), "2");
    }
}
