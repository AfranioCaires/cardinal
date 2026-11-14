//! The text of a class box, built from a classifier and the display options of its presentation.
//!
//! Cardinal keeps a class box as compartments of plain lines separated by `--` (see
//! [`cardinal_core::uml::compartments`]): stereotypes and the name, then attributes, then operations. Astah decides
//! per presentation which compartments and which parts of each member are shown, and the diagram's `styleMap`
//! can hide a compartment for every box; both are honored so a box reads as it did in Astah.

use cardinal_core::uml::SEPARATOR;
use cardinal_legacy::javaser::Obj;

use crate::model::{self, kind, list, multiplicity, name, stereotypes, type_name, visibility};

/// What a presentation shows of its classifier's members.
struct Show {
    attributes: bool,
    operations: bool,
    literals: bool,
    visibility: bool,
    attribute_type: bool,
    initial_value: bool,
    parameters: bool,
    parameter_type: bool,
    return_type: bool,
    stereotypes: bool,
}

/// A boolean display option: the presentation field when present, otherwise `default`.
fn flag(p: Obj, field: &str, default: bool) -> bool {
    p.bool_field(field).unwrap_or(default)
}

/// A boolean diagram-wide display option from the diagram's `styleMap`.
fn diagram_flag(diagram: Obj, key: &str, default: bool) -> bool {
    model::style(diagram, key).map_or(default, |v| v == "true")
}

impl Show {
    fn of(p: Obj, diagram: Obj) -> Self {
        Self {
            attributes: flag(p, "allAttributeVisibility", true)
                && diagram_flag(diagram, "attribute.compartment.visibility", true),
            operations: flag(p, "allOperationVisibility", true)
                && diagram_flag(diagram, "operation.compartment.visibility", true),
            literals: flag(p, "allEnumerationLiteralVisibility", true)
                && diagram_flag(diagram, "enum.literal.compartment.visibility", true),
            visibility: flag(p, "visibilityKindVisibility", true),
            attribute_type: flag(p, "attributeTypeVisibility", true)
                && diagram_flag(diagram, "attribute.type.visibility", true),
            initial_value: flag(p, "attributeInitValueVisibility", true)
                && diagram_flag(diagram, "attribute.initial.value.visibility", true),
            parameters: flag(p, "parameterVisibility", true),
            parameter_type: flag(p, "parameterTypeVisibility", true)
                && diagram_flag(diagram, "operation.parameter.type.visibility", true),
            return_type: flag(p, "returnTypeVisibility", true)
                && diagram_flag(diagram, "operation.return.type.visibility", true),
            stereotypes: flag(p, "stereotypeVisibility", true)
                && diagram_flag(diagram, "class.stereotype.visibility", true),
        }
    }
}

/// Whether the diagram shows members with visibility `v` (`+`, `-`, `#`, `~`) of the given feature kind (`attribute` or `operation`).
fn visible(diagram: Obj, feature: &str, v: &str) -> bool {
    let level = match v {
        "+" => "public",
        "-" => "private",
        "#" => "protected",
        "~" => "package",
        _ => return true,
    };
    diagram_flag(diagram, &format!("{level}.{feature}.visibility"), true)
}

/// Ids of the members this presentation hides one by one (`invisibleFeatures`).
fn hidden(p: Obj<'_>) -> Vec<&str> {
    list(p, "invisibleFeatures")
        .into_iter()
        .filter_map(|f| f.str_field("id"))
        .collect()
}

/// `«a, b»` for the stereotypes of a member, or empty.
fn member_stereotypes(o: Obj) -> String {
    let s = stereotypes(o);
    if s.is_empty() {
        String::new()
    } else {
        format!("«{}» ", s.join(", "))
    }
}

fn is_static(o: Obj) -> bool {
    kind(o, "ownerScope") == "classifier"
}

/// One attribute line, such as `- id: Int [0..1] = 0`. Class-scope members get UML's `{static}` modifier,
/// since plain text cannot be underlined.
fn attribute(a: Obj, show: &Show) -> String {
    let mut s = String::new();
    if show.stereotypes {
        s += &member_stereotypes(a);
    }
    if show.visibility {
        let v = visibility(a);
        if !v.is_empty() {
            s += v;
            s.push(' ');
        }
    }
    s += name(a);
    let t = type_name(a);
    if show.attribute_type && !t.is_empty() {
        s += ": ";
        s += t;
    }
    let m = multiplicity(a);
    if !m.is_empty() && m != "1" {
        s += &format!(" [{m}]");
    }
    let init = model::text(a, "initialValue");
    if show.initial_value && !init.trim().is_empty() {
        s += " = ";
        s += init.trim();
    }
    if is_static(a) {
        s += " {static}";
    }
    if kind(a, "changeable") == "frozen" {
        s += " {readOnly}";
    }
    s
}

/// One operation line, such as `+ total(items: List): Money`. Abstract operations get `{abstract}`.
fn operation(o: Obj, show: &Show) -> String {
    let mut s = String::new();
    if show.stereotypes {
        s += &member_stereotypes(o);
    }
    if show.visibility {
        let v = visibility(o);
        if !v.is_empty() {
            s += v;
            s.push(' ');
        }
    }
    s += name(o);
    let params = list(o, "parameter");
    let (ret, args): (Vec<Obj>, Vec<Obj>) = params
        .into_iter()
        .partition(|p| kind(*p, "kind") == "return");
    let args: Vec<String> = if show.parameters {
        args.into_iter()
            .map(|p| {
                let dir = match kind(p, "kind") {
                    "out" => "out ",
                    "inout" => "inout ",
                    _ => "",
                };
                let t = type_name(p);
                if show.parameter_type && !t.is_empty() {
                    format!("{dir}{}: {t}", name(p))
                } else {
                    format!("{dir}{}", name(p))
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    s += &format!("({})", args.join(", "));
    let r = ret.first().map(|p| type_name(*p)).unwrap_or("");
    if show.return_type && !r.is_empty() && r != "void" {
        s += ": ";
        s += r;
    }
    if o.bool_field("isAbst") == Some(true) {
        s += " {abstract}";
    }
    if is_static(o) {
        s += " {static}";
    }
    s
}

/// Whether classifier `c` is an enumeration, which lists its literals instead of attributes.
pub fn is_enumeration(c: Obj) -> bool {
    stereotypes(c)
        .iter()
        .any(|s| s.eq_ignore_ascii_case("enumeration"))
}

/// Text of the class box presentation `p` of classifier `c` in `diagram`.
pub fn text(c: Obj, p: Obj, diagram: Obj) -> String {
    let show = Show::of(p, diagram);
    let hidden = hidden(p);
    let shown = |f: &Obj| f.str_field("id").is_none_or(|id| !hidden.contains(&id));
    let mut lines: Vec<String> = Vec::new();
    if show.stereotypes {
        lines.extend(stereotypes(c).iter().map(|s| format!("«{s}»")));
    }
    lines.push(name(c).to_string());
    let features = list(c, "structuralFeature");
    let mut compartments: Vec<Vec<String>> = Vec::new();
    if is_enumeration(c) {
        // Astah keeps enumeration literals as attributes of the enumeration (typed `int`).
        let literals: Vec<String> = list(c, "enumerationLiteral")
            .into_iter()
            .chain(features.iter().copied().filter(|f| f.is_a("UAttributeImp")))
            .filter(shown)
            .map(|l| name(l).to_string())
            .collect();
        if show.literals {
            compartments.push(literals);
        }
    } else if show.attributes {
        compartments.push(
            features
                .iter()
                .filter(|a| shown(a) && visible(diagram, "attribute", visibility(**a)))
                .map(|a| attribute(*a, &show))
                .collect(),
        );
    }
    if show.operations {
        compartments.push(
            list(c, "behavioralFeature")
                .into_iter()
                .filter(|o| shown(o) && visible(diagram, "operation", visibility(*o)))
                .map(|o| operation(o, &show))
                .collect(),
        );
    }
    // Empty compartments stay, as Astah draws them.
    for c in compartments {
        lines.push(SEPARATOR.to_string());
        lines.extend(c);
    }
    lines.join("\n")
}
