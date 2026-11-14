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
pub(crate) fn unwrap(n: &Node) -> Option<(&Node, Option<&Node>)> {
    match n.name.as_str() {
        "mxCell" => Some((n, None)),
        _ => Some((n.child("mxCell")?, Some(n))),
    }
}

/// The id of a cell: the wrapper's when it has one, else the `mxCell`'s.
pub(crate) fn cell_id(n: &Node) -> &str {
    n.attr("id")
        .or_else(|| n.child("mxCell").and_then(|c| c.attr("id")))
        .unwrap_or_default()
}

/// The attribute holding the label: `label` on a wrapper, `value` on a bare `mxCell`.
pub(crate) fn value_key(n: &Node) -> &'static str {
    match n.name.as_str() {
        "mxCell" => "value",
        _ => "label",
    }
}
