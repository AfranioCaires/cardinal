//! The project tree of the left bar: projects holding diagrams and documents, and the search filter over it.
use crate::model::DiagramKind;

/// What a node of the outline stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineKind {
    Project,
    Diagram(DiagramKind),
    Paper,
}

/// One row of the outline. `key` is chosen by the caller and must be unique in the whole tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineNode {
    pub key: String,
    pub label: String,
    pub kind: OutlineKind,
    pub children: Vec<OutlineNode>,
}

impl OutlineNode {
    pub fn leaf(key: impl Into<String>, label: impl Into<String>, kind: OutlineKind) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind,
            children: Vec::new(),
        }
    }

    pub fn project(
        key: impl Into<String>,
        label: impl Into<String>,
        children: Vec<OutlineNode>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: OutlineKind::Project,
            children,
        }
    }

    /// Finds the node with `key` anywhere below this one, itself included.
    pub fn find(&self, key: &str) -> Option<&OutlineNode> {
        if self.key == key {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(key))
    }
}

/// Whether `label` contains `query`, ignoring case. A blank query matches everything.
pub fn matches(label: &str, query: &str) -> bool {
    let query = query.trim();
    query.is_empty() || label.to_lowercase().contains(&query.to_lowercase())
}

/// The part of `nodes` that answers `query`: matching leaves with their ancestors.
/// A project whose own name matches keeps all of its items.
pub fn filter(nodes: &[OutlineNode], query: &str) -> Vec<OutlineNode> {
    if query.trim().is_empty() {
        return nodes.to_vec();
    }
    nodes
        .iter()
        .filter_map(|node| {
            if node.children.is_empty() {
                return matches(&node.label, query).then(|| node.clone());
            }
            if matches(&node.label, query) {
                return Some(node.clone());
            }
            let children = filter(&node.children, query);
            (!children.is_empty()).then(|| OutlineNode {
                children,
                ..node.clone()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<OutlineNode> {
        vec![
            OutlineNode::project(
                "p0",
                "Billing",
                vec![
                    OutlineNode::leaf(
                        "p0/m1",
                        "orders",
                        OutlineKind::Diagram(DiagramKind::Logical),
                    ),
                    OutlineNode::leaf("p0/m2", "Architecture", OutlineKind::Paper),
                ],
            ),
            OutlineNode::project(
                "p1",
                "Loyalty",
                vec![OutlineNode::leaf(
                    "p1/m1",
                    "points",
                    OutlineKind::Diagram(DiagramKind::Flowchart),
                )],
            ),
        ]
    }

    #[test]
    fn a_blank_query_keeps_the_whole_tree() {
        assert_eq!(filter(&sample(), "  "), sample());
    }

    #[test]
    fn a_query_keeps_matching_items_under_their_project() {
        let found = filter(&sample(), "ARCH");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].key, "p0");
        let keys: Vec<_> = found[0].children.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["p0/m2"]);
    }

    #[test]
    fn a_project_name_that_matches_keeps_all_its_items() {
        let found = filter(&sample(), "loyal");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].children.len(), 1);
        let found = filter(&sample(), "bill");
        assert_eq!(found[0].children.len(), 2);
    }

    #[test]
    fn a_query_that_matches_nothing_gives_an_empty_tree() {
        assert!(filter(&sample(), "zzz").is_empty());
    }

    #[test]
    fn find_reaches_nested_nodes() {
        let tree = sample();
        assert_eq!(
            tree.iter()
                .find_map(|n| n.find("p1/m1"))
                .map(|n| n.label.as_str()),
            Some("points")
        );
        assert!(tree.iter().find_map(|n| n.find("nope")).is_none());
    }
}
