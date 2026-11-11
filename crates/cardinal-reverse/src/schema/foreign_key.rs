//! Adds an imported foreign key to a diagram the way the editor would.

use cardinal_core::geom::Rect;
use cardinal_core::layout;
use cardinal_core::model::*;

use super::ForeignKeyDef;

/// Whether `f` accepts `NULL`: not a primary key and not marked `NOT NULL`.
pub(crate) fn is_nullable(f: &Field) -> bool {
    !f.primary_key && !f.complement.to_ascii_uppercase().contains("NOT NULL")
}

/// Adds the foreign key `fk` from `child` to `parent`, with its line and cardinality labels.
///
/// Mirrors `cardinal_core::edit::connect_tables`: a smart line from child to parent, arrow at the
/// parent. The child end is `0..1` when the local columns are a primary or unique key (a 1:1
/// relationship) and `0..N` otherwise. The parent end is `0..1` when any local column is
/// nullable and `1..1` when all are required. A self reference gets the constraint but no
/// line. `local` and `remote` are field indices in the two tables.
pub(super) fn add_foreign_key(
    d: &mut Diagram,
    child: ElementId,
    parent: ElementId,
    local: Vec<usize>,
    remote: Vec<usize>,
    fk: &ForeignKeyDef,
) {
    let (child_card, parent_card) = {
        let t = d
            .get(child)
            .and_then(|e| e.table())
            .cloned()
            .unwrap_or_default();
        let mut sorted = local.clone();
        sorted.sort_unstable();
        let is_key = t.constraints.iter().any(|c| {
            matches!(c.kind, ConstraintKind::PrimaryKey | ConstraintKind::Unique) && {
                let mut f = c.fields.clone();
                f.sort_unstable();
                f == sorted
            }
        });
        let optional = local
            .iter()
            .any(|&i| t.fields.get(i).is_some_and(is_nullable));
        (
            if is_key {
                Card::ZeroOne
            } else {
                Card::ZeroMany
            },
            if optional {
                Card::ZeroOne
            } else {
                Card::OneOne
            },
        )
    };
    let line = if child != parent {
        let pa = d.get(child).map(layout::anchor).unwrap_or_default();
        let pb = d.get(parent).map(layout::anchor).unwrap_or_default();
        let line = d.add(
            ElementKind::Line(Line {
                a: LineEnd {
                    element: Some(child),
                    arrow: false,
                    ..Default::default()
                },
                b: LineEnd {
                    element: Some(parent),
                    arrow: true,
                    ..Default::default()
                },
                points: vec![pa, pb],
                smart: true,
                ..Line::default()
            }),
            Rect::default(),
            "",
        );
        d.add(
            ElementKind::Cardinality(CardLabel {
                card: child_card,
                role: String::new(),
                line: Some(line),
                manual: false,
                at_b: false,
                ..Default::default()
            }),
            Rect::new(0.0, 0.0, 35.0, 15.0),
            "",
        );
        d.add(
            ElementKind::Cardinality(CardLabel {
                card: parent_card,
                role: String::new(),
                line: Some(line),
                manual: false,
                at_b: true,
                ..Default::default()
            }),
            Rect::new(0.0, 0.0, 35.0, 15.0),
            "",
        );
        Some(line)
    } else {
        None
    };
    if let Some(ElementKind::Table(t)) = d.get_mut(child).map(|e| &mut e.kind) {
        for &i in &local {
            if let Some(f) = t.fields.get_mut(i) {
                f.foreign_key = true;
            }
        }
        t.constraints.push(Constraint {
            kind: ConstraintKind::ForeignKey,
            name: fk.name.clone(),
            fields: local,
            references: Some(parent),
            referenced_fields: remote,
            line,
            on_update: fk.on_update.clone(),
            on_delete: fk.on_delete.clone(),
            ..Default::default()
        });
    }
}
