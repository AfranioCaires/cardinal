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

pub fn named(mut c: Constraint, name: &str) -> Constraint {
    c.name = name.into();
    c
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

pub fn fk_actions(mut c: Constraint, on_delete: &str, on_update: &str) -> Constraint {
    c.on_delete = on_delete.into();
    c.on_update = on_update.into();
    c
}

pub fn table(
    d: &mut Diagram,
    name: &str,
    mut fields: Vec<Field>,
    constraints: Vec<Constraint>,
) -> ElementId {
    for c in &constraints {
        for &i in &c.fields {
            if let Some(fl) = fields.get_mut(i) {
                match c.kind {
                    ConstraintKind::PrimaryKey => fl.primary_key = true,
                    ConstraintKind::Unique => fl.unique = true,
                    ConstraintKind::ForeignKey => fl.foreign_key = true,
                }
            }
        }
    }
    d.add(
        ElementKind::Table(Table {
            fields,
            constraints,
            ..Default::default()
        }),
        Rect::default(),
        name,
    )
}

pub fn table_mut(d: &mut Diagram, id: ElementId) -> &mut Table {
    match &mut d.get_mut(id).unwrap().kind {
        ElementKind::Table(t) => t,
        _ => panic!("not a table"),
    }
}

pub fn snapshot(name: &str, text: &str) {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.sql"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&p, text).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&p).unwrap_or_else(|_| {
        panic!(
            "missing snapshot: {} (run with UPDATE_SNAPSHOTS=1)",
            p.display()
        )
    });
    let expected = expected.replace("\r\n", "\n");
    assert!(
        expected == text,
        "snapshot {name} differs.\n--- expected\n{expected}\n--- actual\n{text}"
    );
}
