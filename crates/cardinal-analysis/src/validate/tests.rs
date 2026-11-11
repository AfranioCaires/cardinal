//! Tests for the validation rules.

use super::*;
use cardinal_core::{edit, DiagramKind, Point};

fn rules(f: &[Finding]) -> Vec<RuleId> {
    f.iter().map(|f| f.rule).collect()
}
fn count(f: &[Finding], r: RuleId) -> usize {
    f.iter().filter(|x| x.rule == r).count()
}
fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}
fn rename(d: &mut Diagram, id: ElementId, n: &str) {
    d.get_mut(id).unwrap().text = n.into();
}
fn set_card(d: &mut Diagram, line: ElementId, c: Card) {
    let cid = d.card_of_line(line).unwrap().id;
    if let ElementKind::Cardinality(cl) = &mut d.get_mut(cid).unwrap().kind {
        cl.card = c;
    }
}
fn entity(d: &mut Diagram, name: &str, at: Point) -> ElementId {
    let e = edit::create(d, ElementKind::Entity, at);
    rename(d, e, name);
    let made = edit::attach_attribute(d, Some(e), p(at.x + 100.0, at.y), true);
    rename(d, made[0], &format!("id_{name}"));
    e
}

#[test]
fn rule_ids_are_stable_and_documented() {
    for r in RuleId::all() {
        let s = serde_json::to_string(r).unwrap();
        assert_eq!(s, format!("\"{}\"", r.as_str()));
        assert_eq!(serde_json::from_str::<RuleId>(&s).unwrap(), *r);
        assert_eq!(RuleId::from_str_id(r.as_str()), Some(*r));
        assert!(!r.title().is_empty() && !r.description().is_empty() && !r.why().is_empty());
    }
    assert_eq!(catalog().len(), RuleId::all().len());
    let cfg: Config = serde_json::from_str(r#"{"disabled":["reserved_word"]}"#).unwrap();
    assert!(!cfg.enabled(RuleId::ReservedWord));
}

#[test]
fn clean_model_has_no_findings() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = entity(&mut d, "Customer", p(0.0, 0.0));
    let b = entity(&mut d, "Purchase", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut d, a, b).unwrap();
    rename(&mut d, made[0], "Places");
    set_card(&mut d, made[1], Card::OneOne);
    let f = validate(&d, &Config::default());
    assert!(f.is_empty(), "{f:#?}");
}

#[test]
fn conceptual_errors() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut d, ElementKind::Entity, p(0.0, 0.0));
    rename(&mut d, a, "Purchase");
    let b = entity(&mut d, "púrchase", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut d, a, b).unwrap();
    rename(&mut d, made[0], "Order");
    let c2 = made[4];
    d.remove(&[c2]);
    edit::attach_attribute(&mut d, Some(made[0]), p(0.0, 100.0), false);
    edit::attach_attribute(&mut d, None, p(900.0, 900.0), false);
    let m = edit::attach_attribute(&mut d, Some(b), p(500.0, 50.0), false)[0];
    if let ElementKind::Attribute(x) = &mut d.get_mut(m).unwrap().kind {
        x.multivalued = true;
    }
    rename(&mut d, m, "phone");
    let r2 = edit::create(&mut d, ElementKind::Relationship, p(0.0, 300.0));
    edit::connect_conceptual(&mut d, a, r2).unwrap();
    d.add(
        ElementKind::Line(cardinal_core::Line {
            a: cardinal_core::LineEnd {
                element: Some(r2),
                arrow: false,
                ..Default::default()
            },
            b: cardinal_core::LineEnd {
                element: Some(made[0]),
                arrow: false,
                ..Default::default()
            },
            ..Default::default()
        }),
        Default::default(),
        "",
    );

    let f = validate(&d, &Config::default());
    let r = rules(&f);
    assert!(r.contains(&RuleId::EntityWithoutIdentifier), "{r:?}");
    assert_eq!(count(&f, RuleId::DuplicateEntityName), 1);
    assert!(r.contains(&RuleId::ReservedWord));
    assert_eq!(count(&f, RuleId::LinkWithoutCardinality), 1);
    assert_eq!(count(&f, RuleId::LooseAttribute), 1);
    assert_eq!(count(&f, RuleId::MultivaluedAttribute), 1);
    assert_eq!(count(&f, RuleId::RelationshipFewLinks), 1);
    assert_eq!(count(&f, RuleId::RelationshipToRelationship), 1);
    assert!(f.iter().all(|x| !x.message.is_empty() && !x.why.is_empty()));
    assert_eq!(count(&f, RuleId::ManyToManyWithAttributes), 0);

    let cfg = Config {
        disabled: [RuleId::EntityWithoutIdentifier, RuleId::ReservedWord]
            .into_iter()
            .collect(),
    };
    let r = rules(&validate(&d, &cfg));
    assert!(!r.contains(&RuleId::EntityWithoutIdentifier) && !r.contains(&RuleId::ReservedWord));
}

#[test]
fn hints_and_cardinality_patterns() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = entity(&mut d, "Purchase", p(0.0, 0.0));
    let b = entity(&mut d, "Product", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut d, a, b).unwrap();
    rename(&mut d, made[0], "Contains");
    edit::attach_attribute(&mut d, Some(made[0]), p(0.0, 100.0), false);
    let second = edit::attach_attribute(&mut d, Some(a), p(100.0, 0.0), true)[0];
    rename(&mut d, second, "serial");
    let f = validate(&d, &Config::default());
    assert_eq!(count(&f, RuleId::ManyToManyWithAttributes), 1);
    assert_eq!(count(&f, RuleId::CompositeIdentifier), 1);
    assert!(f.iter().all(|x| x.severity == Severity::Hint), "{f:#?}");

    let made = edit::connect_conceptual(&mut d, a, b).unwrap();
    rename(&mut d, made[0], "Features");
    set_card(&mut d, made[1], Card::ZeroOne);
    set_card(&mut d, made[3], Card::ZeroOne);
    let f = validate(&d, &Config::default());
    assert_eq!(count(&f, RuleId::OneToOneBothOptional), 1);
}

#[test]
fn self_relationship_counts_twice_and_subtypes_are_exempt() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let a = entity(&mut d, "Employé", p(0.0, 0.0));
    let made = edit::self_relationship(&mut d, a);
    rename(&mut d, made[0], "Manages");
    let sp = edit::specialize(&mut d, a);
    rename(&mut d, sp[2], "Manager");
    let f = validate(&d, &Config::default());
    assert!(f.is_empty(), "{f:#?}");

    d.add(
        ElementKind::Specialization(Default::default()),
        cardinal_core::Rect::new(900.0, 900.0, 40.0, 32.0),
        "",
    );
    let lonely = d.lines_of(sp[2]).next().unwrap().id;
    d.remove(&[lonely]);
    let f = validate(&d, &Config::default());
    assert_eq!(count(&f, RuleId::SpecializationWithoutGeneral), 1, "{f:#?}");
    assert_eq!(
        count(&f, RuleId::SpecializationWithoutSubtypes),
        1,
        "{f:#?}"
    );
    assert_eq!(count(&f, RuleId::EntityWithoutIdentifier), 1);
}

#[test]
fn logical_rules() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let p1 = edit::create(&mut d, ElementKind::Table(Table::default()), p(0.0, 0.0));
    let c1 = edit::create(&mut d, ElementKind::Table(Table::default()), p(400.0, 0.0));
    let empty = edit::create(&mut d, ElementKind::Table(Table::default()), p(800.0, 0.0));
    rename(&mut d, p1, "Employé");
    rename(&mut d, c1, "employe");
    rename(&mut d, empty, "user");
    edit::add_field(&mut d, p1, true, false);
    edit::add_field(&mut d, c1, false, false);
    edit::add_field(&mut d, c1, false, false);
    edit::connect_tables(&mut d, c1, p1).unwrap();
    if let ElementKind::Table(t) = &mut d.get_mut(c1).unwrap().kind {
        t.fields[0].data_type = String::new();
        t.fields[2].data_type = "VARCHAR(10)".into();
        t.fields[1].name = "order".into();
    }
    let f = validate(&d, &Config::default());
    assert_eq!(count(&f, RuleId::TableWithoutFields), 1);
    assert_eq!(count(&f, RuleId::TableWithoutPrimaryKey), 1, "{f:#?}");
    assert_eq!(count(&f, RuleId::FieldWithoutType), 1);
    assert_eq!(count(&f, RuleId::ForeignKeyMismatch), 1, "{f:#?}");
    assert_eq!(count(&f, RuleId::DuplicateTableName), 1);
    assert_eq!(count(&f, RuleId::NonPortableName), 2);
    assert_eq!(count(&f, RuleId::ReservedWord), 2);

    if let ElementKind::Table(t) = &mut d.get_mut(c1).unwrap().kind {
        t.fields[1].name = cardinal_i18n::tr!("core.new_name.field").to_uppercase();
    }
    let f = validate(&d, &Config::default());
    assert_eq!(count(&f, RuleId::DuplicateFieldName), 1, "{f:#?}");
}

#[test]
fn fk_count_and_cycles() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    d.extra.insert(
        cardinal_core::extra::INDEX_FOREIGN_KEYS.into(),
        "true".into(),
    );
    let a = edit::create(&mut d, ElementKind::Table(Table::default()), p(0.0, 0.0));
    let b = edit::create(&mut d, ElementKind::Table(Table::default()), p(400.0, 0.0));
    rename(&mut d, a, "a");
    rename(&mut d, b, "b");
    edit::add_field(&mut d, a, true, false);
    edit::add_field(&mut d, b, true, false);
    edit::connect_tables(&mut d, a, b).unwrap();
    edit::connect_tables(&mut d, b, a).unwrap();
    assert!(validate(&d, &Config::default()).is_empty());
    for (t, fi) in [(a, 1), (b, 1)] {
        if let ElementKind::Table(t) = &mut d.get_mut(t).unwrap().kind {
            t.fields[fi].complement = "NOT NULL".into();
        }
    }
    let f = validate(&d, &Config::default());
    assert_eq!(rules(&f), vec![RuleId::NotNullForeignKeyCycle]);
    assert_eq!(f[0].elements.len(), 2);
    edit::add_field(&mut d, b, true, false);
    let f = validate(&d, &Config::default());
    assert_eq!(count(&f, RuleId::ForeignKeyMismatch), 1, "{f:#?}");
}

#[test]
fn unindexed_foreign_keys_are_hinted_until_the_diagram_indexes_them() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let a = edit::create(&mut d, ElementKind::Table(Table::default()), p(0.0, 0.0));
    let b = edit::create(&mut d, ElementKind::Table(Table::default()), p(400.0, 0.0));
    rename(&mut d, a, "orders");
    rename(&mut d, b, "clients");
    edit::add_field(&mut d, a, true, false);
    edit::add_field(&mut d, b, true, false);
    edit::connect_tables(&mut d, a, b).unwrap();
    let f = validate(&d, &Config::default());
    assert_eq!(rules(&f), vec![RuleId::ForeignKeyWithoutIndex], "{f:#?}");
    assert_eq!(f[0].fix, Some(Fix::IndexForeignKeys));
    assert_eq!(f[0].elements, vec![a]);
    d.extra.insert(
        cardinal_core::extra::INDEX_FOREIGN_KEYS.into(),
        "true".into(),
    );
    assert!(validate(&d, &Config::default()).is_empty());
}

#[test]
fn a_foreign_key_a_key_starts_with_needs_no_index() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let a = edit::create(&mut d, ElementKind::Table(Table::default()), p(0.0, 0.0));
    let b = edit::create(&mut d, ElementKind::Table(Table::default()), p(400.0, 0.0));
    rename(&mut d, a, "items");
    rename(&mut d, b, "orders");
    edit::add_field(&mut d, b, true, false);
    edit::connect_tables(&mut d, a, b).unwrap();
    if let ElementKind::Table(t) = &mut d.get_mut(a).unwrap().kind {
        t.fields[0].primary_key = true;
    }
    let f = validate(&d, &Config::default());
    assert_eq!(count(&f, RuleId::ForeignKeyWithoutIndex), 0, "{f:#?}");
}

#[test]
fn entities_outside_every_relationship_are_loose() {
    let mut d = Diagram::new(DiagramKind::Conceptual, "c");
    let alone = entity(&mut d, "lonely", p(0.0, 0.0));
    let f = validate(&d, &Config::default());
    assert_eq!(
        count(&f, RuleId::LooseEntity),
        0,
        "a single entity is a model in progress"
    );
    let other = entity(&mut d, "other", p(400.0, 0.0));
    let f = validate(&d, &Config::default());
    let loose: Vec<ElementId> = f
        .iter()
        .filter(|x| x.rule == RuleId::LooseEntity)
        .map(|x| x.elements[0])
        .collect();
    assert_eq!(loose, vec![alone, other]);
}

#[test]
fn findings_with_an_obvious_repair_carry_it() {
    let mut d = Diagram::new(DiagramKind::Logical, "t");
    let empty = edit::create(&mut d, ElementKind::Table(Table::default()), p(0.0, 0.0));
    let keyless = edit::create(&mut d, ElementKind::Table(Table::default()), p(400.0, 0.0));
    rename(&mut d, empty, "empty");
    rename(&mut d, keyless, "keyless");
    edit::add_field(&mut d, keyless, false, false);
    edit::add_field(&mut d, keyless, false, false);
    if let ElementKind::Table(t) = &mut d.get_mut(keyless).unwrap().kind {
        t.fields[1].data_type = String::new();
    }
    let f = validate(&d, &Config::default());
    let fix = |r: RuleId| f.iter().find(|x| x.rule == r).and_then(|x| x.fix);
    assert_eq!(fix(RuleId::TableWithoutFields), Some(Fix::AddField));
    assert_eq!(
        fix(RuleId::TableWithoutPrimaryKey),
        Some(Fix::AddPrimaryKey)
    );
    assert_eq!(
        fix(RuleId::FieldWithoutType),
        Some(Fix::SetFieldType { field: 1 })
    );

    let mut c = Diagram::new(DiagramKind::Conceptual, "c");
    let e = edit::create(&mut c, ElementKind::Entity, p(0.0, 0.0));
    rename(&mut c, e, "client");
    let f = validate(&c, &Config::default());
    let no_id = f
        .iter()
        .find(|x| x.rule == RuleId::EntityWithoutIdentifier)
        .unwrap();
    assert_eq!(no_id.fix, Some(Fix::AddIdentifier));
}

#[test]
fn old_severity_spellings_still_deserialize() {
    let read = |s: &str| serde_json::from_str::<Severity>(&format!("\"{s}\"")).unwrap();
    assert_eq!(read("erro"), Severity::Error);
    assert_eq!(read("aviso"), Severity::Warning);
    assert_eq!(read("dica"), Severity::Hint);
    assert_eq!(read("error"), Severity::Error);
}
