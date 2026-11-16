use cardinal_core::convert::estimate_table_size;
use cardinal_core::edit::{add_line, set_embedded};
use cardinal_core::{
    Constraint, ConstraintKind, Diagram, DiagramKind, ElementId, ElementKind, Rect, Table,
};

use super::collections_from_json;

/// Gap between collections placed side by side, in diagram units.
const GAP: f32 = 80.0;

/// A document diagram of the collections described by sample `text` (see [`collections_from_json`]), side by
/// side in reading order. A top-level field named after another collection, such as `customer_id` or `customerId`
/// next to a `customers` collection, becomes a reference to it.
pub fn diagram_from_json(text: &str, name: &str) -> Result<Diagram, String> {
    let sampled = collections_from_json(text, name)?;
    let mut diagram = Diagram::new(DiagramKind::Document, name);
    let mut x = 40.0;
    let ids: Vec<(ElementId, String)> = sampled
        .into_iter()
        .map(|collection| {
            let (w, h) = estimate_table_size(&collection.name, &collection.fields);
            let table = Table {
                fields: collection.fields,
                ..Default::default()
            };
            let id = diagram.add(
                ElementKind::Table(table),
                Rect::new(x, 40.0, w, h),
                collection.name.clone(),
            );
            x += w + GAP;
            (id, collection.name)
        })
        .collect();
    for &(child, _) in &ids {
        let refs: Vec<(usize, ElementId)> = diagram
            .get(child)
            .and_then(|e| e.table())
            .map(|t| {
                t.fields
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.depth == 0 && !f.primary_key)
                    .filter_map(|(i, field)| {
                        let stem = reference_stem(&field.name)?;
                        let (parent, _) = ids
                            .iter()
                            .find(|(id, n)| *id != child && names_collection(&stem, n))?;
                        Some((i, *parent))
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (field, parent) in refs {
            reference(&mut diagram, child, field, parent);
        }
    }
    Ok(diagram)
}

/// The collection name a reference field points to, lowercased: `customer` for `customer_id` or `customerId`.
fn reference_stem(field: &str) -> Option<String> {
    let stem = field
        .strip_suffix("_id")
        .or_else(|| field.strip_suffix("Id"))
        .filter(|s| !s.is_empty())?;
    Some(stem.to_lowercase())
}

/// Whether a reference stem names collection `name`, singular or plural.
fn names_collection(stem: &str, name: &str) -> bool {
    let name = name.to_lowercase();
    let ies = stem.strip_suffix('y').map(|s| format!("{s}ies"));
    [stem.to_string(), format!("{stem}s"), format!("{stem}es")]
        .into_iter()
        .chain(ies)
        .any(|c| c == name)
}

/// Makes field `field` of `child` a reference to collection `parent`, drawn as a reference line, keeping the type
/// the samples gave it.
fn reference(diagram: &mut Diagram, child: ElementId, field: usize, parent: ElementId) {
    let key = diagram
        .get(parent)
        .and_then(|e| e.table())
        .and_then(|t| t.fields.iter().position(|f| f.primary_key));
    let line = add_line(diagram, child, parent, true);
    let Some(ElementKind::Table(table)) = diagram.get_mut(child).map(|e| &mut e.kind) else {
        return;
    };
    let ty = table.fields[field].data_type.clone();
    table.fields[field].foreign_key = true;
    table.constraints.push(Constraint {
        kind: ConstraintKind::ForeignKey,
        fields: vec![field],
        references: Some(parent),
        referenced_fields: key.into_iter().collect(),
        line: Some(line),
        ..Default::default()
    });
    set_embedded(diagram, line, false);
    if let Some(ElementKind::Table(table)) = diagram.get_mut(child).map(|e| &mut e.kind) {
        table.fields[field].data_type = ty;
    }
}
