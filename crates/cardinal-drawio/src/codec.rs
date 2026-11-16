//! The draw.io conventions both the reader and the writer follow, each kept once for both directions.

use crate::xml::Node;

/// Edge styles: arrows, routing and where label cells sit.
pub(crate) mod edge;
/// HTML labels into plain text and rich text, and back.
pub(crate) mod label;
/// Vertex styles: catalogue shapes, colors, fonts, corners and partial borders.
pub(crate) mod shape;

/// The `mxCell` of a child of `<root>` and the `<UserObject>` or `<object>` wrapped around it, if any; `None` for
/// a wrapper without a cell.
pub(crate) fn unwrap(node: &Node) -> Option<(&Node, Option<&Node>)> {
    match node.name.as_str() {
        "mxCell" => Some((node, None)),
        _ => Some((node.child("mxCell")?, Some(node))),
    }
}

/// The id of a cell: the wrapper's when it has one, else the `mxCell`'s.
pub(crate) fn cell_id(node: &Node) -> &str {
    node.attr("id")
        .or_else(|| node.child("mxCell").and_then(|c| c.attr("id")))
        .unwrap_or_default()
}

/// The attribute holding the label: `label` on a wrapper, `value` on a bare `mxCell`.
pub(crate) fn value_key(node: &Node) -> &'static str {
    match node.name.as_str() {
        "mxCell" => "value",
        _ => "label",
    }
}
