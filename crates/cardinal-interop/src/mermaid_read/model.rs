//! In-memory form of a parsed Mermaid ER document, between `reader` and `writer`.

use std::collections::HashMap;

/// One attribute line of a Mermaid entity block.
pub(super) struct Attr {
    pub(super) ty: String,
    pub(super) name: String,
    pub(super) pk: bool,
    pub(super) fk: bool,
    pub(super) uk: bool,
    pub(super) comment: String,
    /// Multivalued cardinality as `(min,max)` with no spaces, or `None` for a single-valued attribute.
    pub(super) card: Option<String>,
    pub(super) optional: bool,
}

/// One relationship line, with the cardinality label at each end.
pub(super) struct Rel {
    pub(super) a: String,
    pub(super) text: String,
    /// Cardinality at the `a` end, one of `(0,1)`, `(1,1)`, `(0,n)`, `(1,n)`.
    pub(super) ca: &'static str,
    /// Cardinality at the `b` end, in the same notation as `ca`.
    pub(super) cb: &'static str,
    pub(super) label: String,
}

/// Everything read from one Mermaid document.
#[derive(Default)]
pub(super) struct Model {
    pub(super) title: String,
    /// Entity names in order of first appearance.
    pub(super) order: Vec<String>,
    pub(super) attrs: HashMap<String, Vec<Attr>>,
    pub(super) rels: Vec<Rel>,
}

impl Model {
    /// Registers `name` once, keeping first-seen order.
    pub(super) fn entity(&mut self, name: &str) {
        if !self.attrs.contains_key(name) {
            self.order.push(name.to_string());
            self.attrs.insert(name.to_string(), Vec::new());
        }
    }
}
