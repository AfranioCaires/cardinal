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

fn by_text<'a>(d: &'a Diagram, t: &str) -> &'a Element {
    d.elements
        .iter()
        .find(|e| {
            e.text == t && !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_))
        })
        .unwrap_or_else(|| panic!("{t:?} not found"))
}

fn attr<'a>(d: &'a Diagram, t: &str) -> &'a Attribute {
    match &by_text(d, t).kind {
        ElementKind::Attribute(a) => a,
        k => panic!("{t} is {}", k.label()),
    }
}

fn round_trip(text: &str) -> Diagram {
    let d = dsl::parse(text)
        .unwrap_or_else(|e| panic!("{e:#?}"))
        .diagram;
    let p1 = dsl::print(&d);
    let d2 = dsl::parse(&p1)
        .unwrap_or_else(|e| panic!("{e:#?}\n{p1}"))
        .diagram;
    assert_eq!(p1, dsl::print(&d2));
    d
}

#[test]
fn conceptual_constructs() {
    let d = round_trip(CONCEPTUAL_SOURCE);
    assert_eq!(d.kind, DiagramKind::Conceptual);
    assert_eq!(d.name, "Shop");
    assert_eq!(d.author, "Ana");
    assert_eq!(d.notes, "Résumé for lesson 3");
    assert_eq!(by_text(&d, "Customer").dictionary, "Who buys at the store");

    assert!(attr(&d, "Id").identifier);
    assert_eq!(attr(&d, "Name").data_type, "VARCHAR(80)");
    assert!(attr(&d, "Nickname").optional);
    let phone = attr(&d, "Phone");
    assert!(phone.multivalued && phone.card_min == "1" && phone.card_max == "n");
    assert_eq!(attr(&d, "Date").data_type, "date");
    assert_eq!(attr(&d, "Price").data_type, "DECIMAL(10,2)");
    assert_eq!(by_text(&d, "City").notes, "no abbreviations");
    let end = by_text(&d, "Address").id;
    assert!(d
        .neighbors(end)
        .into_iter()
        .any(|n| n == by_text(&d, "Street").id));
    assert!(d
        .neighbors(end)
        .into_iter()
        .any(|n| n == by_text(&d, "Customer").id));

    let faz = by_text(&d, "Places").id;
    let mut cards: Vec<(String, Card)> = d
        .lines_of(faz)
        .filter_map(|l| {
            let line = l.line()?;
            let other = if line.a.element == Some(faz) {
                line.b.element?
            } else {
                line.a.element?
            };
            let c = match &d.card_of_line(l.id)?.kind {
                ElementKind::Cardinality(c) => c.card,
                _ => return None,
            };
            Some((d.get(other)?.text.clone(), c))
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

    let roles: Vec<String> = d
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Cardinality(c) if !c.role.is_empty() => Some(c.role.clone()),
            _ => None,
        })
        .collect();
    assert!(roles.contains(&"manager".into()) && roles.contains(&"subordinate".into()));

    let m = by_text(&d, "Enrollment");
    assert!(matches!(m.kind, ElementKind::AssociativeEntity));
    assert_eq!(
        m.extra
            .get(cardinal_core::extra::RELATIONSHIP)
            .map(String::as_str),
        Some("Takes")
    );
    assert!(d
        .neighbors(m.id)
        .into_iter()
        .any(|n| n == by_text(&d, "Grade").id));
    assert!(d
        .neighbors(m.id)
        .into_iter()
        .any(|n| n == by_text(&d, "Uses").id));

    let tris: Vec<(&Element, &Specialization, bool)> = d
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Specialization(s) => Some((e, s, false)),
            ElementKind::Union(s) => Some((e, s, true)),
            _ => None,
        })
        .collect();
    assert_eq!(tris.len(), 3);
    assert!(
        tris[0].1.total
            && tris[0].1.exclusive
            && tris[0].1.general == Some(by_text(&d, "Customer").id)
    );
    assert!(!tris[1].1.total && !tris[1].1.exclusive && tris[1].0.text == "d");
    assert!(tris[2].2 && tris[2].1.general == Some(by_text(&d, "Owner").id));

    assert!(matches!(
        by_text(&d, "Floating").kind,
        ElementKind::Attribute(_)
    ));
    assert_eq!(
        by_text(&d, "Review with the customer")
            .extra
            .get(cardinal_core::extra::TITLE)
            .map(String::as_str),
        Some("Pending")
    );
    match &by_text(&d, "Colors").kind {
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
    let d = dsl::parse(
        "MODEL CONCEPTUAL x
Entity A; ENTITY B;
Relationship R (A (1,1), B (0,N));
specialization of A (TOTAL, disjoint) -> B;",
    )
    .unwrap()
    .diagram;
    assert_eq!(
        d.elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Entity))
            .count(),
        2
    );
    assert!(d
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
    let d = round_trip(LOGICAL_SOURCE);
    assert_eq!(d.kind, DiagramKind::Logical);
    let t = |n: &str| by_text(&d, n).table().unwrap().clone();

    let cli = t("Customer");
    assert_eq!(cli.constraints.len(), 2);
    assert_eq!(cli.constraints[0].kind, ConstraintKind::PrimaryKey);
    assert_eq!(cli.constraints[1].kind, ConstraintKind::Unique);
    assert_eq!(cli.fields[1].complement, "NOT NULL");

    let order = t("Order");
    let fk = order
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .unwrap();
    assert_eq!(fk.references, Some(by_text(&d, "Customer").id));
    assert_eq!(
        (fk.on_delete.as_str(), fk.on_update.as_str()),
        ("CASCADE", "NO ACTION")
    );
    assert!(fk.line.is_some());

    let item = t("Item");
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
    let cards: Vec<(bool, Card)> = d
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Cardinality(c) if c.line == Some(line) => {
                Some((e.line_end_is_item(&d), c.card))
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
        t("Log").constraints.is_empty() && t("Log").fields[0].primary_key,
        "no constraints"
    );

    let free = d.elements.iter().filter(|e| e.line().is_some()).count();
    assert_eq!(free, 3, "Order→Customer, Item→Order and the free link");
    assert!(d
        .elements
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Text) && e.text == "Shop tables"));
}

trait EndOf {
    fn line_end_is_item(&self, d: &Diagram) -> bool;
}
impl EndOf for Element {
    fn line_end_is_item(&self, d: &Diagram) -> bool {
        let ElementKind::Cardinality(c) = &self.kind else {
            return false;
        };
        let Some(l) = c.line.and_then(|l| d.get(l)).and_then(|l| l.line()) else {
            return false;
        };
        let end = if c.at_b { l.b.element } else { l.a.element };
        end.and_then(|e| d.get(e)).is_some_and(|e| e.text == "Item")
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

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn shapes(d: &Diagram) -> Vec<&Element> {
    d.elements
        .iter()
        .filter(|e| !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_)))
        .collect()
}

#[test]
fn placement_has_no_overlaps() {
    for text in [CONCEPTUAL_SOURCE, LOGICAL_SOURCE] {
        let d = dsl::parse(text).unwrap().diagram;
        let s = shapes(&d);
        for (i, a) in s.iter().enumerate() {
            for b in &s[i + 1..] {
                assert!(
                    !overlaps(a.bounds, b.bounds),
                    "{:?} {:?} x {:?} {:?}",
                    a.text,
                    a.bounds,
                    b.text,
                    b.bounds
                );
            }
        }
    }
}

#[test]
fn apply_adds_without_moving_what_exists() {
    let base = dsl::parse(CONCEPTUAL_SOURCE).unwrap().diagram;
    let mut moved = base.clone();
    let cid = by_text(&moved, "Customer").id;
    moved.get_mut(cid).unwrap().bounds.x += 333.0;
    let text = format!("{CONCEPTUAL_SOURCE}\nentity Supplier {{ *TaxId: CHAR(14); }}\nrelationship Supplies (Supplier (1,n), Product (0,n));\n");
    let r = dsl::apply(&text, &moved).unwrap();
    for e in shapes(&moved) {
        let n = r
            .get(e.id)
            .unwrap_or_else(|| panic!("{:?} lost its id", e.text));
        assert_eq!((n.text.as_str(), n.bounds), (e.text.as_str(), e.bounds));
    }
    let f = by_text(&r, "Supplier");
    assert!(moved.get(f.id).is_none(), "new id");
    for e in shapes(&r).into_iter().filter(|e| moved.get(e.id).is_none()) {
        for o in shapes(&r).into_iter().filter(|o| o.id != e.id) {
            assert!(
                !overlaps(e.bounds, o.bounds),
                "{:?} over {:?}",
                e.text,
                o.text
            );
        }
    }
    let r2 = dsl::apply(&CONCEPTUAL_SOURCE.replace("entity Loose;", ""), &moved).unwrap();
    assert!(!r2.elements.iter().any(|e| e.text == "Loose"));
    assert_eq!(r2.get(cid).unwrap().bounds, moved.get(cid).unwrap().bounds);
}

#[test]
fn place_new_puts_only_given_ids() {
    let mut d = dsl::parse("entity A; entity B;").unwrap().diagram;
    let before: Vec<Rect> = d.elements.iter().map(|e| e.bounds).collect();
    let id = d.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 50.0), "C");
    dsl::place_new(&mut d, &[id]);
    let after: Vec<Rect> = d
        .elements
        .iter()
        .take(before.len())
        .map(|e| e.bounds)
        .collect();
    assert_eq!(before, after);
    let c = d.get(id).unwrap().bounds;
    assert!(d
        .elements
        .iter()
        .filter(|e| e.id != id)
        .all(|e| !overlaps(e.bounds, c)));
}

#[test]
fn flags_without_constraints_stay_canonical() {
    let mut d =
        dsl::parse("table P { n: INT pk; }\ntable F { a: INT pk; b: INT unique; fk (a) -> P; }")
            .unwrap()
            .diagram;
    let f = by_text(&d, "F").id;
    if let Some(ElementKind::Table(t)) = d.get_mut(f).map(|e| &mut e.kind) {
        assert_eq!(
            t.constraints.len(),
            3,
            "pk and unique derived from the flags, plus the fk"
        );
        t.constraints
            .retain(|c| c.kind == ConstraintKind::ForeignKey);
    }
    let p1 = dsl::print(&d);
    assert!(p1.contains("explicit constraints;"), "{p1}");
    let back = dsl::parse(&p1).unwrap().diagram;
    assert_eq!(by_text(&back, "F").table().unwrap().constraints.len(), 1);
    assert_eq!(dsl::print(&back), p1);
}
