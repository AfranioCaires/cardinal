//! Tests for the validation rules.

use super::*;
use cardinal_core::{edit, DiagramKind, Point};

fn rules(findings: &[Finding]) -> Vec<RuleId> {
    findings.iter().map(|f| f.rule).collect()
}
fn count(findings: &[Finding], rule_id: RuleId) -> usize {
    findings.iter().filter(|x| x.rule == rule_id).count()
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
    for rule in RuleId::all() {
        let text = serde_json::to_string(rule).unwrap();
        assert_eq!(text, format!("\"{}\"", rule.as_str()));
        assert_eq!(serde_json::from_str::<RuleId>(&text).unwrap(), *rule);
        assert_eq!(RuleId::from_str_id(rule.as_str()), Some(*rule));
        assert!(
            !rule.title().is_empty() && !rule.description().is_empty() && !rule.why().is_empty()
        );
    }
    assert_eq!(catalog().len(), RuleId::all().len());
    let cfg: Config = serde_json::from_str(r#"{"disabled":["reserved_word"]}"#).unwrap();
    assert!(!cfg.enabled(RuleId::ReservedWord));
}

#[test]
fn clean_model_has_no_findings() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let customer = entity(&mut diagram, "Customer", p(0.0, 0.0));
    let purchase = entity(&mut diagram, "Purchase", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, customer, purchase).unwrap();
    rename(&mut diagram, made[0], "Places");
    set_card(&mut diagram, made[1], Card::OneOne);
    let findings = validate(&diagram, &Config::default());
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn conceptual_errors() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let purchase = edit::create(&mut diagram, ElementKind::Entity, p(0.0, 0.0));
    rename(&mut diagram, purchase, "Purchase");
    let twin = entity(&mut diagram, "púrchase", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, purchase, twin).unwrap();
    rename(&mut diagram, made[0], "Order");
    let c2 = made[4];
    diagram.remove(&[c2]);
    edit::attach_attribute(&mut diagram, Some(made[0]), p(0.0, 100.0), false);
    edit::attach_attribute(&mut diagram, None, p(900.0, 900.0), false);
    let element_id = edit::attach_attribute(&mut diagram, Some(twin), p(500.0, 50.0), false)[0];
    if let ElementKind::Attribute(attribute) = &mut diagram.get_mut(element_id).unwrap().kind {
        attribute.multivalued = true;
    }
    rename(&mut diagram, element_id, "phone");
    let r2 = edit::create(&mut diagram, ElementKind::Relationship, p(0.0, 300.0));
    edit::connect_conceptual(&mut diagram, purchase, r2).unwrap();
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

    let findings = validate(&diagram, &Config::default());
    let rule_ids = rules(&findings);
    assert!(
        rule_ids.contains(&RuleId::EntityWithoutIdentifier),
        "{rule_ids:?}"
    );
    assert_eq!(count(&findings, RuleId::DuplicateEntityName), 1);
    assert!(rule_ids.contains(&RuleId::ReservedWord));
    assert_eq!(count(&findings, RuleId::LinkWithoutCardinality), 1);
    assert_eq!(count(&findings, RuleId::LooseAttribute), 1);
    assert_eq!(count(&findings, RuleId::MultivaluedAttribute), 1);
    assert_eq!(count(&findings, RuleId::RelationshipFewLinks), 1);
    assert_eq!(count(&findings, RuleId::RelationshipToRelationship), 1);
    assert!(findings
        .iter()
        .all(|x| !x.message.is_empty() && !x.why.is_empty()));
    assert_eq!(count(&findings, RuleId::ManyToManyWithAttributes), 0);

    let cfg = Config {
        disabled: [RuleId::EntityWithoutIdentifier, RuleId::ReservedWord]
            .into_iter()
            .collect(),
    };
    let rule_ids = rules(&validate(&diagram, &cfg));
    assert!(
        !rule_ids.contains(&RuleId::EntityWithoutIdentifier)
            && !rule_ids.contains(&RuleId::ReservedWord)
    );
}

#[test]
fn hints_and_cardinality_patterns() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let purchase = entity(&mut diagram, "Purchase", p(0.0, 0.0));
    let product = entity(&mut diagram, "Product", p(400.0, 0.0));
    let made = edit::connect_conceptual(&mut diagram, purchase, product).unwrap();
    rename(&mut diagram, made[0], "Contains");
    edit::attach_attribute(&mut diagram, Some(made[0]), p(0.0, 100.0), false);
    let second = edit::attach_attribute(&mut diagram, Some(purchase), p(100.0, 0.0), true)[0];
    rename(&mut diagram, second, "serial");
    let findings = validate(&diagram, &Config::default());
    assert_eq!(count(&findings, RuleId::ManyToManyWithAttributes), 1);
    assert_eq!(count(&findings, RuleId::CompositeIdentifier), 1);
    assert!(
        findings.iter().all(|x| x.severity == Severity::Hint),
        "{findings:#?}"
    );

    let made = edit::connect_conceptual(&mut diagram, purchase, product).unwrap();
    rename(&mut diagram, made[0], "Features");
    set_card(&mut diagram, made[1], Card::ZeroOne);
    set_card(&mut diagram, made[3], Card::ZeroOne);
    let findings = validate(&diagram, &Config::default());
    assert_eq!(count(&findings, RuleId::OneToOneBothOptional), 1);
}

#[test]
fn self_relationship_counts_twice_and_subtypes_are_exempt() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = entity(&mut diagram, "Employé", p(0.0, 0.0));
    let made = edit::self_relationship(&mut diagram, element_id);
    rename(&mut diagram, made[0], "Manages");
    let sp = edit::specialize(&mut diagram, element_id);
    rename(&mut diagram, sp[2], "Manager");
    let findings = validate(&diagram, &Config::default());
    assert!(findings.is_empty(), "{findings:#?}");

    diagram.add(
        ElementKind::Specialization(Default::default()),
        cardinal_core::Rect::new(900.0, 900.0, 40.0, 32.0),
        "",
    );
    let lonely = diagram.lines_of(sp[2]).next().unwrap().id;
    diagram.remove(&[lonely]);
    let findings = validate(&diagram, &Config::default());
    assert_eq!(
        count(&findings, RuleId::SpecializationWithoutGeneral),
        1,
        "{findings:#?}"
    );
    assert_eq!(
        count(&findings, RuleId::SpecializationWithoutSubtypes),
        1,
        "{findings:#?}"
    );
    assert_eq!(count(&findings, RuleId::EntityWithoutIdentifier), 1);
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
    if let ElementKind::Table(table) = &mut diagram.get_mut(c1).unwrap().kind {
        table.fields[0].data_type = String::new();
        table.fields[2].data_type = "VARCHAR(10)".into();
        table.fields[1].name = "order".into();
    }
    let findings = validate(&diagram, &Config::default());
    assert_eq!(count(&findings, RuleId::TableWithoutFields), 1);
    assert_eq!(
        count(&findings, RuleId::TableWithoutPrimaryKey),
        1,
        "{findings:#?}"
    );
    assert_eq!(count(&findings, RuleId::FieldWithoutType), 1);
    assert_eq!(
        count(&findings, RuleId::ForeignKeyMismatch),
        1,
        "{findings:#?}"
    );
    assert_eq!(count(&findings, RuleId::DuplicateTableName), 1);
    assert_eq!(count(&findings, RuleId::NonPortableName), 2);
    assert_eq!(count(&findings, RuleId::ReservedWord), 2);

    if let ElementKind::Table(table) = &mut diagram.get_mut(c1).unwrap().kind {
        table.fields[1].name = cardinal_i18n::tr!("core.new_name.field").to_uppercase();
    }
    let findings = validate(&diagram, &Config::default());
    assert_eq!(
        count(&findings, RuleId::DuplicateFieldName),
        1,
        "{findings:#?}"
    );
}

#[test]
fn fk_count_and_cycles() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    diagram.extra.insert(
        cardinal_core::extra::INDEX_FOREIGN_KEYS.into(),
        "true".into(),
    );
    let first = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let second = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    rename(&mut diagram, first, "a");
    rename(&mut diagram, second, "b");
    edit::add_field(&mut diagram, first, true, false);
    edit::add_field(&mut diagram, second, true, false);
    edit::connect_tables(&mut diagram, first, second).unwrap();
    edit::connect_tables(&mut diagram, second, first).unwrap();
    assert!(validate(&diagram, &Config::default()).is_empty());
    for (id, fi) in [(first, 1), (second, 1)] {
        if let ElementKind::Table(table) = &mut diagram.get_mut(id).unwrap().kind {
            table.fields[fi].complement = "NOT NULL".into();
        }
    }
    let findings = validate(&diagram, &Config::default());
    assert_eq!(rules(&findings), vec![RuleId::NotNullForeignKeyCycle]);
    assert_eq!(findings[0].elements.len(), 2);
    edit::add_field(&mut diagram, second, true, false);
    let findings = validate(&diagram, &Config::default());
    assert_eq!(
        count(&findings, RuleId::ForeignKeyMismatch),
        1,
        "{findings:#?}"
    );
}

#[test]
fn unindexed_foreign_keys_are_hinted_until_the_diagram_indexes_them() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let orders = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let clients = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    rename(&mut diagram, orders, "orders");
    rename(&mut diagram, clients, "clients");
    edit::add_field(&mut diagram, orders, true, false);
    edit::add_field(&mut diagram, clients, true, false);
    edit::connect_tables(&mut diagram, orders, clients).unwrap();
    let findings = validate(&diagram, &Config::default());
    assert_eq!(
        rules(&findings),
        vec![RuleId::ForeignKeyWithoutIndex],
        "{findings:#?}"
    );
    assert_eq!(findings[0].fix, Some(Fix::IndexForeignKeys));
    assert_eq!(findings[0].elements, vec![orders]);
    diagram.extra.insert(
        cardinal_core::extra::INDEX_FOREIGN_KEYS.into(),
        "true".into(),
    );
    assert!(validate(&diagram, &Config::default()).is_empty());
}

#[test]
fn a_foreign_key_a_key_starts_with_needs_no_index() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "t");
    let items = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let orders = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    rename(&mut diagram, items, "items");
    rename(&mut diagram, orders, "orders");
    edit::add_field(&mut diagram, orders, true, false);
    edit::connect_tables(&mut diagram, items, orders).unwrap();
    if let ElementKind::Table(table) = &mut diagram.get_mut(items).unwrap().kind {
        table.fields[0].primary_key = true;
    }
    let findings = validate(&diagram, &Config::default());
    assert_eq!(
        count(&findings, RuleId::ForeignKeyWithoutIndex),
        0,
        "{findings:#?}"
    );
}

#[test]
fn entities_outside_every_relationship_are_loose() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "c");
    let alone = entity(&mut diagram, "lonely", p(0.0, 0.0));
    let findings = validate(&diagram, &Config::default());
    assert_eq!(
        count(&findings, RuleId::LooseEntity),
        0,
        "a single entity is a model in progress"
    );
    let other = entity(&mut diagram, "other", p(400.0, 0.0));
    let findings = validate(&diagram, &Config::default());
    let loose: Vec<ElementId> = findings
        .iter()
        .filter(|x| x.rule == RuleId::LooseEntity)
        .map(|x| x.elements[0])
        .collect();
    assert_eq!(loose, vec![alone, other]);
}

#[test]
fn findings_with_an_obvious_repair_carry_it() {
    let mut logical = Diagram::new(DiagramKind::Logical, "t");
    let empty = edit::create(
        &mut logical,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    let keyless = edit::create(
        &mut logical,
        ElementKind::Table(Table::default()),
        p(400.0, 0.0),
    );
    rename(&mut logical, empty, "empty");
    rename(&mut logical, keyless, "keyless");
    edit::add_field(&mut logical, keyless, false, false);
    edit::add_field(&mut logical, keyless, false, false);
    if let ElementKind::Table(table) = &mut logical.get_mut(keyless).unwrap().kind {
        table.fields[1].data_type = String::new();
    }
    let findings = validate(&logical, &Config::default());
    let fix = |r: RuleId| findings.iter().find(|x| x.rule == r).and_then(|x| x.fix);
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
    let findings = validate(&diagram, &Config::default());
    let no_id = findings
        .iter()
        .find(|x| x.rule == RuleId::EntityWithoutIdentifier)
        .unwrap();
    assert_eq!(no_id.fix, Some(Fix::AddIdentifier));
}

#[test]
fn repairs_clear_the_findings_they_answer() {
    let mut logical = Diagram::new(DiagramKind::Logical, "l");
    let table = edit::create(
        &mut logical,
        ElementKind::Table(Table::default()),
        p(0.0, 0.0),
    );
    rename(&mut logical, table, "orders");
    edit::add_field(&mut logical, table, false, false);
    if let ElementKind::Table(t) = &mut logical.get_mut(table).unwrap().kind {
        t.fields[0].data_type = String::new();
    }
    for fix in [Fix::AddPrimaryKey, Fix::SetFieldType { field: 0 }] {
        assert!(!fix.label().is_empty());
        repair(&mut logical, table, fix, FIELD_TYPES[1]);
    }
    let left = rules(&validate(&logical, &Config::default()));
    assert!(!left.contains(&RuleId::TableWithoutPrimaryKey));
    assert!(!left.contains(&RuleId::FieldWithoutType));
    let ElementKind::Table(t) = &logical.get(table).unwrap().kind else {
        panic!("not a table");
    };
    assert_eq!(t.fields[0].data_type, "VARCHAR(100)");
}

fn finding(rule: RuleId, severity: Severity, message: &str) -> Finding {
    Finding {
        rule,
        severity,
        elements: Vec::new(),
        message: message.into(),
        why: String::new(),
        fix: None,
    }
}

#[test]
fn findings_group_by_severity_in_order() {
    let findings = [
        finding(RuleId::all()[0], Severity::Hint, "h1"),
        finding(RuleId::all()[0], Severity::Error, "e1"),
        finding(RuleId::all()[0], Severity::Hint, "h2"),
        finding(RuleId::all()[0], Severity::Error, "e2"),
    ];
    let groups = group_by_severity(&findings);
    let shape: Vec<(Severity, Vec<&str>)> = groups
        .iter()
        .map(|(severity, group)| {
            (
                *severity,
                group.iter().map(|f| f.message.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        vec![
            (Severity::Error, vec!["e1", "e2"]),
            (Severity::Hint, vec!["h1", "h2"])
        ]
    );
    assert!(group_by_severity(&[]).is_empty());
}
