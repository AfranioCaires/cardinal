use cardinal_core::uml::{set_message_height, Relation};
use cardinal_core::{Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, link, relate, shape};

/// Customers, orders, their items and products, with an association, a composition and a navigable link.
pub fn class() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Class, "");
    let customer = shape(
        &mut diagram,
        "uml_class",
        130.0,
        60.0,
        tr!("templates.class.customer"),
    );
    let order = shape(
        &mut diagram,
        "uml_class",
        440.0,
        60.0,
        tr!("templates.class.order"),
    );
    let item = shape(
        &mut diagram,
        "uml_class",
        440.0,
        280.0,
        tr!("templates.class.item"),
    );
    let product = shape(
        &mut diagram,
        "uml_class",
        750.0,
        280.0,
        tr!("templates.class.product"),
    );
    link(&mut diagram, customer, order, tr!("templates.class.places"));
    relate(&mut diagram, item, order, Relation::Composition);
    relate(&mut diagram, item, product, Relation::DirectedAssociation);
    diagram
}

/// A bank: customers own accounts, checking and savings accounts are kinds of account, and an account is made
/// of its transactions.
pub fn bank() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Class, "");
    let customer = shape(
        &mut diagram,
        "uml_class",
        130.0,
        70.0,
        tr!("templates.bank.customer"),
    );
    let account = shape(
        &mut diagram,
        "uml_class",
        440.0,
        70.0,
        tr!("templates.bank.account"),
    );
    let movement = shape(
        &mut diagram,
        "uml_class",
        750.0,
        70.0,
        tr!("templates.bank.transaction"),
    );
    let checking = shape(
        &mut diagram,
        "uml_class",
        330.0,
        320.0,
        tr!("templates.bank.checking"),
    );
    let savings = shape(
        &mut diagram,
        "uml_class",
        560.0,
        320.0,
        tr!("templates.bank.savings"),
    );
    link(&mut diagram, customer, account, tr!("templates.bank.owns"));
    relate(&mut diagram, movement, account, Relation::Composition);
    relate(&mut diagram, checking, account, Relation::Generalization);
    relate(&mut diagram, savings, account, Relation::Generalization);
    diagram
}

/// A system boundary holding four use cases, the first including the second: the main actor uses the first,
/// third and fourth, a helper actor the fourth. `texts` holds the system, the four use cases and the two actors.
fn boundary(texts: [&str; 7]) -> Diagram {
    let [system, first, included, third, fourth, actor, helper] = texts;
    let mut diagram = Diagram::new(DiagramKind::UseCase, "");
    boxed(
        &mut diagram,
        "uml_system",
        Rect::new(200.0, 20.0, 320.0, 400.0),
        system,
    );
    let first = shape(&mut diagram, "uml_use_case", 360.0, 100.0, first);
    let included = shape(&mut diagram, "uml_use_case", 360.0, 190.0, included);
    let third = shape(&mut diagram, "uml_use_case", 360.0, 280.0, third);
    let fourth = shape(&mut diagram, "uml_use_case", 360.0, 370.0, fourth);
    let actor = shape(&mut diagram, "uml_actor", 80.0, 190.0, actor);
    let helper = shape(&mut diagram, "uml_actor", 640.0, 320.0, helper);
    link(&mut diagram, actor, first, "");
    link(&mut diagram, actor, third, "");
    link(&mut diagram, actor, fourth, "");
    link(&mut diagram, helper, fourth, "");
    relate(&mut diagram, first, included, Relation::Include);
    diagram
}

/// An online store's boundary with its customer and support actors, and an included use case.
pub fn use_case() -> Diagram {
    boundary([
        tr!("templates.use_case.system"),
        tr!("templates.use_case.order"),
        tr!("templates.use_case.pay"),
        tr!("templates.use_case.track"),
        tr!("templates.use_case.solve"),
        tr!("templates.use_case.customer"),
        tr!("templates.use_case.support"),
    ])
}

/// A cash machine: the customer withdraws cash, which includes checking the PIN, checks the balance and reports
/// a lost card, which the bank's operator also handles.
pub fn atm() -> Diagram {
    boundary([
        tr!("templates.atm.system"),
        tr!("templates.atm.withdraw"),
        tr!("templates.atm.pin"),
        tr!("templates.atm.balance"),
        tr!("templates.atm.lost_card"),
        tr!("templates.atm.customer"),
        tr!("templates.atm.operator"),
    ])
}

/// Lifelines named `names` and the messages between them, one per `(from, to, text, reply)` going down.
fn exchange(names: [&str; 4], calls: [(usize, usize, &str, bool); 6]) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Sequence, "");
    let lanes: Vec<_> = names
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            shape(
                &mut diagram,
                "uml_lifeline",
                100.0 + i as f32 * 180.0,
                200.0,
                n,
            )
        })
        .collect();
    for (i, (from, to, text, reply)) in calls.into_iter().enumerate() {
        let Some(element) =
            link(&mut diagram, lanes[from], lanes[to], text).and_then(|m| diagram.get_mut(m))
        else {
            continue;
        };
        if reply {
            Relation::Reply.apply(element);
        }
        set_message_height(element, 110.0 + i as f32 * 40.0);
    }
    diagram
}

/// Placing an order through an app: the call goes down to the database and the answers come back.
pub fn sequence() -> Diagram {
    exchange(
        [
            tr!("templates.sequence.customer"),
            tr!("templates.sequence.app"),
            tr!("templates.sequence.api"),
            tr!("templates.sequence.database"),
        ],
        [
            (0, 1, tr!("templates.sequence.checkout"), false),
            (1, 2, tr!("templates.sequence.post"), false),
            (2, 3, tr!("templates.sequence.insert"), false),
            (3, 2, tr!("templates.sequence.saved"), true),
            (2, 1, tr!("templates.sequence.created"), true),
            (1, 0, tr!("templates.sequence.confirmed"), true),
        ],
    )
}

/// Signing in to an app: the credentials go to the auth service, which looks the user up and answers with a
/// token.
pub fn login() -> Diagram {
    exchange(
        [
            tr!("templates.login.user"),
            tr!("templates.login.app"),
            tr!("templates.login.auth"),
            tr!("templates.login.database"),
        ],
        [
            (0, 1, tr!("templates.login.credentials"), false),
            (1, 2, "POST /login", false),
            (2, 3, tr!("templates.login.find"), false),
            (3, 2, tr!("templates.login.found"), true),
            (2, 1, tr!("templates.login.token"), true),
            (1, 0, tr!("templates.login.home"), true),
        ],
    )
}
