use cardinal_core::extra::TECH;
use cardinal_core::{shapes, Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// A software system in context: two kinds of people use it, and it relies on two external systems, the first
/// reached over REST. `texts` holds the two people, the system, the two external systems, then what each link says.
fn context(texts: [&str; 9]) -> Diagram {
    let [user, staff, system, first, second, uses, manages, calls, sends] = texts;
    let mut diagram = Diagram::new(DiagramKind::C4, "");
    let size = |id: &str| shapes::def(id).map_or((210.0, 110.0), |def| def.size);
    let (pw, ph) = size("c4_person");
    let (sw, sh) = size("c4_system");
    let user = boxed(
        &mut diagram,
        "c4_person",
        Rect::new(20.0, 20.0, pw, ph),
        user,
    );
    let staff = boxed(
        &mut diagram,
        "c4_person",
        Rect::new(20.0, 240.0, pw, ph),
        staff,
    );
    let system = boxed(
        &mut diagram,
        "c4_system",
        Rect::new(330.0, 150.0, sw, sh),
        system,
    );
    let first = boxed(
        &mut diagram,
        "c4_external",
        Rect::new(690.0, 40.0, sw, sh),
        first,
    );
    let second = boxed(
        &mut diagram,
        "c4_external",
        Rect::new(690.0, 260.0, sw, sh),
        second,
    );
    if let Some(element) = diagram.get_mut(first) {
        element.extra.insert(TECH.into(), "REST".into());
    }
    link(&mut diagram, user, system, uses);
    link(&mut diagram, staff, system, manages);
    link(&mut diagram, system, first, calls);
    link(&mut diagram, system, second, sends);
    diagram
}

/// An online shop in context: customers and staff use it, and it relies on a payment provider and an e-mail
/// service. Double-clicking the shop opens its containers.
pub fn c4() -> Diagram {
    context([
        tr!("templates.c4.customer"),
        tr!("templates.c4.staff"),
        tr!("templates.c4.shop"),
        tr!("templates.c4.payment"),
        tr!("templates.c4.mail"),
        tr!("templates.c4.buys"),
        tr!("templates.c4.manages"),
        tr!("templates.c4.charges"),
        tr!("templates.c4.sends"),
    ])
}

/// Internet banking in context: customers and back office staff use it, and it relies on the core banking system
/// and an e-mail service.
pub fn banking() -> Diagram {
    context([
        tr!("templates.banking.customer"),
        tr!("templates.banking.staff"),
        tr!("templates.banking.system"),
        tr!("templates.banking.core"),
        tr!("templates.banking.mail"),
        tr!("templates.banking.uses"),
        tr!("templates.banking.manages"),
        tr!("templates.banking.reads"),
        tr!("templates.banking.alerts"),
    ])
}
