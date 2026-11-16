use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::extra::STATUS;
use cardinal_core::{shapes, Diagram, DiagramKind, ElementId, Point};
use cardinal_i18n::tr;

/// One line of a starter tree outline.
#[derive(Debug, PartialEq, Eq)]
struct Node<'a> {
    /// How many levels below the root, two spaces of indent each.
    depth: usize,
    /// The answer written on the branch into the node, before ` > `.
    answer: Option<&'a str>,
    text: &'a str,
    /// The feature status, in brackets at the end.
    status: Option<&'a str>,
}

/// Reads one outline line such as `  yes > Returning customer?` or `  Login [done]`.
fn node(line: &str) -> Node<'_> {
    let rest = line.trim_start();
    let depth = (line.len() - rest.len()) / 2;
    let (answer, rest) = rest
        .split_once(" > ")
        .map_or((None, rest), |(a, r)| (Some(a), r));
    let (text, status) = rest
        .strip_suffix(']')
        .and_then(|r| r.rsplit_once(" ["))
        .map_or((rest, None), |(t, s)| (t, Some(s)));
    Node {
        depth,
        answer,
        text,
        status,
    }
}

/// A tree diagram built from `outline`, one node per line linked from the closest less indented line above it,
/// each drawn as the shape `shape` picks for it, then laid out.
fn tree(outline: &str, shape: fn(&Node) -> &'static str) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Tree, "");
    let mut parents: Vec<ElementId> = Vec::new();
    for (i, entry) in outline
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(node)
        .enumerate()
    {
        let Some(def) = shapes::def(shape(&entry)) else {
            continue;
        };
        let id = create_shape(&mut diagram, def, Point::new(0.0, i as f32 * 80.0));
        if let Some(element) = diagram.get_mut(id) {
            element.set_text(entry.text.to_string());
            if let Some(status) = entry.status {
                element.extra.insert(STATUS.into(), status.into());
            }
        }
        parents.truncate(entry.depth);
        if let Some(element_id) = parents.last().copied() {
            let line = connect_shapes(&mut diagram, element_id, id)
                .ok()
                .and_then(|l| l.first().copied());
            if let (Some(element), Some(text)) =
                (line.and_then(|l| diagram.get_mut(l)), entry.answer)
            {
                element.set_text(text.to_string());
            }
        }
        parents.push(id);
    }
    cardinal_layout::keep_arranged(&mut diagram);
    diagram
}

/// A discount policy as questions with yes and no branches leading to outcomes.
pub fn decision() -> Diagram {
    tree(tr!("templates.decision_tree.outline"), |n| {
        ["tree_result", "tree_question"][n.text.ends_with('?') as usize]
    })
}

/// A product split into modules and features, each with how far along it is.
pub fn features() -> Diagram {
    tree(tr!("templates.feature_tree.outline"), |_| "tree_feature")
}

/// A mind map read from Markdown `outline`.
fn mind(outline: &str) -> Diagram {
    let mut diagram = cardinal_interop::outline::mind_map_from_markdown(outline, "")
        .unwrap_or_else(|| Diagram::new(DiagramKind::MindMap, ""));
    cardinal_layout::keep_arranged(&mut diagram);
    diagram
}

/// A product launch plan as a mind map.
pub fn mind_map() -> Diagram {
    mind(tr!("templates.mind_map.outline"))
}

/// A study plan before an exam: subjects, schedule, materials and rest.
pub fn study_plan() -> Diagram {
    mind(tr!("templates.study_plan.outline"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_lines_carry_depth_answer_text_and_status() {
        assert_eq!(
            node("    yes > Returning customer?"),
            Node {
                depth: 2,
                answer: Some("yes"),
                text: "Returning customer?",
                status: None
            }
        );
        assert_eq!(
            node("  Login [done]"),
            Node {
                depth: 1,
                answer: None,
                text: "Login",
                status: Some("done")
            }
        );
    }

    #[test]
    fn the_decision_starter_labels_every_branch() {
        let diagram = decision();
        let lines: Vec<_> = diagram
            .elements
            .iter()
            .filter(|e| e.line().is_some())
            .collect();
        assert!(lines.len() >= 4);
        assert!(lines.iter().all(|l| !l.text.is_empty()));
    }
}
