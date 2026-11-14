//! Typed reads over Astah's object graph.
//!
//! Astah keeps a UML 1.4-style metamodel (`JP.co.esm.caddies.uml.*`): every element has an `id`, a `name`
//! (a `UName` whose `body` is the text), a `definition` (`UUninterpreted`, the description shown in the
//! property view), stereotypes and tagged values. Presentations (`JP.co.esm.caddies.jomt.jmodel.*`) carry the
//! geometry of what is drawn and point to their model element through `model`.

use cardinal_core::Point;
use cardinal_legacy::javaser::{Obj, Value};

/// Text held in a `UName`, `UUninterpreted` or `UExpression` style wrapper: the wrapper's `body` string.
pub fn body(o: Obj<'_>) -> Option<&str> {
    o.str_field("body")
}

/// The field `field` of `o` read as wrapped text (see [`body`]), or plain text when the field is a string.
pub fn text<'s>(o: Obj<'s>, field: &str) -> &'s str {
    if let Some(s) = o.str_field(field) {
        return s;
    }
    o.obj_field(field).and_then(body).unwrap_or("")
}

/// Name of a model element.
pub fn name<'s>(o: Obj<'s>) -> &'s str {
    text(o, "name")
}

/// Description of a model element, from its `definition`.
pub fn definition<'s>(o: Obj<'s>) -> &'s str {
    text(o, "definition")
}

/// The objects of the collection or array held in field `field`; empty when the field is null or missing.
pub fn list<'s>(o: Obj<'s>, field: &str) -> Vec<Obj<'s>> {
    let Some(l) = o.obj_field(field) else {
        return Vec::new();
    };
    objs(l)
}

/// The objects of collection or array `l`, skipping nulls and primitives.
pub fn objs(l: Obj) -> Vec<Obj> {
    l.list()
        .iter()
        .filter_map(Value::as_handle)
        .filter(|h| l.stream.class_name(*h).is_some())
        .map(|h| l.stream.obj(h))
        .collect()
}

/// The `label` of an enumeration-like value object in field `field` (`UVisibilityKind`, `UAggregationKind`...).
pub fn kind<'s>(o: Obj<'s>, field: &str) -> &'s str {
    o.obj_field(field)
        .and_then(|k| k.str_field("label"))
        .unwrap_or("")
}

/// The UML visibility symbol of an element: `+`, `-`, `#`, `~`, or an empty string when unknown.
pub fn visibility(o: Obj) -> &'static str {
    match kind(o, "visibility") {
        "public" => "+",
        "private" => "-",
        "protected" => "#",
        "package" => "~",
        _ => "",
    }
}

/// Names of the stereotypes applied to `o`, in order, skipping empty ones.
pub fn stereotypes<'s>(o: Obj<'s>) -> Vec<&'s str> {
    list(o, "stereotype")
        .into_iter()
        .map(name)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Tagged values of `o` as `(tag, value)` pairs, skipping ones without a tag.
pub fn tagged_values<'s>(o: Obj<'s>) -> Vec<(&'s str, &'s str)> {
    list(o, "taggedValue")
        .into_iter()
        .map(|t| (text(t, "tag"), text(t, "value")))
        .filter(|(t, _)| !t.is_empty())
        .collect()
}

/// One bound of a multiplicity range: the explicit text when Astah kept one, `*` for unbounded, `None` when unset.
fn bound(r: Obj, value: &str, int: &str) -> Option<String> {
    let s = r.str_field(value).unwrap_or("").trim();
    if !s.is_empty() {
        return Some(s.to_string());
    }
    match r.int_field(int)? {
        // Astah stores -100 for a bound that was never set and -1 for `*`.
        -100 => None,
        -1 => Some("*".into()),
        n => Some(n.to_string()),
    }
}

/// UML multiplicity text of the element in `o.multiplicity`, such as `1`, `0..*` or `1..2,5`, or empty when unset.
pub fn multiplicity(o: Obj) -> String {
    let Some(m) = o.obj_field("multiplicity") else {
        return String::new();
    };
    list(m, "multiplicityRange")
        .into_iter()
        .filter_map(|r| {
            let lo = bound(r, "lowerValue", "lower");
            let hi = bound(r, "upperValue", "upper");
            match (lo, hi) {
                (Some(l), Some(h)) if l == h => Some(l),
                (Some(l), Some(h)) => Some(format!("{l}..{h}")),
                (Some(x), None) | (None, Some(x)) => Some(x),
                (None, None) => None,
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Name of the type an attribute, parameter or association end refers to, or an empty string.
pub fn type_name(o: Obj<'_>) -> &str {
    o.obj_field("type").map(name).unwrap_or("")
}

/// A `Pnt2d` or `Vec2d` as a point.
///
/// Current Astah versions serialize `x` and `y` as fields; older ones leave the class without fields and
/// write the two doubles as custom data of the `Tpl2d` superclass.
pub fn point(o: Obj) -> Option<Point> {
    if let (Some(x), Some(y)) = (o.f64_field("x"), o.f64_field("y")) {
        return Some(Point::new(x as f32, y as f32));
    }
    let mut r = o.annotation_of("Tpl2d")?;
    let x = r.read_f64()?;
    let y = r.read_f64()?;
    (x.is_finite() && y.is_finite()).then(|| Point::new(x as f32, y as f32))
}

/// The points of the `Pnt2d[]` array held in field `field`.
pub fn points(o: Obj, field: &str) -> Vec<Point> {
    list(o, field).into_iter().filter_map(point).collect()
}

/// Value of `key` in the `styleMap` of `o`, a `HashMap` of strings.
pub fn style<'s>(o: Obj<'s>, key: &str) -> Option<&'s str> {
    let m = o.obj_field("styleMap")?;
    m.map_entries().into_iter().find_map(|(k, v)| {
        (o.stream.str(&k) == Some(key))
            .then(|| o.stream.str(&v))
            .flatten()
    })
}
