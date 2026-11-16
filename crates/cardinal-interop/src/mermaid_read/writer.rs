//! Renders a parsed Mermaid `Model` as DSL source (see [`crate::dsl`]).
//!
//! The conceptual writer undoes the conventions of [`crate::mermaid`]: reified relationships,
//! dotted attribute paths for composites, and specialization labels. The logical writer has to guess
//! which columns form each foreign key because Mermaid lines do not say.

use std::collections::HashMap;

use super::model::{Attr, Model, Rel};

pub(super) use crate::dsl::quote as q;

/// Splits `name (role / role)` into the name and its roles. Without a trailing parenthesis, the roles are empty.
fn split_roles(label: &str) -> (&str, Vec<&str>) {
    match label.strip_suffix(')').and_then(|l| l.split_once(" (")) {
        Some((name, roles)) => (name, roles.split(" / ").collect()),
        None => (label, Vec::new()),
    }
}

/// Recognizes the labels [`crate::mermaid`] gives specialization lines, in any language it has written.
///
/// Returns `(is_union, flags)`, where `flags` is the text inside the parentheses (`total, exclusive`).
fn triangle(label: &str) -> Option<(bool, &str)> {
    let (kind, flags) = label.strip_suffix(')')?.split_once(" (")?;
    match kind {
        "specialization" | "especialização" | "especializacao" => Some((false, flags)),
        "union" | "união" | "uniao" => Some((true, flags)),
        _ => None,
    }
}

/// Writes an attribute block, or just `;` when there are no attributes.
fn attr_block(attrs: &[&Attr], out: &mut String) {
    if attrs.is_empty() {
        out.push_str(";\n");
        return;
    }
    out.push_str(" {\n");
    let paths: Vec<(Vec<&str>, &Attr)> = attrs
        .iter()
        .map(|a| (a.name.split('.').collect(), *a))
        .collect();
    attr_lines(&paths, 1, out);
    out.push_str("}\n");
}

/// Inverse of `crate::mermaid`, which flattens a composite attribute into `Address.Street`.
fn attr_lines(attrs: &[(Vec<&str>, &Attr)], depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    let mut i = 0;
    while i < attrs.len() {
        let (path, attr) = &attrs[i];
        if path.len() > 1 {
            let head = path[0];
            let count = attrs[i..]
                .iter()
                .take_while(|(p, _)| p.len() > 1 && p[0] == head)
                .count();
            let inner: Vec<(Vec<&str>, &Attr)> = attrs[i..i + count]
                .iter()
                .map(|(p, a)| (p[1..].to_vec(), *a))
                .collect();
            out.push_str(&format!("{pad}{} {{\n", q(head)));
            attr_lines(&inner, depth + 1, out);
            out.push_str(&format!("{pad}}}\n"));
            i += count;
            continue;
        }
        let star = if attr.pk { "*" } else { "" };
        let opt = if attr.optional { "?" } else { "" };
        out.push_str(&format!("{pad}{star}{opt}{}", q(path[0])));
        if let Some(text) = &attr.card {
            out.push_str(&format!(" {text}"));
        }
        if !attr.ty.is_empty() {
            out.push_str(&format!(": {}", q(&attr.ty)));
        }
        if !attr.comment.is_empty() {
            out.push_str(&format!(" description {}", q(&attr.comment)));
        }
        out.push_str(";\n");
        i += 1;
    }
}

/// Renders the model as conceptual DSL.
///
/// An entity touched only by lines that point at it and are named after it is a reified relationship
/// (the shape [`crate::mermaid`] writes for n-ary or attributed ones); it becomes a `relationship` with
/// participants. Foreign-key attributes are hidden unless part of the key.
pub(super) fn conceptual(model: &Model, out: &mut String) {
    let plain: Vec<&Rel> = model
        .rels
        .iter()
        .filter(|r| triangle(&r.label).is_none())
        .collect();
    let legs_of = |entity: &str| -> Option<Vec<&Rel>> {
        let touching: Vec<&Rel> = plain
            .iter()
            .copied()
            .filter(|r| r.a == entity || r.text == entity)
            .collect();
        let legs = touching
            .iter()
            .all(|r| r.text == entity && r.a != entity && split_roles(&r.label).0 == entity);
        (legs && touching.len() >= 2).then_some(touching)
    };
    let boxes: HashMap<&str, Vec<&Rel>> = model
        .order
        .iter()
        .filter_map(|e| legs_of(e).map(|l| (e.as_str(), l)))
        .collect();
    let attrs_of =
        |e: &str| -> Vec<&Attr> { model.attrs[e].iter().filter(|a| !a.fk || a.pk).collect() };
    for entity in model
        .order
        .iter()
        .filter(|e| !boxes.contains_key(e.as_str()))
    {
        out.push_str(&format!("entity {}", q(entity)));
        attr_block(&attrs_of(entity), out);
    }
    let role = |r: &str| {
        if r.is_empty() {
            String::new()
        } else {
            format!(" as {}", q(r))
        }
    };
    for rel in plain
        .iter()
        .filter(|r| !boxes.contains_key(r.text.as_str()))
    {
        let (name, roles) = split_roles(&rel.label);
        let name = if name.is_empty() { "R" } else { name };
        let (ra, rb) = match roles.as_slice() {
            [first, second] => (role(first), role(second)),
            _ => Default::default(),
        };
        out.push_str(&format!(
            "relationship {} ({} {}{ra}, {} {}{rb});\n",
            q(name),
            q(&rel.a),
            rel.ca,
            q(&rel.text),
            rel.cb
        ));
    }
    for entity in model
        .order
        .iter()
        .filter(|e| boxes.contains_key(e.as_str()))
    {
        let legs = &boxes[entity.as_str()];
        let parts: Vec<String> = legs
            .iter()
            .enumerate()
            .map(|(i, rel)| {
                let card = if legs.len() == 2 {
                    legs[1 - i].cb
                } else {
                    rel.cb
                };
                let roles = split_roles(&rel.label).1;
                format!(
                    "{} {card}{}",
                    q(&rel.a),
                    role(roles.first().copied().unwrap_or(""))
                )
            })
            .collect();
        out.push_str(&format!(
            "relationship {} ({})",
            q(entity),
            parts.join(", ")
        ));
        attr_block(&attrs_of(entity), out);
    }
    let mut groups: Vec<(bool, &str, &str, Vec<&str>)> = Vec::new();
    for rel in &model.rels {
        let Some((union, flags)) = triangle(&rel.label) else {
            continue;
        };
        let (general, child) = if union {
            (&rel.text, &rel.a)
        } else {
            (&rel.a, &rel.text)
        };
        match groups
            .iter_mut()
            .find(|g| g.0 == union && g.1 == general && g.2 == flags)
        {
            Some(group) => group.3.push(child),
            None => groups.push((union, general, flags, vec![child])),
        }
    }
    for (union, general, flags, children) in groups {
        let children: Vec<String> = children.iter().map(|c| q(c)).collect();
        out.push_str(&format!(
            "{} {} ({flags}) -> {};\n",
            if union { "union" } else { "specialization" },
            q(general),
            children.join(", ")
        ));
    }
}

/// True when the line reads many-to-one from `a`, so `a` holds the foreign key.
fn child_side(rel: &Rel) -> bool {
    rel.ca.ends_with("n)") && !rel.cb.ends_with("n)")
}

/// Renders the model as logical DSL.
///
/// Each relationship becomes a `fk` on the child table when an `FK` column of the child matches the
/// parent's name or key columns (equal to a parent key column, or ending in `_` plus one); otherwise it becomes a free `link`.
pub(super) fn logical(model: &Model, out: &mut String) {
    let mut fks: HashMap<&str, Vec<(Vec<String>, &str, &str, &str)>> = HashMap::new();
    let mut free = Vec::new();
    for rel in &model.rels {
        let (child, parent, cc, pc) = if child_side(rel) {
            (&rel.a, &rel.text, rel.ca, rel.cb)
        } else {
            (&rel.text, &rel.a, rel.cb, rel.ca)
        };
        let pkeys: Vec<String> = model.attrs[parent]
            .iter()
            .filter(|a| a.pk)
            .map(|a| a.name.to_lowercase())
            .collect();
        let parent_name = parent.to_lowercase();
        let cols: Vec<String> = model.attrs[child]
            .iter()
            .filter(|a| a.fk)
            .filter(|attr| {
                let text = attr.name.to_lowercase();
                text.contains(&parent_name)
                    || pkeys
                        .iter()
                        .any(|k| text == *k || text.ends_with(&format!("_{k}")))
            })
            .map(|a| a.name.clone())
            .collect();
        if cols.is_empty() {
            free.push((parent, child, pc, cc));
        } else {
            fks.entry(child.as_str())
                .or_default()
                .push((cols, parent, cc, pc));
        }
    }
    for table in &model.order {
        out.push_str(&format!("table {} {{\n", q(table)));
        for attr in &model.attrs[table] {
            out.push_str(&format!("  {}", q(&attr.name)));
            if !attr.ty.is_empty() {
                out.push_str(&format!(": {}", q(&attr.ty)));
            }
            for (on, suffix) in [(attr.pk, " pk"), (attr.fk, " fk"), (attr.uk, " unique")] {
                if on {
                    out.push_str(suffix);
                }
            }
            if !attr.comment.is_empty() {
                out.push_str(&format!(" description {}", q(&attr.comment)));
            }
            out.push_str(";\n");
        }
        for (cols, parent, cc, pc) in fks.get(table.as_str()).into_iter().flatten() {
            let cols: Vec<String> = cols.iter().map(|c| q(c)).collect();
            out.push_str(&format!(
                "  fk ({}) -> {} cardinality {cc} {pc};\n",
                cols.join(", "),
                q(parent)
            ));
        }
        out.push_str("}\n");
    }
    for (parent, child, ca, cb) in free {
        out.push_str(&format!(
            "link {} -- {} cardinality {ca} {cb};\n",
            q(parent),
            q(child)
        ));
    }
}
