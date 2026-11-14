//! Pieces shared by the importers: UML text forms, colors, sizes and crow's feet.

use cardinal_core::uml::{self, SEPARATOR};
use cardinal_core::{Color, Diagram, Element, ElementId, ElementKind, Marker, Rect};

/// The UML symbol of a visibility name (`public`, `private`...), or empty when unknown.
pub fn visibility(v: &str) -> &'static str {
    match v.to_ascii_lowercase().as_str() {
        "public" => "+",
        "private" => "-",
        "protected" => "#",
        "package" => "~",
        _ => "",
    }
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
    for c in compartments.iter().flatten() {
        lines.push(SEPARATOR.to_string());
        lines.extend(c.iter().cloned());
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

/// A `#RRGGBB` color, or `None` when unset, malformed or one of `defaults`.
pub fn color(s: &str, defaults: &[&str]) -> Option<Color> {
    let s = s.trim();
    if defaults.iter().any(|d| s.eq_ignore_ascii_case(d)) {
        return None;
    }
    let h = s.trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color((v >> 16) as u8, (v >> 8) as u8, v as u8, 255))
}

/// The crow's foot drawn at a relationship end with cardinality `m`.
pub fn crow(m: &str) -> Marker {
    match m.replace(' ', "").as_str() {
        "1" | "1..1" => Marker::MandatoryOne,
        "0..1" => Marker::ZeroOrOne,
        "1..*" | "1..n" => Marker::OneOrMany,
        "0..*" | "*" | "0..n" | "n" => Marker::ZeroOrMany,
        "" => Marker::None,
        _ => Marker::Many,
    }
}

/// Grows a shape so its text fits Cardinal's font: class boxes to their compartments, tables to their
/// columns, text boxes to their lines. Tools size boxes for their own fonts, so boxes only grow, and class
/// boxes and tables only in height.
pub fn fit(e: &mut Element) {
    if uml::is_class_box(e) {
        // The tool chose the width; growing it would cover the neighbours. Rows only add height.
        let (_, h) = uml::class_size(&e.text);
        e.bounds.h = e.bounds.h.max(h);
    }
    if let ElementKind::Table(t) = &e.kind {
        let (_, h) = cardinal_core::convert::estimate_table_size(&e.text, &t.fields);
        e.bounds.h = e.bounds.h.max(h);
    }
    if matches!(e.kind, ElementKind::Text) {
        let lines = e.text.lines().count().max(1) as f32;
        let widest = e.text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
        e.bounds.w = e.bounds.w.max(widest * 7.5 + 12.0);
        e.bounds.h = e.bounds.h.max(lines * 20.0 + 6.0);
    }
}

/// Moves every element down by `factor` times its distance from the top, so boxes that grew to fit their
/// text (tables drawn with shorter rows by the tool) do not cover the ones below them. Sizes are kept.
pub fn spread(d: &mut Diagram, factor: f32) {
    if factor <= 1.01 {
        return;
    }
    let top = d
        .elements
        .iter()
        .filter(|e| e.line().is_none())
        .map(|e| e.bounds.y)
        .fold(f32::INFINITY, f32::min);
    if !top.is_finite() {
        return;
    }
    for e in &mut d.elements {
        if let ElementKind::Line(l) = &mut e.kind {
            for p in &mut l.points {
                p.y = top + (p.y - top) * factor;
            }
        } else {
            e.bounds.y = top + (e.bounds.y - top) * factor;
        }
    }
}

/// The name under an icon-notation element (an interface lollipop), as a separate text.
pub fn icon_label(d: &mut Diagram, icon: ElementId, name: &str) {
    let Some(r) = d.get(icon).map(|e| e.bounds) else {
        return;
    };
    if name.trim().is_empty() {
        return;
    }
    let w = name.chars().count() as f32 * 7.5 + 12.0;
    d.add(
        ElementKind::Text,
        Rect::new(r.center().x - w / 2.0, r.bottom() + 2.0, w, 22.0),
        name,
    );
}

/// The note shape of a diagram of kind `kind`.
pub fn note_shape(kind: cardinal_core::DiagramKind) -> &'static str {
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
    cardinal_core::shapes::def(shape).is_some_and(|d| d.glyph.is_container())
}

/// The element of `d` under `p` that a line end there attaches to: the smallest non-line element whose
/// bounds, grown by `tolerance`, contain the point.
pub fn element_at(d: &Diagram, p: cardinal_core::Point, tolerance: f32) -> Option<ElementId> {
    d.elements
        .iter()
        .filter(|e| e.line().is_none())
        .filter(|e| {
            let r = e.bounds;
            p.x >= r.x - tolerance
                && p.x <= r.right() + tolerance
                && p.y >= r.y - tolerance
                && p.y <= r.bottom() + tolerance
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
    fn class_text_hides_missing_compartments() {
        assert_eq!(
            class_text(&["entity"], "User", &[Some(vec!["- id: Int".into()]), None]),
            "«entity»\nUser\n--\n- id: Int"
        );
    }

    #[test]
    fn colors_skip_defaults() {
        assert_eq!(color("#ffffff", &["#FFFFFF"]), None);
        assert_eq!(color("#FF8000", &[]), Some(Color(255, 128, 0, 255)));
    }
}
