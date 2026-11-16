//! UMLet diagrams (`.uxf`).
//!
//! A `.uxf` file is an XML `<diagram>` with a `<zoom_level>` (10 is 100 %) and a flat list of `<element>`s.
//! Each element names its kind in `<id>` (`UMLClass`, `Relation`...; files from before UMLet 14 use
//! `<type>com.baselet.element.old.element.Class</type>` instead), its box in `<coordinates>` at the saved
//! zoom, and everything else in `<panel_attributes>`: the text the user typed, where lines like `bg=red`,
//! `lt=<<-` or `m1=0..*` are properties and `--` separates compartments.
//!
//! Relations are not bound to elements in the file: `<additional_attributes>` holds their points relative to
//! the relation's box, and UMLet attaches an end to the element whose border it lies on. The same is done
//! here by position.

use std::collections::HashMap;

use cardinal_core::uml::{self, SEPARATOR};
use cardinal_core::{Diagram, DiagramKind, ElementKind, Line, Marker, Point, Rect};
use cardinal_i18n::tr;
use cardinal_readers::text::decode_text;
use cardinal_readers::xml::{self, XmlNode};

use crate::build;
use crate::{keys, Error, Import, Page};

/// Whether `bytes` is a UMLet diagram.
pub fn looks_like(bytes: &[u8]) -> bool {
    let head = cardinal_readers::text::head(bytes, 600);
    head.contains("<diagram")
        && (head.contains("program=\"umlet\"") || head.contains("<zoom_level>"))
}

/// Reads a UMLet diagram as a single page.
pub fn read(bytes: &[u8]) -> Result<Import, Error> {
    let text = decode_text(bytes);
    let doc = xml::parse(&text)?;
    let root = doc.child("diagram").ok_or(Error::Empty)?;
    let zoom: f32 = root
        .child("zoom_level")
        .and_then(|z| z.text.trim().parse().ok())
        .filter(|z: &f32| *z > 0.0)
        .unwrap_or(10.0);
    let scale = 10.0 / zoom;
    let items: Vec<Item> = root
        .children_named("element")
        .filter_map(|e| Item::of(e, scale))
        .collect();
    if items.is_empty() {
        return Err(Error::Empty);
    }
    let mut warnings = Vec::new();
    let diagram = convert(&items, scale, &mut warnings);
    let page = Page {
        name: String::new(),
        diagram,
    };
    Import::of(vec![page], warnings)
}

/// One `<element>` of the file.
struct Item {
    /// `UMLClass`, `Relation`... with the package of old files removed.
    kind: String,
    bounds: Rect,
    /// Lines of the panel that are not properties.
    lines: Vec<String>,
    props: Vec<(String, String)>,
    /// Relation points, absolute.
    points: Vec<Point>,
    custom: bool,
}

/// Panel properties: `key=value` lines that set how an element looks instead of what it says.
const PROPS: &[&str] = &[
    "bg",
    "fg",
    "lt",
    "lw",
    "m1",
    "m2",
    "r1",
    "r2",
    "q1",
    "q2",
    "p1",
    "p2",
    "type",
    "halign",
    "valign",
    "style",
    "layer",
    "group",
    "transparency",
    "fontsize",
    "fontfamily",
    "symbol",
    "m1pos",
    "m2pos",
    "r1pos",
    "r2pos",
    "customelement",
    "title",
    "obj",
    "autoTick",
    "overrideIds",
    "tick",
    "on",
    "off",
    "destroy",
    "stateInvariant",
    "coregionStart",
    "coregionEnd",
    "combinedFragment",
    "continuation",
    "ref",
    "desc",
    "colors",
    "_umletcode",
    "elementstyle",
    "template",
];

impl Item {
    fn of(element: &XmlNode, scale: f32) -> Option<Item> {
        let raw = element
            .child("id")
            .or_else(|| element.child("type"))
            .map(|n| n.text.trim().to_string())?;
        let kind = raw.rsplit('.').next().unwrap_or(&raw).to_string();
        let node = element.child("coordinates")?;
        let number = |k: &str| {
            node.child(k)
                .and_then(|v| v.text.trim().parse::<f32>().ok())
        };
        let bounds = Rect::new(
            number("x")? * scale,
            number("y")? * scale,
            number("w")? * scale,
            number("h")? * scale,
        );
        let panel = element
            .child("panel_attributes")
            .map(|p| p.text.as_str())
            .unwrap_or("");
        let mut lines = Vec::new();
        let mut props = Vec::new();
        let mut custom = false;
        for line in panel.lines() {
            let text = line.trim_end();
            if text.trim_start().starts_with("//") {
                continue;
            }
            if let Some((k, v)) = text.split_once('=') {
                let k = k.trim();
                // The drawing code of a custom element follows this line.
                if k == "customelement" {
                    custom = true;
                    break;
                }
                if PROPS.contains(&k) {
                    props.push((k.to_string(), v.trim().to_string()));
                    continue;
                }
            }
            lines.push(text.to_string());
        }
        // A custom element keeps its Java drawing code after the text; only the text is kept.
        if let Some(code) = element
            .child("custom_code")
            .or_else(|| element.child("customcode"))
        {
            custom = !code.text.trim().is_empty();
        }
        if props
            .iter()
            .any(|(k, _)| k == "customelement" || k == "_umletcode")
        {
            custom = true;
        }
        // UMLet 14 elements can draw with commands (`drawArc(...)`) and script around them; that is drawing,
        // not text.
        let is_draw = |line: &str| {
            let text = line.trim_start();
            text.starts_with("draw")
                && text[4..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase())
                && text.contains('(')
        };
        if lines.iter().any(|l| is_draw(l)) {
            custom = true;
            let is_code = |line: &str| {
                let text = line.trim_start();
                is_draw(line)
                    || ["var ", "for ", "for(", "if ", "if(", "else", "}", "{", "/"]
                        .iter()
                        .any(|p| text.starts_with(p))
                    || text.ends_with(';')
            };
            lines.retain(|l| !is_code(l));
        }
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        while lines.first().is_some_and(|l| l.trim().is_empty()) {
            lines.remove(0);
        }
        let nums: Vec<f32> = element
            .child("additional_attributes")
            .map(|a| {
                a.text
                    .split(';')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect()
            })
            .unwrap_or_default();
        let points = nums
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| Point::new(bounds.x + p[0], bounds.y + p[1]))
            .collect();
        Some(Item {
            kind,
            bounds,
            lines,
            props,
            points,
            custom,
        })
    }

    fn prop(&self, text: &str) -> &str {
        self.props
            .iter()
            .find(|(p, _)| p == text)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    }

    /// The lines as shown, with UMLet's `<<stereotype>>` written `«stereotype»`.
    fn shown(&self) -> Vec<String> {
        self.lines
            .iter()
            .map(|l| l.replace("<<", "«").replace(">>", "»"))
            .collect()
    }

    fn text(&self) -> String {
        self.shown().join("\n")
    }
}

/// The kind of diagram the elements make up; UMLet files do not say.
fn kind_of(items: &[Item]) -> DiagramKind {
    let has = |k: &str| items.iter().any(|i| i.kind == k);
    let special = |t: &str| {
        items
            .iter()
            .any(|i| i.kind == "UMLSpecialState" && i.prop("type") == t)
    };
    if has("UMLSequenceAllInOne") {
        DiagramKind::Sequence
    } else if has("UMLUseCase") || (has("UMLActor") && !has("UMLClass")) {
        DiagramKind::UseCase
    } else if has("UMLSyncBarHorizontal")
        || has("UMLSyncBarVertical")
        || special("flow_final")
        || special("sender")
        || special("receiver")
    {
        DiagramKind::Activity
    } else if has("UMLState") || has("UMLSpecialState") {
        DiagramKind::State
    } else if has("UMLClass") || has("UMLPackage") || has("UMLInterface") || has("UMLObject") {
        DiagramKind::Class
    } else {
        DiagramKind::Free
    }
}

/// What an element becomes.
enum Node {
    Shape(&'static str, String),
    Text(String),
    Icon(String),
    Sequence,
    Skip,
}

/// The text of a class box: stereotype lines, the name without UMLet's markup (`/abstract/`, `_object_`,
/// `*bold*`), then the compartments.
fn class_text(lines: &[String]) -> (String, bool) {
    let mut abstract_ = false;
    let mut out = Vec::new();
    let mut named = false;
    for line in lines {
        let trimmed = line.trim();
        if !named && !trimmed.is_empty() && !trimmed.starts_with('«') && trimmed != SEPARATOR {
            let mut text = trimmed.to_string();
            if text.len() > 2 && text.starts_with('/') && text.ends_with('/') {
                abstract_ = true;
                text = text[1..text.len() - 1].to_string();
            }
            text = text.trim_matches(['_', '*']).to_string();
            out.push(text);
            named = true;
            continue;
        }
        out.push(if trimmed == SEPARATOR {
            SEPARATOR.to_string()
        } else {
            line.clone()
        });
    }
    (out.join("\n"), abstract_)
}

fn node_for(kind: DiagramKind, it: &Item) -> Node {
    let text = it.text();
    let lines = it.shown();
    match it.kind.as_str() {
        "Relation" => Node::Skip,
        "UMLClass" | "Class" | "UMLObject" => {
            let (body, abstract_) = class_text(&lines);
            let shape = if body.contains("«interface»") {
                "uml_interface"
            } else if body.contains("«enumeration»") || body.contains("«enum»") {
                "uml_enumeration"
            } else if abstract_ {
                "uml_abstract_class"
            } else {
                "uml_class"
            };
            Node::Shape(shape, body)
        }
        "UMLGeneric" | "Generic" => match it.prop("symbol") {
            "component" => Node::Shape("free_component", text.replace("--\n", "")),
            "artifact" => Node::Shape("free_document", text),
            _ if lines.iter().any(|l| l.trim() == SEPARATOR) => {
                Node::Shape("uml_class", class_text(&lines).0)
            }
            _ => Node::Shape("free_rectangle", text),
        },
        "UMLUseCase" | "UseCase" => Node::Shape("uml_use_case", text),
        "UMLActor" | "Actor" => Node::Shape("uml_actor", text),
        "UMLNote" | "Note" => Node::Shape(build::note_shape(kind), text),
        "UMLPackage" | "Package" => Node::Shape(
            "uml_package",
            lines
                .iter()
                .filter(|l| l.trim() != SEPARATOR)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        "UMLFrame" | "Frame" => Node::Shape("uml_fragment", text),
        "UMLState" | "State" => Node::Shape(
            if kind == DiagramKind::Activity {
                "activity_action"
            } else {
                "uml_state"
            },
            lines
                .iter()
                .filter(|l| l.trim() != SEPARATOR)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        "UMLSpecialState" | "SpecialState" => {
            let activity = kind == DiagramKind::Activity;
            let pick = |a: &'static str, s: &'static str| if activity { a } else { s };
            match it.prop("type") {
                "initial" => {
                    Node::Shape(pick("activity_initial", "uml_initial_state"), String::new())
                }
                "final" => Node::Shape(pick("activity_final", "uml_final_state"), String::new()),
                "flow_final" => Node::Shape("free_circle", "X".into()),
                "decision" => Node::Shape(pick("activity_decision", "uml_choice"), String::new()),
                "history_shallow" => Node::Shape("free_circle", "H".into()),
                "history_deep" => Node::Shape("free_circle", "H*".into()),
                "termination" => Node::Text("X".into()),
                "sender" | "receiver" => Node::Shape("activity_action", text),
                _ => Node::Shape(pick("activity_initial", "uml_initial_state"), String::new()),
            }
        }
        "UMLSyncBarHorizontal"
        | "UMLSyncBarVertical"
        | "SynchBarHorizontal"
        | "SynchBarVertical" => Node::Shape(
            if kind == DiagramKind::Activity {
                "activity_fork_join"
            } else {
                "uml_fork_join"
            },
            String::new(),
        ),
        "UMLDeployment" | "Node" => Node::Shape("free_cube", text.replace("--\n", "")),
        "UMLInterface" | "Interface" => Node::Icon(text),
        "Text" => Node::Text(text),
        "UMLSequenceAllInOne" => Node::Sequence,
        "PlotGrid" => Node::Skip,
        _ if text.trim().is_empty() => Node::Skip,
        _ => Node::Shape("free_rectangle", text),
    }
}

/// Arrowhead and marker of a relation end, from the run of `<` (or `>`) UMLet draws there: `<` an arrow,
/// `<<` a hollow triangle, `<<<` a filled arrow, `<<<<` a hollow diamond, `<<<<<` a filled diamond.
fn end_deco(text: &str, arrow: char) -> (bool, bool, Marker) {
    // Qualifiers in brackets do not decorate the end.
    let mut depth = 0;
    let count = text
        .chars()
        .filter(|c| {
            match c {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
            depth == 0 && *c == arrow
        })
        .count();
    match count {
        0 => (false, true, Marker::None),
        1 => (true, true, Marker::None),
        2 => (false, true, Marker::Triangle),
        3 => (true, false, Marker::None),
        4 => (false, true, Marker::Diamond),
        _ => (false, true, Marker::FilledDiamond),
    }
}

/// The two ends and whether the line is dashed, from a line type such as `<<.` or `<<<<-`.
fn line_type(lt: &str) -> ((bool, bool, Marker), bool, (bool, bool, Marker)) {
    let lt = lt
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(['\'', '"']);
    let mut depth = 0;
    let mut start = None;
    for (i, character) in lt.char_indices() {
        match character {
            '[' => depth += 1,
            ']' => depth -= 1,
            '-' | '.' if depth == 0 => {
                start = Some(i);
                break;
            }
            _ => {}
        }
    }
    let Some(start) = start else {
        return (
            (false, true, Marker::None),
            false,
            (false, true, Marker::None),
        );
    };
    let end = lt[start..]
        .find(|c: char| c != '-' && c != '.')
        .map(|n| start + n)
        .unwrap_or(lt.len());
    let dashed = lt[start..end].contains('.');
    (
        end_deco(&lt[..start], '<'),
        dashed,
        end_deco(&lt[end..], '>'),
    )
}

fn end_label(it: &Item, role: &str, mult: &str) -> String {
    [it.prop(role), it.prop(mult)]
        .iter()
        .map(|s| s.replace("<<", "«").replace(">>", "»"))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn convert(items: &[Item], scale: f32, warnings: &mut Vec<String>) -> Diagram {
    let kind = kind_of(items);
    let mut diagram = Diagram::new(kind, "");
    diagram
        .extra
        .insert(keys::DIAGRAM_TYPE.into(), "umlet".into());
    let mut order: Vec<&Item> = items.iter().filter(|i| i.kind != "Relation").collect();
    // Containers first so they stay behind what they hold; then UMLet's layers.
    order.sort_by_key(|i| {
        let container = matches!(
            i.kind.as_str(),
            "UMLPackage" | "UMLFrame" | "Package" | "Frame"
        );
        (!container, i.prop("layer").parse::<i32>().unwrap_or(0))
    });
    let mut skipped_plots = 0;
    for it in order {
        if it.custom {
            let name = it.lines.first().map(|l| l.trim()).unwrap_or("UMLet");
            warnings.push(tr!("uml.warn.custom_element", name = name));
        }
        let node = node_for(kind, it);
        let (ek, text, shape) = match node {
            Node::Skip => {
                if it.kind == "PlotGrid" {
                    skipped_plots += 1;
                }
                continue;
            }
            Node::Sequence => {
                sequence(&mut diagram, it);
                continue;
            }
            Node::Text(text) => (ElementKind::Text, text, None),
            Node::Icon(text) => {
                let side = it.bounds.w.min(it.bounds.h).min(20.0 * scale.max(1.0));
                let rect = Rect::new(it.bounds.center().x - side / 2.0, it.bounds.y, side, side);
                let id = diagram.add(
                    ElementKind::Shape {
                        shape: "free_circle".into(),
                    },
                    rect,
                    "",
                );
                build::icon_label(&mut diagram, id, &text);
                continue;
            }
            Node::Shape(shape, text) => (
                ElementKind::Shape {
                    shape: shape.into(),
                },
                text,
                Some(shape),
            ),
        };
        let mut bounds = it.bounds;
        if shape.is_some_and(build::is_unlabelled)
            && bounds.w > 0.0
            && bounds.h > 0.0
            && !shape.is_some_and(|s| s.contains("fork_join"))
        {
            let side = bounds.w.min(bounds.h);
            bounds = Rect::new(
                bounds.center().x - side / 2.0,
                bounds.center().y - side / 2.0,
                side,
                side,
            );
        }
        let id = diagram.add(ek, bounds, text);
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        build::fit(element);
        if shape.is_some_and(build::is_container) {
            element.container = true;
        }
        element.style.fill = build::color(it.prop("bg"), &[]);
        element.style.border = build::color(it.prop("fg"), &[]);
        element.style.text_color = build::color(it.prop("fg"), &[]);
        element
            .extra
            .insert(keys::METACLASS.into(), it.kind.clone());
    }
    if skipped_plots > 0 {
        warnings.push(tr!("uml.warn.plots", count = skipped_plots));
    }

    let tolerance = 8.0 * scale.max(1.0);
    let mut loose = 0;
    for it in items.iter().filter(|i| i.kind == "Relation") {
        if it.points.len() < 2 {
            continue;
        }
        let (start, dashed, end) = line_type(it.prop("lt"));
        let (Some(&first), Some(&last)) = (it.points.first(), it.points.last()) else {
            continue;
        };
        let mut line = Line {
            points: it.points.clone(),
            smart: it.points.len() <= 2,
            dashed,
            open_arrow: start.1 && end.1,
            ..Line::default()
        };
        line.a.element = build::element_at(&diagram, first, tolerance);
        line.line_end.element = build::element_at(&diagram, last, tolerance);
        line.a.arrow = start.0;
        line.a.marker = start.2;
        line.line_end.arrow = end.0;
        line.line_end.marker = end.2;
        line.a.label = end_label(it, "r1", "m1");
        line.line_end.label = end_label(it, "r2", "m2");
        if let Ok(width) = it.prop("lw").parse::<f32>() {
            if width > 0.0 {
                line.width = width;
            }
        }
        if line.a.element.is_none() || line.line_end.element.is_none() {
            loose += 1;
        }
        let id = diagram.add(ElementKind::Line(line), Rect::default(), it.text());
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        element.style.border = build::color(it.prop("fg"), &[]);
        element
            .extra
            .insert(keys::METACLASS.into(), "Relation".into());
    }
    if loose > 0 {
        warnings.push(tr!("uml.warn.loose_relations", count = loose));
    }
    diagram
}

/// A sequence diagram written in UMLet's all-in-one text: `obj=Name~id` lifelines and `a->>>b : text`
/// messages, one row per statement.
fn sequence(diagram: &mut Diagram, it: &Item) {
    let rect = it.bounds;
    let mut objs: Vec<(String, String)> = Vec::new();
    let mut statements: Vec<String> = Vec::new();
    for line in it.raw_lines() {
        let text = line.trim();
        if let Some(list) = text.strip_prefix("obj=") {
            for object in list.split(" | ") {
                let (name, rest) = object.split_once('~').unwrap_or((object, object));
                let id = rest.split_whitespace().next().unwrap_or(rest).to_string();
                objs.push((name.trim().to_string(), id));
            }
        } else if !text.is_empty() && !text.starts_with("title=") && !text.starts_with("//") {
            statements.extend(
                text.split(';')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
            );
        }
    }
    if objs.is_empty() {
        return;
    }
    let col = rect.w / objs.len() as f32;
    let head_y = rect.y + 30.0;
    let mut ids = HashMap::new();
    for (i, (name, id)) in objs.iter().enumerate() {
        let w = (col - 20.0).clamp(60.0, 160.0);
        let x = rect.x + col * i as f32 + (col - w) / 2.0;
        let element_id = diagram.add(
            ElementKind::Shape {
                shape: "uml_lifeline".into(),
            },
            Rect::new(x, head_y, w, (rect.bottom() - head_y).max(80.0)),
            name.replace("<<", "«").replace(">>", "»"),
        );
        ids.insert(id.clone(), element_id);
    }
    let mut row = 0;
    for statement in statements {
        if statement.contains('=') && !statement.contains("->") && !statement.contains(".>") {
            continue;
        }
        let Some(pos) = statement.find("->").or_else(|| statement.find(".>")) else {
            continue;
        };
        let from = statement[..pos].trim().trim_start_matches('.');
        let rest = &statement[pos..];
        let arrow_end = rest
            .find(|c: char| !matches!(c, '-' | '.' | '>'))
            .unwrap_or(rest.len());
        let arrow = &rest[..arrow_end];
        let after = &rest[arrow_end..];
        let (to, label) = match after.split_once(':') {
            Some((target, label)) => (target, label.trim()),
            None => (after, ""),
        };
        let to = to.split_whitespace().next().unwrap_or("");
        row += 1;
        let (Some(&source), Some(&target)) = (ids.get(from), ids.get(to)) else {
            continue;
        };
        let rel = if arrow.starts_with('.') {
            uml::Relation::Reply
        } else if arrow.ends_with(">>>") {
            uml::Relation::SyncMessage
        } else {
            uml::Relation::AsyncMessage
        };
        let id = diagram.add(ElementKind::Line(Line::default()), Rect::default(), label);
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        rel.apply(element);
        if let ElementKind::Line(line) = &mut element.kind {
            line.a.element = Some(source);
            line.line_end.element = Some(target);
        }
        uml::set_message_height(element, head_y + 40.0 + row as f32 * 30.0);
    }
}

impl Item {
    /// The `obj=` lines, then the lines that are not properties.
    fn raw_lines(&self) -> impl Iterator<Item = String> + '_ {
        self.props
            .iter()
            .filter(|(k, _)| k == "obj")
            .map(|(_, v)| format!("obj={v}"))
            .chain(self.lines.iter().cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<diagram program="umlet" version="14.2"><zoom_level>10</zoom_level>
<element><id>UMLClass</id><coordinates><x>100</x><y>100</y><w>100</w><h>60</h></coordinates>
<panel_attributes>/Animal/
--
-age: int
bg=yellow</panel_attributes><additional_attributes/></element>
<element><id>UMLClass</id><coordinates><x>100</x><y>300</y><w>100</w><h>40</h></coordinates>
<panel_attributes>Dog</panel_attributes><additional_attributes/></element>
<element><id>Relation</id><coordinates><x>140</x><y>150</y><w>30</w><h>170</h></coordinates>
<panel_attributes>lt=&lt;&lt;-
m2=0..*</panel_attributes><additional_attributes>10.0;10.0;10.0;150.0</additional_attributes></element>
</diagram>"#;

    #[test]
    fn reads_classes_and_attaches_relations_by_position() {
        assert!(looks_like(SAMPLE.as_bytes()));
        let imp = read(SAMPLE.as_bytes()).unwrap();
        let diagram = &imp.pages[0].diagram;
        assert_eq!(diagram.kind, DiagramKind::Class);
        let animal = &diagram.elements[0];
        assert_eq!(animal.text, "Animal\n--\n-age: int");
        assert!(
            matches!(&animal.kind, ElementKind::Shape { shape } if shape == "uml_abstract_class")
        );
        assert_eq!(
            animal.style.fill,
            Some(cardinal_core::Color(255, 255, 0, 255))
        );
        let line = diagram.elements.iter().find_map(|e| e.line()).unwrap();
        assert_eq!(line.a.element, Some(animal.id));
        assert_eq!(line.a.marker, Marker::Triangle);
        assert_eq!(line.line_end.element, Some(diagram.elements[1].id));
        assert_eq!(line.line_end.label, "0..*");
        assert!(imp.warnings.is_empty(), "{:?}", imp.warnings);
    }

    #[test]
    fn reads_all_in_one_sequences() {
        let src = r#"<diagram program="umlet"><zoom_level>10</zoom_level><element><id>UMLSequenceAllInOne</id>
<coordinates><x>0</x><y>0</y><w>400</w><h>300</h></coordinates>
<panel_attributes>title=T
obj=Lifeline A~a
obj=Lifeline B~b
a-&gt;&gt;&gt;b : execute() d=duration; on=b
b.&gt;a : done</panel_attributes><additional_attributes/></element></diagram>"#;
        let diagram = &read(src.as_bytes()).unwrap().pages[0].diagram;
        let msgs: Vec<&str> = diagram
            .elements
            .iter()
            .filter(|e| e.line().is_some())
            .map(|e| e.text.as_str())
            .collect();
        assert_eq!(msgs, ["execute() d=duration", "done"]);
    }

    /// The line read from a relation of line type `lt` drawn between two classes.
    fn relation(lt: &str) -> Line {
        let lt = lt.replace('<', "&lt;").replace('>', "&gt;");
        let src = format!(
            r#"<diagram program="umlet"><zoom_level>10</zoom_level>
<element><id>UMLClass</id><coordinates><x>0</x><y>0</y><w>100</w><h>40</h></coordinates><panel_attributes>A</panel_attributes><additional_attributes/></element>
<element><id>UMLClass</id><coordinates><x>300</x><y>0</y><w>100</w><h>40</h></coordinates><panel_attributes>B</panel_attributes><additional_attributes/></element>
<element><id>Relation</id><coordinates><x>90</x><y>10</y><w>220</w><h>30</h></coordinates><panel_attributes>lt={lt}</panel_attributes><additional_attributes>10.0;10.0;210.0;10.0</additional_attributes></element>
</diagram>"#
        );
        let imp = read(src.as_bytes()).unwrap();
        let diagram = &imp.pages[0].diagram;
        let line = diagram
            .elements
            .iter()
            .find_map(|e| e.line())
            .unwrap()
            .clone();
        assert!(
            line.a.element.is_some() && line.line_end.element.is_some(),
            "{lt}"
        );
        line
    }

    #[test]
    fn line_types_set_the_ends_and_dashes() {
        let realizes = relation("<<.");
        assert_eq!(realizes.a.marker, Marker::Triangle);
        assert!(realizes.dashed);
        let owns = relation("<<<<<-");
        assert_eq!(owns.a.marker, Marker::FilledDiamond);
        assert!(!owns.dashed);
        let points = relation("->");
        assert!(points.line_end.arrow && !points.a.arrow);
        let qualified = relation("[a<b]->");
        assert!(!qualified.a.arrow, "brackets hold a qualifier, not an end");
        assert!(qualified.line_end.arrow);
    }
}
