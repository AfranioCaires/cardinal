//! The text of a class box, built from a classifier and the display options of its presentation.
//!
//! Cardinal keeps a class box as compartments of plain lines separated by `--` (see
//! [`cardinal_core::uml::compartments`]): stereotypes and the name, then attributes, then operations. Astah decides
//! per presentation which compartments and which parts of each member are shown, and the diagram's `styleMap`
//! can hide a compartment for every box; both are honored so a box reads as it did in Astah.

use cardinal_core::uml::SEPARATOR;
use cardinal_readers::javaser::Obj;
use cardinal_uml::build;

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
fn flag(object: Obj, field: &str, default: bool) -> bool {
    object.bool_field(field).unwrap_or(default)
}

/// A boolean diagram-wide display option from the diagram's `styleMap`.
fn diagram_flag(diagram: Obj, key: &str, default: bool) -> bool {
    model::style(diagram, key).map_or(default, |v| v == "true")
}

impl Show {
    fn of(object: Obj, diagram: Obj) -> Self {
        Self {
            attributes: flag(object, "allAttributeVisibility", true)
                && diagram_flag(diagram, "attribute.compartment.visibility", true),
            operations: flag(object, "allOperationVisibility", true)
                && diagram_flag(diagram, "operation.compartment.visibility", true),
            literals: flag(object, "allEnumerationLiteralVisibility", true)
                && diagram_flag(diagram, "enum.literal.compartment.visibility", true),
            visibility: flag(object, "visibilityKindVisibility", true),
            attribute_type: flag(object, "attributeTypeVisibility", true)
                && diagram_flag(diagram, "attribute.type.visibility", true),
            initial_value: flag(object, "attributeInitValueVisibility", true)
                && diagram_flag(diagram, "attribute.initial.value.visibility", true),
            parameters: flag(object, "parameterVisibility", true),
            parameter_type: flag(object, "parameterTypeVisibility", true)
                && diagram_flag(diagram, "operation.parameter.type.visibility", true),
            return_type: flag(object, "returnTypeVisibility", true)
                && diagram_flag(diagram, "operation.return.type.visibility", true),
            stereotypes: flag(object, "stereotypeVisibility", true)
                && diagram_flag(diagram, "class.stereotype.visibility", true),
        }
    }
}

/// Whether the diagram shows members with visibility `text` (`+`, `-`, `#`, `~`) of the given feature kind (`attribute` or `operation`).
fn visible(diagram: Obj, feature: &str, text: &str) -> bool {
    let Some(level) = build::visibility_name(text) else {
        return true;
    };
    diagram_flag(diagram, &format!("{level}.{feature}.visibility"), true)
}

/// Ids of the members this presentation hides one by one (`invisibleFeatures`).
fn hidden(object: Obj<'_>) -> Vec<&str> {
    list(object, "invisibleFeatures")
        .into_iter()
        .filter_map(|f| f.str_field("id"))
        .collect()
}

fn is_static(object: Obj) -> bool {
    kind(object, "ownerScope") == "classifier"
}

/// What `show` lets a member line show of a part.
fn shown(on: bool, part: &str) -> &str {
    if on {
        part
    } else {
        ""
    }
}

/// One attribute line, such as `- id: Int [0..1] = 0`.
fn attribute(object: Obj, show: &Show) -> String {
    let stereotypes = stereotypes(object).join(", ");
    build::attribute_text(&build::Attribute {
        stereotypes: shown(show.stereotypes, &stereotypes),
        visibility: shown(show.visibility, visibility(object)),
        derived: false,
        name: name(object),
        type_name: shown(show.attribute_type, type_name(object)),
        multiplicity: &multiplicity(object),
        default: shown(
            show.initial_value,
            model::text(object, "initialValue").trim(),
        ),
        is_static: is_static(object),
        read_only: kind(object, "changeable") == "frozen",
    })
}

/// One operation line, such as `+ total(items: List): Money`.
fn operation(object: Obj, show: &Show) -> String {
    let stereotypes = stereotypes(object).join(", ");
    let (ret, args): (Vec<Obj>, Vec<Obj>) = list(object, "parameter")
        .into_iter()
        .partition(|p| kind(*p, "kind") == "return");
    let parameters = if show.parameters {
        args.into_iter()
            .map(|p| build::Parameter {
                direction: kind(p, "kind"),
                name: name(p),
                type_name: shown(show.parameter_type, type_name(p)),
            })
            .collect()
    } else {
        Vec::new()
    };
    let text = ret.first().map(|p| type_name(*p)).unwrap_or("");
    build::operation_text(&build::Operation {
        stereotypes: shown(show.stereotypes, &stereotypes),
        visibility: shown(show.visibility, visibility(object)),
        name: name(object),
        parameters,
        return_type: shown(show.return_type && text != "void", text),
        is_abstract: object.bool_field("isAbst") == Some(true),
        is_static: is_static(object),
    })
}

/// Whether classifier `object` is an enumeration, which lists its literals instead of attributes.
pub fn is_enumeration(object: Obj) -> bool {
    stereotypes(object)
        .iter()
        .any(|s| s.eq_ignore_ascii_case("enumeration"))
}

/// Text of the class box presentation `object` of `classifier` in `diagram`.
pub fn text(classifier: Obj, object: Obj, diagram: Obj) -> String {
    let show = Show::of(object, diagram);
    let hidden = hidden(object);
    let shown = |f: &Obj| f.str_field("id").is_none_or(|id| !hidden.contains(&id));
    let mut lines: Vec<String> = Vec::new();
    if show.stereotypes {
        lines.extend(stereotypes(classifier).iter().map(|s| format!("«{s}»")));
    }
    lines.push(name(classifier).to_string());
    let features = list(classifier, "structuralFeature");
    let mut compartments: Vec<Vec<String>> = Vec::new();
    if is_enumeration(classifier) {
        // Astah keeps enumeration literals as attributes of the enumeration (typed `int`).
        let literals: Vec<String> = list(classifier, "enumerationLiteral")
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
            list(classifier, "behavioralFeature")
                .into_iter()
                .filter(|o| shown(o) && visible(diagram, "operation", visibility(*o)))
                .map(|o| operation(o, &show))
                .collect(),
        );
    }
    // Empty compartments stay, as Astah draws them.
    for compartment in compartments {
        lines.push(SEPARATOR.to_string());
        lines.extend(compartment);
    }
    lines.join("\n")
}
