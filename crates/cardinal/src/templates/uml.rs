use cardinal_core::uml::{set_message_height, Relation};
use cardinal_core::{Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, link, relate, shape};

/// Customers, orders, their items and products, with an association, a composition and a navigable link.
pub fn class() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Class, "");
    let customer = shape(
        &mut d,
        "uml_class",
        130.0,
        60.0,
        tr!("templates.class.customer"),
    );
    let order = shape(
        &mut d,
        "uml_class",
        440.0,
        60.0,
        tr!("templates.class.order"),
    );
    let item = shape(
        &mut d,
        "uml_class",
        440.0,
        280.0,
        tr!("templates.class.item"),
    );
    let product = shape(
        &mut d,
        "uml_class",
        750.0,
        280.0,
        tr!("templates.class.product"),
    );
    link(&mut d, customer, order, tr!("templates.class.places"));
    relate(&mut d, item, order, Relation::Composition);
    relate(&mut d, item, product, Relation::DirectedAssociation);
    d
}

/// An online store's boundary with its customer and support actors, and an included use case.
pub fn use_case() -> Diagram {
    let mut d = Diagram::new(DiagramKind::UseCase, "");
    boxed(
        &mut d,
        "uml_system",
        Rect::new(200.0, 20.0, 320.0, 400.0),
        tr!("templates.use_case.system"),
    );
    let order = shape(
        &mut d,
        "uml_use_case",
        360.0,
        100.0,
        tr!("templates.use_case.order"),
    );
    let pay = shape(
        &mut d,
        "uml_use_case",
        360.0,
        190.0,
        tr!("templates.use_case.pay"),
    );
    let track = shape(
        &mut d,
        "uml_use_case",
        360.0,
        280.0,
        tr!("templates.use_case.track"),
    );
    let solve = shape(
        &mut d,
        "uml_use_case",
        360.0,
        370.0,
        tr!("templates.use_case.solve"),
    );
    let customer = shape(
        &mut d,
        "uml_actor",
        80.0,
        190.0,
        tr!("templates.use_case.customer"),
    );
    let support = shape(
        &mut d,
        "uml_actor",
        640.0,
        320.0,
        tr!("templates.use_case.support"),
    );
    link(&mut d, customer, order, "");
    link(&mut d, customer, track, "");
    link(&mut d, customer, solve, "");
    link(&mut d, support, solve, "");
    relate(&mut d, order, pay, Relation::Include);
    d
}

/// Placing an order through an app: the call goes down to the database and the answers come back.
pub fn sequence() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Sequence, "");
    let names = [
        tr!("templates.sequence.customer"),
        tr!("templates.sequence.app"),
        tr!("templates.sequence.api"),
        tr!("templates.sequence.database"),
    ];
    let lanes: Vec<_> = names
        .into_iter()
        .enumerate()
        .map(|(i, n)| shape(&mut d, "uml_lifeline", 100.0 + i as f32 * 180.0, 200.0, n))
        .collect();
    let calls = [
        (0, 1, tr!("templates.sequence.checkout"), false),
        (1, 2, tr!("templates.sequence.post"), false),
        (2, 3, tr!("templates.sequence.insert"), false),
        (3, 2, tr!("templates.sequence.saved"), true),
        (2, 1, tr!("templates.sequence.created"), true),
        (1, 0, tr!("templates.sequence.confirmed"), true),
    ];
    for (i, (from, to, text, reply)) in calls.into_iter().enumerate() {
        let m = link(&mut d, lanes[from], lanes[to], text);
        let Some(e) = d.get_mut(m) else { continue };
        if reply {
            Relation::Reply.apply(e);
        }
        set_message_height(e, 110.0 + i as f32 * 40.0);
    }
    d
}
