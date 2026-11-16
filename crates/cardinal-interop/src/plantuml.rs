//! PlantUML export of the logical model.
//!
//! [`plantuml`] writes one `entity` per table and one relationship line per foreign key,
//! using the same crow's-foot markers as the Mermaid exporter.

use cardinal_core::*;

use crate::graph;
use crate::util::{self, crow_left, crow_right, plain_quote};

/// Exports `diagram` as PlantUML: the matching UML diagram for the UML kinds, otherwise the logical tables as an
/// entity-relationship diagram.
///
/// Primary-key fields come first, above a `--` rule. Columns carry `PK`, `FK` and `UQ` stereotypes and a
/// leading `*` when mandatory. Foreign keys draw crow's-foot lines, solid when identifying and dotted otherwise.
pub fn plantuml(diagram: &Diagram) -> String {
    if let Some(uml) = crate::uml::plantuml(diagram) {
        return uml;
    }
    let mut out = String::from("@startuml\n");
    out.push_str(&util::plantuml_title(diagram.name.trim()));
    out.push_str("hide circle\nskinparam linetype ortho\n\n");
    let ids = util::ident_map(graph::tables(diagram).map(|(e, _)| (e.id, e.text.as_str())));
    for (element, table) in graph::tables(diagram) {
        out.push_str(&format!(
            "entity \"{}\" as {} {{\n",
            plain_quote(&element.text),
            ids[&element.id]
        ));
        let pk = graph::pk_fields(table);
        let row = |i: usize, field: &Field| -> String {
            let mut tags = Vec::new();
            if pk.contains(&i) {
                tags.push("PK");
            }
            if field.foreign_key
                || table
                    .constraints
                    .iter()
                    .any(|c| c.kind == ConstraintKind::ForeignKey && c.fields.contains(&i))
            {
                tags.push("FK");
            }
            if graph::is_unique_col(table, i) {
                tags.push("UQ");
            }
            let star = if graph::not_null(table, i) {
                "* "
            } else {
                "  "
            };
            let ty = if field.data_type.trim().is_empty() {
                String::new()
            } else {
                format!(" : {}", field.data_type.trim())
            };
            let tags = if tags.is_empty() {
                String::new()
            } else {
                format!(" <<{}>>", tags.join(","))
            };
            let desc = graph::describe(&field.dictionary, &field.notes);
            let desc = if desc.is_empty() {
                String::new()
            } else {
                format!(" -- {}", desc.replace('\n', " "))
            };
            format!("  {star}{}{ty}{tags}{desc}\n", field.name)
        };
        for &i in &pk {
            if let Some(field) = table.fields.get(i) {
                out.push_str(&row(i, field));
            }
        }
        out.push_str("  --\n");
        for (i, field) in table.fields.iter().enumerate() {
            if pk.contains(&i) {
                continue;
            }
            if field.separator {
                out.push_str("  ..\n");
                continue;
            }
            out.push_str(&row(i, field));
        }
        out.push_str("}\n");
        let desc = graph::describe(&element.dictionary, &element.notes);
        if !desc.is_empty() {
            out.push_str(&format!(
                "note bottom of {}\n{}\nend note\n",
                ids[&element.id], desc
            ));
        }
        out.push('\n');
    }
    for (element, table) in graph::tables(diagram) {
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(element_id) = constraint.references.filter(|p| ids.contains_key(p)) else {
                continue;
            };
            let (child_card, parent_card) = graph::fk_cards(diagram, element.id, constraint);
            let pk = graph::pk_fields(table);
            let identifying =
                !constraint.fields.is_empty() && constraint.fields.iter().all(|f| pk.contains(f));
            let label = if constraint.name.trim().is_empty() {
                String::new()
            } else {
                format!(" : {}", constraint.name.trim())
            };
            out.push_str(&format!(
                "{} {}{}{} {}{label}\n",
                ids[&element_id],
                crow_left(parent_card),
                if identifying { "--" } else { ".." },
                crow_right(child_card),
                ids[&element.id]
            ));
        }
    }
    out.push_str("@enduml\n");
    out
}
