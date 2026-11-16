//! Typed reads over Astah's object graph.
//!
//! Astah keeps a UML 1.4-style metamodel (`JP.co.esm.caddies.uml.*`): every element has an `id`, a `name`
//! (a `UName` whose `body` is the text), a `definition` (`UUninterpreted`, the description shown in the
//! property view), stereotypes and tagged values. Presentations (`JP.co.esm.caddies.jomt.jmodel.*`) carry the
//! geometry of what is drawn and point to their model element through `model`.

use cardinal_core::Point;
use cardinal_readers::javaser::{Obj, Value};

/// Text held in a `UName`, `UUninterpreted` or `UExpression` style wrapper: the wrapper's `body` string.
pub fn body(object: Obj<'_>) -> Option<&str> {
    object.str_field("body")
}

/// The field `field` of `object` read as wrapped text (see [`body`]), or plain text when the field is a string.
pub fn text<'s>(object: Obj<'s>, field: &str) -> &'s str {
    if let Some(text) = object.str_field(field) {
        return text;
    }
    object.obj_field(field).and_then(body).unwrap_or("")
}

pub fn name<'s>(object: Obj<'s>) -> &'s str {
    text(object, "name")
}

/// Description of a model element, from its `definition`.
pub fn definition<'s>(object: Obj<'s>) -> &'s str {
    text(object, "definition")
}

/// The objects of the collection or array held in field `field`; empty when the field is null or missing.
pub fn list<'s>(object: Obj<'s>, field: &str) -> Vec<Obj<'s>> {
    let Some(collection) = object.obj_field(field) else {
        return Vec::new();
    };
    objs(collection)
}

/// The objects of collection or array `object`, skipping nulls and primitives.
pub fn objs(object: Obj) -> Vec<Obj> {
    object
        .list()
        .iter()
        .filter_map(Value::as_handle)
        .filter(|h| object.stream.class_name(*h).is_some())
        .map(|h| object.stream.obj(h))
        .collect()
}

/// The `label` of an enumeration-like value object in field `field` (`UVisibilityKind`, `UAggregationKind`...).
pub fn kind<'s>(object: Obj<'s>, field: &str) -> &'s str {
    object
        .obj_field(field)
        .and_then(|k| k.str_field("label"))
        .unwrap_or("")
}

/// The UML visibility symbol of an element: `+`, `-`, `#`, `~`, or an empty string when unknown.
pub fn visibility(object: Obj) -> &'static str {
    cardinal_uml::build::visibility(kind(object, "visibility"))
}

/// Names of the stereotypes applied to `object`, in order, skipping empty ones.
pub fn stereotypes<'s>(object: Obj<'s>) -> Vec<&'s str> {
    list(object, "stereotype")
        .into_iter()
        .map(name)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Tagged values of `object` as `(tag, value)` pairs, skipping ones without a tag.
pub fn tagged_values<'s>(object: Obj<'s>) -> Vec<(&'s str, &'s str)> {
    list(object, "taggedValue")
        .into_iter()
        .map(|t| (text(t, "tag"), text(t, "value")))
        .filter(|(t, _)| !t.is_empty())
        .collect()
}

/// One bound of a multiplicity range: the explicit text when Astah kept one, `*` for unbounded, `None` when unset.
fn bound(object: Obj, value: &str, int: &str) -> Option<String> {
    let text = object.str_field(value).unwrap_or("").trim();
    if !text.is_empty() {
        return Some(text.to_string());
    }
    match object.int_field(int)? {
        // Astah stores -100 for a bound that was never set and -1 for `*`.
        -100 => None,
        -1 => Some("*".into()),
        n => Some(n.to_string()),
    }
}

/// UML multiplicity text of the element in `object.multiplicity`, such as `1`, `0..*` or `1..2,5`, or empty when unset.
pub fn multiplicity(object: Obj) -> String {
    let Some(uml_multiplicity) = object.obj_field("multiplicity") else {
        return String::new();
    };
    cardinal_uml::build::multiplicity_ranges(
        list(uml_multiplicity, "multiplicityRange")
            .into_iter()
            .map(|range| {
                let lo = bound(range, "lowerValue", "lower");
                let hi = bound(range, "upperValue", "upper");
                cardinal_uml::build::multiplicity(lo.as_deref(), hi.as_deref())
            }),
    )
}

/// Name of the type an attribute, parameter or association end refers to, or an empty string.
pub fn type_name(object: Obj<'_>) -> &str {
    object.obj_field("type").map(name).unwrap_or("")
}

/// A `Pnt2d` or `Vec2d` as a point.
///
/// Current Astah versions serialize `x` and `y` as fields; older ones leave the class without fields and
/// write the two doubles as custom data of the `Tpl2d` superclass.
pub fn point(object: Obj) -> Option<Point> {
    if let (Some(x), Some(y)) = (object.f64_field("x"), object.f64_field("y")) {
        return Some(Point::new(x as f32, y as f32));
    }
    let mut reader = object.annotation_of("Tpl2d")?;
    let x = reader.read_f64()?;
    let y = reader.read_f64()?;
    (x.is_finite() && y.is_finite()).then(|| Point::new(x as f32, y as f32))
}

/// The points of the `Pnt2d[]` array held in field `field`.
pub fn points(object: Obj, field: &str) -> Vec<Point> {
    list(object, field).into_iter().filter_map(point).collect()
}

/// Value of `key` in the `styleMap` of `object`, a `HashMap` of strings.
pub fn style<'s>(object: Obj<'s>, key: &str) -> Option<&'s str> {
    let style_map = object.obj_field("styleMap")?;
    style_map.map_entries().into_iter().find_map(|(k, v)| {
        (object.stream.str(&k) == Some(key))
            .then(|| object.stream.str(&v))
            .flatten()
    })
}
