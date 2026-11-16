use cardinal_core::*;
use cardinal_interop::dsl;

const CONCEPTUAL_SOURCE: &str = r##"
model conceptual "Shop" author "Ana" note "Résumé for lesson 3"

entity Customer description "Who buys at the store" {
  *Id: INT;
  Name: VARCHAR(80);
  ?Nickname;
  Phone (1,n);
  Address {
    Street;
    City note "no abbreviations";
  }
  Résumé;
}
entity Loose;
entity Order { *Number: INT; Date: "date"; }
entity Product { *Id: INT; Price: DECIMAL(10,2); }
entity Employee { *Badge: INT; }
entity "Natural Person";
entity "Legal Person";
entity Driver;
entity Mechanic;
entity Student;
entity Course;
entity Person;
entity Company;
entity Owner;

relationship Places (Customer (1,1), Order (0,n));
relationship Contains (Order (0,n), Product (0,n)) {
  Quantity: INT;
}
relationship Manages (Employee (0,1) as manager,
                      Employee (0,n) as subordinate);

associative Enrollment (Student (0,n), Course (0,n)) relationship Takes {
  Grade: DECIMAL(4,2);
}
relationship Uses (Enrollment (0,n), Product (0,1));

specialization Customer (total, exclusive) -> "Natural Person", "Legal Person";
specialization of Employee (partial, overlapping) label d -> Driver, Mechanic;
union Owner (partial, exclusive) -> Person, Company;

attribute Floating;
text "Review with the customer" title "Pending";
legend "Colors" {
  "Important" color "#CC0033";
  "Optional" color "#0099997F";
  "No color";
}
"##;

const LOGICAL_SOURCE: &str = r#"
model logical "Shop"

table Customer {
  Id: INT pk;
  Name: VARCHAR(80) complement "NOT NULL";
  SSN: CHAR(11) unique;
}

table Product {
  Id: INT pk;
}

table Order {
  Number: INT pk;
  Date: DATE;
  Customer: INT fk;
  fk (Customer) -> Customer (Id) on delete "CASCADE" on update "NO ACTION";
}

table Item {
  Order: INT;
  Product: INT;
  separator;
  Quantity: INT;
  pk (Order, Product) name "pk_item";
  fk (Order) -> Order cardinality (1,n) (1,1);
  fk (#1) -> Product (Id) on delete "RESTRICT" no link;
}

table Log {
  Happened: TIMESTAMP pk;
  no constraints;
}

link Customer -- Item cardinality (0,n) (1,1);
text "Shop tables";
"#;

const PORTUGUESE_SOURCE: &str = r#"
modelo conceitual "Loja"
entity Cliente { *Código: INT; ?Apelido; }
entity Pedido;
relationship Faz (Cliente (1,1), Pedido (0,n));
especialização de Cliente (total, disjunta) -> Pedido;
"#;

const ENGLISH_EQUIVALENT: &str = r#"
model conceptual "Loja"
entity Cliente { *Código: INT; ?Apelido; }
entity Pedido;
relationship Faz (Cliente (1,1), Pedido (0,n));
specialization of Cliente (total, exclusive) -> Pedido;
"#;

fn by_text<'a>(diagram: &'a Diagram, text: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| e.text == text && !e.kind.is_connector())
        .unwrap_or_else(|| panic!("{text:?} not found"))
}

fn attr<'a>(diagram: &'a Diagram, text: &str) -> &'a Attribute {
    match &by_text(diagram, text).kind {
        ElementKind::Attribute(attribute) => attribute,
        kind => panic!("{text} is {}", kind.label()),
    }
}

fn round_trip(text: &str) -> Diagram {
    let diagram = dsl::parse(text)
        .unwrap_or_else(|e| panic!("{e:#?}"))
        .diagram;
    let p1 = dsl::print(&diagram);
    let d2 = dsl::parse(&p1)
        .unwrap_or_else(|e| panic!("{e:#?}\n{p1}"))
        .diagram;
    assert_eq!(p1, dsl::print(&d2));
    diagram
}

#[test]
fn conceptual_constructs() {
    let diagram = round_trip(CONCEPTUAL_SOURCE);
    assert_eq!(diagram.kind, DiagramKind::Conceptual);
    assert_eq!(diagram.name, "Shop");
    assert_eq!(diagram.author, "Ana");
    assert_eq!(diagram.notes, "Résumé for lesson 3");
    assert_eq!(
        by_text(&diagram, "Customer").dictionary,
        "Who buys at the store"
    );

    assert!(attr(&diagram, "Id").identifier);
    assert_eq!(attr(&diagram, "Name").data_type, "VARCHAR(80)");
    assert!(attr(&diagram, "Nickname").optional);
    let phone = attr(&diagram, "Phone");
    assert!(phone.multivalued && phone.card_min == "1" && phone.card_max == "n");
    assert_eq!(attr(&diagram, "Date").data_type, "date");
    assert_eq!(attr(&diagram, "Price").data_type, "DECIMAL(10,2)");
    assert_eq!(by_text(&diagram, "City").notes, "no abbreviations");
    let end = by_text(&diagram, "Address").id;
    assert!(diagram
        .neighbors(end)
        .into_iter()
        .any(|n| n == by_text(&diagram, "Street").id));
    assert!(diagram
        .neighbors(end)
        .into_iter()
        .any(|n| n == by_text(&diagram, "Customer").id));

    let faz = by_text(&diagram, "Places").id;
    let mut cards: Vec<(String, Card)> = diagram
        .lines_of(faz)
        .filter_map(|line_element| {
            let line = line_element.line()?;
            let other = if line.a.element == Some(faz) {
                line.line_end.element?
            } else {
                line.a.element?
            };
            let card = match &diagram.card_of_line(line_element.id)?.kind {
                ElementKind::Cardinality(label) => label.card,
                _ => return None,
            };
            Some((diagram.get(other)?.text.clone(), card))
        })
        .collect();
    cards.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        cards,
        vec![
            ("Customer".into(), Card::OneOne),
            ("Order".into(), Card::ZeroMany)
        ]
    );

    let roles: Vec<String> = diagram
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Cardinality(label) if !label.role.is_empty() => Some(label.role.clone()),
            _ => None,
        })
        .collect();
    assert!(roles.contains(&"manager".into()) && roles.contains(&"subordinate".into()));

    let element = by_text(&diagram, "Enrollment");
    assert!(matches!(element.kind, ElementKind::AssociativeEntity));
    assert_eq!(
        element
            .extra
            .get(cardinal_core::extra::RELATIONSHIP)
            .map(String::as_str),
        Some("Takes")
    );
    assert!(diagram
        .neighbors(element.id)
        .into_iter()
        .any(|n| n == by_text(&diagram, "Grade").id));
    assert!(diagram
        .neighbors(element.id)
        .into_iter()
        .any(|n| n == by_text(&diagram, "Uses").id));

    let tris: Vec<(&Element, &Specialization, bool)> = diagram
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Specialization(specialization) => Some((e, specialization, false)),
            ElementKind::Union(specialization) => Some((e, specialization, true)),
            _ => None,
        })
        .collect();
    assert_eq!(tris.len(), 3);
    assert!(
        tris[0].1.total
            && tris[0].1.exclusive
            && tris[0].1.general == Some(by_text(&diagram, "Customer").id)
    );
    assert!(!tris[1].1.total && !tris[1].1.exclusive && tris[1].0.text == "d");
    assert!(tris[2].2 && tris[2].1.general == Some(by_text(&diagram, "Owner").id));

    assert!(matches!(
        by_text(&diagram, "Floating").kind,
        ElementKind::Attribute(_)
    ));
    assert_eq!(
        by_text(&diagram, "Review with the customer")
            .extra
            .get(cardinal_core::extra::TITLE)
            .map(String::as_str),
        Some("Pending")
    );
    match &by_text(&diagram, "Colors").kind {
        ElementKind::Legend { items } => {
            assert_eq!(items.len(), 3);
            assert_eq!(items[0].color, Some(Color(0xCC, 0x00, 0x33, 255)));
            assert_eq!(items[1].color, Some(Color(0x00, 0x99, 0x99, 0x7F)));
            assert_eq!(items[2].color, None);
        }
        k => panic!("{}", k.label()),
    }
}

#[test]
fn keywords_ignore_case() {
    let diagram = dsl::parse(
        "MODEL CONCEPTUAL x
Entity A; ENTITY B;
Relationship R (A (1,1), B (0,N));
specialization of A (TOTAL, disjoint) -> B;",
    )
    .unwrap()
    .diagram;
    assert_eq!(
        diagram
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Entity))
            .count(),
        2
    );
    assert!(diagram
        .elements
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Specialization(s) if s.total && s.exclusive)));
}

#[test]
fn portuguese_keywords_give_the_same_diagram() {
    let pt = dsl::parse(PORTUGUESE_SOURCE).unwrap().diagram;
    let en = dsl::parse(ENGLISH_EQUIVALENT).unwrap().diagram;
    assert_eq!(dsl::print(&pt), dsl::print(&en));
}

#[test]
fn logical_constructs() {
    let diagram = round_trip(LOGICAL_SOURCE);
    assert_eq!(diagram.kind, DiagramKind::Logical);
    let table = |name: &str| by_text(&diagram, name).table().unwrap().clone();

    let cli = table("Customer");
    assert_eq!(cli.constraints.len(), 2);
    assert_eq!(cli.constraints[0].kind, ConstraintKind::PrimaryKey);
    assert_eq!(cli.constraints[1].kind, ConstraintKind::Unique);
    assert_eq!(cli.fields[1].complement, "NOT NULL");

    let order = table("Order");
    let fk = order
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .unwrap();
    assert_eq!(fk.references, Some(by_text(&diagram, "Customer").id));
    assert_eq!(
        (fk.on_delete.as_str(), fk.on_update.as_str()),
        ("CASCADE", "NO ACTION")
    );
    assert!(fk.line.is_some());

    let item = table("Item");
    assert!(item.fields[2].separator);
    let pk = item
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::PrimaryKey)
        .unwrap();
    assert_eq!(
        (pk.fields.clone(), pk.name.as_str()),
        (vec![0, 1], "pk_item")
    );
    assert!(
        item.fields[0].primary_key && item.fields[1].primary_key,
        "pk flags the fields"
    );
    let fks: Vec<&Constraint> = item
        .constraints
        .iter()
        .filter(|c| c.kind == ConstraintKind::ForeignKey)
        .collect();
    assert_eq!(fks[0].referenced_fields, vec![0]);
    let line = fks[0].line.unwrap();
    let cards: Vec<(bool, Card)> = diagram
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Cardinality(label) if label.line == Some(line) => {
                Some((e.line_end_is_item(&diagram), label.card))
            }
            _ => None,
        })
        .collect();
    assert!(
        cards.contains(&(true, Card::OneMany)) && cards.contains(&(false, Card::OneOne)),
        "{cards:?}"
    );
    assert_eq!(fks[1].fields, vec![1]);
    assert_eq!(fks[1].on_delete, "RESTRICT");
    assert!(fks[1].line.is_none());

    assert!(
        table("Log").constraints.is_empty() && table("Log").fields[0].primary_key,
        "no constraints"
    );

    let free = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_some())
        .count();
    assert_eq!(free, 3, "Order→Customer, Item→Order and the free link");
    assert!(diagram
        .elements
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Text) && e.text == "Shop tables"));
}

trait EndOf {
    fn line_end_is_item(&self, diagram: &Diagram) -> bool;
}
impl EndOf for Element {
    fn line_end_is_item(&self, diagram: &Diagram) -> bool {
        let ElementKind::Cardinality(card_label) = &self.kind else {
            return false;
        };
        let Some(line) = card_label
            .line
            .and_then(|l| diagram.get(l))
            .and_then(|l| l.line())
        else {
            return false;
        };
        let end = if card_label.at_b {
            line.line_end.element
        } else {
            line.a.element
        };
        end.and_then(|e| diagram.get(e))
            .is_some_and(|e| e.text == "Item")
    }
}

#[test]
fn reports_several_errors_with_positions() {
    let text = "model conceptual x\n\
                entity A {\n\
                \x20 Nome Outro;\n\
                }\n\
                entity B;\n\
                relationship R (A (1,1), Orders (0,n));\n\
                relationship S (A (2,1), B (0,n));\n\
                entity C {\n";
    let errs = dsl::parse(text).unwrap_err();
    assert!(errs.len() >= 3, "{errs:#?}");
    let msgs: Vec<String> = errs.iter().map(|e| e.to_string()).collect();
    assert!(
        msgs.iter()
            .any(|m| m.starts_with("line 3, column 8:") && m.contains("';'")),
        "{msgs:#?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.starts_with("line 7, ") && m.contains("cardinality")),
        "{msgs:#?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.starts_with("line 8, ") || m.contains("'}'")),
        "{msgs:#?}"
    );
    let errs = dsl::parse("entity A;\nrelationship R (A (1,1), Orders (0,n));").unwrap_err();
    assert_eq!(errs.len(), 1, "{errs:#?}");
    assert_eq!((errs[0].line, errs[0].col), (2, 26));
    assert!(
        errs[0].message.contains("\"Orders\""),
        "{}",
        errs[0].message
    );
    let errs = dsl::parse("table T { a: INT; pk (b); }\ntable U { x; fk (x) -> V; }").unwrap_err();
    assert_eq!(errs.len(), 2, "{errs:#?}");
    let errs = dsl::parse("table T { a; }\nentity E;").unwrap_err();
    assert_eq!(errs.len(), 1, "{errs:#?}");
}

fn overlaps(rect: Rect, bounds: Rect) -> bool {
    rect.x < bounds.x + bounds.w
        && bounds.x < rect.x + rect.w
        && rect.y < bounds.y + bounds.h
        && bounds.y < rect.y + rect.h
}

fn shapes(diagram: &Diagram) -> Vec<&Element> {
    diagram
        .elements
        .iter()
        .filter(|e| !e.kind.is_connector())
        .collect()
}

#[test]
fn placement_has_no_overlaps() {
    for text in [CONCEPTUAL_SOURCE, LOGICAL_SOURCE] {
        let diagram = dsl::parse(text).unwrap().diagram;
        let placed = shapes(&diagram);
        for (i, element) in placed.iter().enumerate() {
            for other in &placed[i + 1..] {
                assert!(
                    !overlaps(element.bounds, other.bounds),
                    "{:?} {:?} x {:?} {:?}",
                    element.text,
                    element.bounds,
                    other.text,
                    other.bounds
                );
            }
        }
    }
}

#[test]
fn apply_adds_without_moving_what_exists() {
    let base = dsl::parse(CONCEPTUAL_SOURCE).unwrap().diagram;
    let mut moved = base;
    let cid = by_text(&moved, "Customer").id;
    moved.get_mut(cid).unwrap().bounds.x += 333.0;
    let text = format!("{CONCEPTUAL_SOURCE}\nentity Supplier {{ *TaxId: CHAR(14); }}\nrelationship Supplies (Supplier (1,n), Product (0,n));\n");
    let diagram = dsl::apply(&text, &moved).unwrap();
    for original in shapes(&moved) {
        let updated = diagram
            .get(original.id)
            .unwrap_or_else(|| panic!("{:?} lost its id", original.text));
        assert_eq!(
            (updated.text.as_str(), updated.bounds),
            (original.text.as_str(), original.bounds)
        );
    }
    let element = by_text(&diagram, "Supplier");
    assert!(moved.get(element.id).is_none(), "new id");
    for added in shapes(&diagram)
        .into_iter()
        .filter(|e| moved.get(e.id).is_none())
    {
        for other in shapes(&diagram).into_iter().filter(|o| o.id != added.id) {
            assert!(
                !overlaps(added.bounds, other.bounds),
                "{:?} over {:?}",
                added.text,
                other.text
            );
        }
    }
    let r2 = dsl::apply(&CONCEPTUAL_SOURCE.replace("entity Loose;", ""), &moved).unwrap();
    assert!(!r2.elements.iter().any(|e| e.text == "Loose"));
    assert_eq!(r2.get(cid).unwrap().bounds, moved.get(cid).unwrap().bounds);
}

#[test]
fn place_new_puts_only_given_ids() {
    let mut diagram = dsl::parse("entity A; entity B;").unwrap().diagram;
    let before: Vec<Rect> = diagram.elements.iter().map(|e| e.bounds).collect();
    let id = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 50.0), "C");
    dsl::place_new(&mut diagram, &[id]);
    let after: Vec<Rect> = diagram
        .elements
        .iter()
        .take(before.len())
        .map(|e| e.bounds)
        .collect();
    assert_eq!(before, after);
    let rect = diagram.get(id).unwrap().bounds;
    assert!(diagram
        .elements
        .iter()
        .filter(|e| e.id != id)
        .all(|e| !overlaps(e.bounds, rect)));
}

#[test]
fn flags_without_constraints_stay_canonical() {
    let mut diagram =
        dsl::parse("table P { n: INT pk; }\ntable F { a: INT pk; b: INT unique; fk (a) -> P; }")
            .unwrap()
            .diagram;
    let element_id = by_text(&diagram, "F").id;
    if let Some(ElementKind::Table(table)) = diagram.get_mut(element_id).map(|e| &mut e.kind) {
        assert_eq!(
            table.constraints.len(),
            3,
            "pk and unique derived from the flags, plus the fk"
        );
        table
            .constraints
            .retain(|c| c.kind == ConstraintKind::ForeignKey);
    }
    let p1 = dsl::print(&diagram);
    assert!(p1.contains("explicit constraints;"), "{p1}");
    let back = dsl::parse(&p1).unwrap().diagram;
    assert_eq!(by_text(&back, "F").table().unwrap().constraints.len(), 1);
    assert_eq!(dsl::print(&back), p1);
}
