//! Tests for the validation rules.

use super::*;
use cardinal_core::{edit, DiagramKind, Point};

fn rules(f: &[Finding]) -> Vec<RuleId> {
    f.iter().map(|f| f.rule).collect()
}
fn count(f: &[Finding], rule_id: RuleId) -> usize {
    f.iter().filter(|x| x.rule == rule_id).count()
}
fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}
fn rename(diagram: &mut Diagram, id: ElementId, text: &str) {
    diagram.get_mut(id).unwrap().text = text.into();
}
fn set_card(diagram: &mut Diagram, line: ElementId, card: Card) {
    let cid = diagram.card_of_line(line).unwrap().id;
    if let ElementKind::Cardinality(cl) = &mut diagram.get_mut(cid).unwrap().kind {
        cl.card = card;
    }
}
fn entity(diagram: &mut Diagram, name: &str, at: Point) -> ElementId {
    let element_id = edit::create(diagram, ElementKind::Entity, at);
    rename(diagram, element_id, name);
    let made = edit::attach_attribute(diagram, Some(element_id), p(at.x + 100.0, at.y), true);
    rename(diagram, made[0], &format!("id_{name}"));
    element_id
}

#[test]
fn rule_ids_are_stable_and_documented() {
    for r in RuleId::all() {
        let text = serde_json::to_string(r).unwrap();
        assert_eq!(text, format!("\"{}\"", r.as_str()));
        assert_eq!(serde_json::from_str::<RuleId>(&text).unwrap(), *r);
        assert_eq!(RuleId::from_str_id(r.as_str()), Some(*r));
        assert!(!r.title().is_empty() && !r.description().is_empty() && !r.why().is_empty());
    }
    assert_eq!(catalog().len(), RuleId::all().len());
    let cfg: Config = serde_json::from_str(r#"{"disabled":["reserved_word"]}"#).unwrap();
    assert!(!cfg.enabled(RuleId::ReservedWord));
}

#[test]
fn clean_model_has_no_findings() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = entity(&mut diagram, "Customer", p(0.0, 0.0));
    let element_id = entity(&mut diagram, "Purchase", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, a, element_id).unwrap();
    rename(&mut diagram, made[0], "Places");
    set_card(&mut diagram, made[1], Card::OneOne);
    let f = validate(&diagram, &Config::default());
    assert!(f.is_empty(), "{f:#?}");
}

#[test]
fn conceptual_errors() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = edit::create(&mut diagram, ElementKind::Entity, p(0.0, 0.0));
    rename(&mut diagram, a, "Purchase");
    let b = entity(&mut diagram, "púrchase", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, a, b).unwrap();
    rename(&mut diagram, made[0], "Order");
    let c2 = made[4];
    diagram.remove(&[c2]);
    edit::attach_attribute(&mut diagram, Some(made[0]), p(0.0, 100.0), false);
    edit::attach_attribute(&mut diagram, None, p(900.0, 900.0), false);
    let element_id = edit::attach_attribute(&mut diagram, Some(b), p(500.0, 50.0), false)[0];
    if let ElementKind::Attribute(attribute) = &mut diagram.get_mut(element_id).unwrap().kind {
        attribute.multivalued = true;
    }
    rename(&mut diagram, element_id, "phone");
    let r2 = edit::create(&mut diagram, ElementKind::Relationship, p(0.0, 300.0));
    edit::connect_conceptual(&mut diagram, a, r2).unwrap();
    diagram.add(
        ElementKind::Line(cardinal_core::Line {
            a: cardinal_core::LineEnd {
                element: Some(r2),
                arrow: false,
                ..Default::default()
            },
            line_end: cardinal_core::LineEnd {
                element: Some(made[0]),
                arrow: false,
                ..Default::default()
            },
            ..Default::default()
        }),
        Default::default(),
        "",
    );

    let f = validate(&diagram, &Config::default());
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
    let r = rules(&validate(&diagram, &cfg));
    assert!(!r.contains(&RuleId::EntityWithoutIdentifier) && !r.contains(&RuleId::ReservedWord));
}

#[test]
fn hints_and_cardinality_patterns() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let a = entity(&mut diagram, "Purchase", p(0.0, 0.0));
    let element_id = entity(&mut diagram, "Product", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, a, element_id).unwrap();
    rename(&mut diagram, made[0], "Contains");
    edit::attach_attribute(&mut diagram, Some(made[0]), p(0.0, 100.0), false);
    let second = edit::attach_attribute(&mut diagram, Some(a), p(100.0, 0.0), true)[0];
    rename(&mut diagram, second, "serial");
    let f = validate(&diagram, &Config::default());
    assert_eq!(count(&f, RuleId::ManyToManyWithAttributes), 1);
    assert_eq!(count(&f, RuleId::CompositeIdentifier), 1);
    assert!(f.iter().all(|x| x.severity == Severity::Hint), "{f:#?}");

    let made = edit::connect_conceptual(&mut diagram, a, element_id).unwrap();
    rename(&mut diagram, made[0], "Features");
    set_card(&mut diagram, made[1], Card::ZeroOne);
    set_card(&mut diagram, made[3], Card::ZeroOne);
    let f = validate(&diagram, &Config::default());
    assert_eq!(count(&f, RuleId::OneToOneBothOptional), 1);
}

#[test]
fn self_relationship_counts_twice_and_subtypes_are_exempt() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = entity(&mut diagram, "Employé", p(0.0, 0.0));
    let made = edit::self_relationship(&mut diagram, element_id);
    rename(&mut diagram, made[0], "Manages");
    let sp = edit::specialize(&mut diagram, element_id);
    rename(&mut diagram, sp[2], "Manager");
    let f = validate(&diagram, &Config::default());
    assert!(f.is_empty(), "{f:#?}");

    diagram.add(
        ElementKind::Specialization(Default::default()),
        cardinal_core::Rect::new(900.0, 900.0, 40.0, 32.0),
        "",
    );
    let lonely = diagram.lines_of(sp[2]).next().unwrap().id;
    diagram.remove(&[lonely]);
    let f = validate(&diagram, &Config::default());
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
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let p1 = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let c1 = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    let empty = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(800.0, 0.0),
    );
    rename(&mut diagram, p1, "Employé");
    rename(&mut diagram, c1, "employe");
    rename(&mut diagram, empty, "user");
    edit::add_field(&mut diagram, p1, true, false);
    edit::add_field(&mut diagram, c1, false, false);
    edit::add_field(&mut diagram, c1, false, false);
    edit::connect_tables(&mut diagram, c1, p1).unwrap();
    if let ElementKind::Table(t) = &mut diagram.get_mut(c1).unwrap().kind {
        t.fields[0].data_type = String::new();
        t.fields[2].data_type = "VARCHAR(10)".into();
        t.fields[1].name = "order".into();
    }
    let f = validate(&diagram, &Config::default());
    assert_eq!(count(&f, RuleId::TableWithoutFields), 1);
    assert_eq!(count(&f, RuleId::TableWithoutPrimaryKey), 1, "{f:#?}");
    assert_eq!(count(&f, RuleId::FieldWithoutType), 1);
    assert_eq!(count(&f, RuleId::ForeignKeyMismatch), 1, "{f:#?}");
    assert_eq!(count(&f, RuleId::DuplicateTableName), 1);
    assert_eq!(count(&f, RuleId::NonPortableName), 2);
    assert_eq!(count(&f, RuleId::ReservedWord), 2);

    if let ElementKind::Table(table) = &mut diagram.get_mut(c1).unwrap().kind {
        table.fields[1].name = cardinal_i18n::tr!("core.new_name.field").to_uppercase();
    }
    let f = validate(&diagram, &Config::default());
    assert_eq!(count(&f, RuleId::DuplicateFieldName), 1, "{f:#?}");
}

#[test]
fn fk_count_and_cycles() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    diagram.extra.insert(
        cardinal_core::extra::INDEX_FOREIGN_KEYS.into(),
        "true".into(),
    );
    let a = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let element_id = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    rename(&mut diagram, a, "a");
    rename(&mut diagram, element_id, "b");
    edit::add_field(&mut diagram, a, true, false);
    edit::add_field(&mut diagram, element_id, true, false);
    edit::connect_tables(&mut diagram, a, element_id).unwrap();
    edit::connect_tables(&mut diagram, element_id, a).unwrap();
    assert!(validate(&diagram, &Config::default()).is_empty());
    for (t, fi) in [(a, 1), (element_id, 1)] {
        if let ElementKind::Table(table) = &mut diagram.get_mut(t).unwrap().kind {
            table.fields[fi].complement = "NOT NULL".into();
        }
    }
    let f = validate(&diagram, &Config::default());
    assert_eq!(rules(&f), vec![RuleId::NotNullForeignKeyCycle]);
    assert_eq!(f[0].elements.len(), 2);
    edit::add_field(&mut diagram, element_id, true, false);
    let f = validate(&diagram, &Config::default());
    assert_eq!(count(&f, RuleId::ForeignKeyMismatch), 1, "{f:#?}");
}

#[test]
fn unindexed_foreign_keys_are_hinted_until_the_diagram_indexes_them() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let a = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let element_id = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    rename(&mut diagram, a, "orders");
    rename(&mut diagram, element_id, "clients");
    edit::add_field(&mut diagram, a, true, false);
    edit::add_field(&mut diagram, element_id, true, false);
    edit::connect_tables(&mut diagram, a, element_id).unwrap();
    let f = validate(&diagram, &Config::default());
    assert_eq!(rules(&f), vec![RuleId::ForeignKeyWithoutIndex], "{f:#?}");
    assert_eq!(f[0].fix, Some(Fix::IndexForeignKeys));
    assert_eq!(f[0].elements, vec![a]);
    diagram.extra.insert(
        cardinal_core::extra::INDEX_FOREIGN_KEYS.into(),
        "true".into(),
    );
    assert!(validate(&diagram, &Config::default()).is_empty());
}

#[test]
fn a_foreign_key_a_key_starts_with_needs_no_index() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let a = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let element_id = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    rename(&mut diagram, a, "items");
    rename(&mut diagram, element_id, "orders");
    edit::add_field(&mut diagram, element_id, true, false);
    edit::connect_tables(&mut diagram, a, element_id).unwrap();
    if let ElementKind::Table(table) = &mut diagram.get_mut(a).unwrap().kind {
        table.fields[0].primary_key = true;
    }
    let f = validate(&diagram, &Config::default());
    assert_eq!(count(&f, RuleId::ForeignKeyWithoutIndex), 0, "{f:#?}");
}

#[test]
fn entities_outside_every_relationship_are_loose() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "c");
    let alone = entity(&mut diagram, "lonely", p(0.0, 0.0));
    let f = validate(&diagram, &Config::default());
    assert_eq!(
        count(&f, RuleId::LooseEntity),
        0,
        "a single entity is a model in progress"
    );
    let other = entity(&mut diagram, "other", p(400.0, 0.0));
    let f = validate(&diagram, &Config::default());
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
    if let ElementKind::Table(table) = &mut d.get_mut(keyless).unwrap().kind {
        table.fields[1].data_type = String::new();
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

    let mut diagram = Diagram::new(DiagramKind::Conceptual, "c");
    let element_id = edit::create(&mut diagram, ElementKind::Entity, p(0.0, 0.0));
    rename(&mut diagram, element_id, "client");
    let f = validate(&diagram, &Config::default());
    let no_id = f
        .iter()
        .find(|x| x.rule == RuleId::EntityWithoutIdentifier)
        .unwrap();
    assert_eq!(no_id.fix, Some(Fix::AddIdentifier));
}
