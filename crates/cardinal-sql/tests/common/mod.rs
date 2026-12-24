#![allow(dead_code)]

use cardinal_core::{
    Constraint, ConstraintKind, Diagram, DiagramKind, ElementId, ElementKind, Field, Rect, Table,
};

pub fn diagram() -> Diagram {
    Diagram::new(DiagramKind::Logical, "Test")
}

pub fn f(name: &str, ty: &str) -> Field {
    Field {
        name: name.into(),
        data_type: ty.into(),
        ..Default::default()
    }
}

pub fn fc(name: &str, ty: &str, complement: &str) -> Field {
    Field {
        name: name.into(),
        data_type: ty.into(),
        complement: complement.into(),
        ..Default::default()
    }
}

pub fn pk(idx: &[usize]) -> Constraint {
    Constraint {
        kind: ConstraintKind::PrimaryKey,
        fields: idx.to_vec(),
        ..Default::default()
    }
}

pub fn uq(idx: &[usize]) -> Constraint {
    Constraint {
        kind: ConstraintKind::Unique,
        fields: idx.to_vec(),
        ..Default::default()
    }
}

pub fn named(mut constraint: Constraint, name: &str) -> Constraint {
    constraint.name = name.into();
    constraint
}

pub fn fk(idx: &[usize], to: ElementId, ref_idx: &[usize]) -> Constraint {
    Constraint {
        kind: ConstraintKind::ForeignKey,
        fields: idx.to_vec(),
        references: Some(to),
        referenced_fields: ref_idx.to_vec(),
        ..Default::default()
    }
}

pub fn fk_actions(mut constraint: Constraint, on_delete: &str, on_update: &str) -> Constraint {
    constraint.on_delete = on_delete.into();
    constraint.on_update = on_update.into();
    constraint
}

pub fn table(
    diagram: &mut Diagram,
    name: &str,
    mut fields: Vec<Field>,
    constraints: Vec<Constraint>,
) -> ElementId {
    for constraint in &constraints {
        for &i in &constraint.fields {
            if let Some(fl) = fields.get_mut(i) {
                match constraint.kind {
                    ConstraintKind::PrimaryKey => fl.primary_key = true,
                    ConstraintKind::Unique => fl.unique = true,
                    ConstraintKind::ForeignKey => fl.foreign_key = true,
                }
            }
        }
    }
    diagram.add(
        ElementKind::Table(Table {
            fields,
            constraints,
            ..Default::default()
        }),
        Rect::default(),
        name,
    )
}

pub fn table_mut(diagram: &mut Diagram, id: ElementId) -> &mut Table {
    match &mut diagram.get_mut(id).unwrap().kind {
        ElementKind::Table(table) => table,
        _ => panic!("not a table"),
    }
}

pub fn snapshot(name: &str, text: &str) {
    snapshot_file(&format!("{name}.sql"), text);
}

pub fn snapshot_file(name: &str, text: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, text).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing snapshot: {} (run with UPDATE_SNAPSHOTS=1)",
            path.display()
        )
    });
    let expected = expected.replace("\r\n", "\n");
    assert!(
        expected == text,
        "snapshot {name} differs.\n--- expected\n{expected}\n--- actual\n{text}"
    );
}
