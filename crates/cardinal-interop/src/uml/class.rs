use cardinal_core::uml::{compartments, is_stereotype};
use cardinal_core::{Diagram, Element};

use super::*;

/// What kind of classifier a box is, from its stereotype or, failing that, the shape it was made from; the four
/// classifier shapes share one glyph, so only their ids tell them apart.
#[derive(Clone, Copy, PartialEq)]
enum Classifier {
    Class,
    Interface,
    Abstract,
    Enumeration,
}

/// A class box split into its parts.
struct Class<'a> {
    element: &'a Element,
    classifier: Classifier,
    name: &'a str,
    /// Stereotypes other than the one that decided [`Class::classifier`], without their guillemets.
    stereotypes: Vec<&'a str>,
    /// The compartments after the name block, each a list of trimmed, non-blank members.
    members: Vec<Vec<&'a str>>,
}

fn unwrap_stereotype(line: &str) -> &str {
    line.trim()
        .trim_start_matches('«')
        .trim_end_matches('»')
        .trim_start_matches("<<")
        .trim_end_matches(">>")
        .trim()
}

fn classifier_of(stereotype: &str) -> Option<Classifier> {
    match stereotype.to_lowercase().as_str() {
        "interface" => Some(Classifier::Interface),
        "abstract" => Some(Classifier::Abstract),
        "enumeration" | "enum" => Some(Classifier::Enumeration),
        _ => None,
    }
}

impl<'a> Class<'a> {
    fn parse(element: &'a Element) -> Self {
        let parts = compartments(&element.text);
        let header = parts.first().cloned().unwrap_or_default();
        let all_stereotypes: Vec<&str> = header
            .iter()
            .filter(|l| is_stereotype(l))
            .map(|l| unwrap_stereotype(l))
            .collect();
        let from_shape = match super::shape_id(element) {
            Some("uml_interface") => Classifier::Interface,
            Some("uml_abstract_class") => Classifier::Abstract,
            Some("uml_enumeration") => Classifier::Enumeration,
            _ => Classifier::Class,
        };
        let classifier = all_stereotypes
            .iter()
            .find_map(|s| classifier_of(s))
            .unwrap_or(from_shape);
        Class {
            element,
            classifier,
            name: header
                .iter()
                .map(|l| l.trim())
                .find(|l| !l.is_empty() && !is_stereotype(l))
                .unwrap_or("Class"),
            stereotypes: all_stereotypes
                .into_iter()
                .filter(|s| classifier_of(s).is_none())
                .collect(),
            members: parts
                .iter()
                .skip(1)
                .map(|c| {
                    c.iter()
                        .map(|m| m.trim())
                        .filter(|m| !m.is_empty())
                        .collect()
                })
                .collect(),
        }
    }
}

fn classes(diagram: &Diagram) -> Vec<Class<'_>> {
    shapes_drawn(diagram, |g| g == Glyph::Class)
        .map(Class::parse)
        .collect()
}

/// Mermaid `classDiagram`: each class declared with its label, annotations and members as `Id : member`
/// lines, then one line per relationship between two classes.
pub(super) fn mermaid(diagram: &Diagram) -> String {
    let classes = classes(diagram);
    let ids = idents(classes.iter().map(|c| c.element), |e| {
        classes
            .iter()
            .find(|c| c.element.id == e.id)
            .map_or("Class", |c| c.name)
    });
    let mut out = Dialect::Mermaid.header(diagram, "classDiagram");
    for class in &classes {
        let id = &ids[&class.element.id];
        if id.as_str() == class.name {
            out.push_str(&format!("    class {id}\n"));
        } else {
            out.push_str(&format!("    class {id}[\"{}\"]\n", safe_line(class.name)));
        }
        let annotation = match class.classifier {
            Classifier::Interface => Some("interface"),
            Classifier::Abstract => Some("abstract"),
            Classifier::Enumeration => Some("enumeration"),
            Classifier::Class => None,
        };
        for stereotype in annotation
            .into_iter()
            .chain(class.stereotypes.iter().copied())
        {
            out.push_str(&format!("    <<{stereotype}>> {id}\n"));
        }
        for member in class.members.iter().flatten() {
            out.push_str(&format!("    {id} : {}\n", safe_line(member)));
        }
    }
    out.push_str(&relations(diagram, &ids));
    out
}

/// PlantUML class diagram: each classifier with its keyword (`class`, `interface`, `abstract class`, `enum`),
/// extra stereotypes and its compartments separated by `--`, then the relationships.
pub(super) fn plantuml(diagram: &Diagram) -> String {
    let classes = classes(diagram);
    let ids = idents(classes.iter().map(|c| c.element), |e| {
        classes
            .iter()
            .find(|c| c.element.id == e.id)
            .map_or("Class", |c| c.name)
    });
    let mut out = Dialect::PlantUml.header(diagram, "");
    for class in &classes {
        let keyword = match class.classifier {
            Classifier::Class => "class",
            Classifier::Interface => "interface",
            Classifier::Abstract => "abstract class",
            Classifier::Enumeration => "enum",
        };
        let stereotypes: String = class
            .stereotypes
            .iter()
            .map(|s| format!(" <<{s}>>"))
            .collect();
        out.push_str(&format!(
            "{keyword} \"{}\" as {}{stereotypes} {{\n",
            safe_line(class.name),
            ids[&class.element.id]
        ));
        for (i, compartment) in class.members.iter().enumerate() {
            if i > 0 {
                out.push_str("  --\n");
            }
            for member in compartment {
                out.push_str(&format!("  {member}\n"));
            }
        }
        out.push_str("}\n");
    }
    out.push_str(&relations(diagram, &ids));
    out.push_str(Dialect::PlantUml.footer());
    out
}

/// One relationship line per link whose two ends are classes. Mermaid and PlantUML share the arrow syntax.
fn relations(diagram: &Diagram, ids: &HashMap<ElementId, String>) -> String {
    let mut out = String::new();
    for link in Link::all(diagram) {
        let (Some(from), Some(to)) = (ids.get(&link.a), ids.get(&link.element_id)) else {
            continue;
        };
        out.push_str(&format!(
            "{}\n",
            relation_line(link.relation(diagram), from, to, &link)
        ));
    }
    out
}
