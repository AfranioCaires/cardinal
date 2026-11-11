use cardinal_core::extra::TECH;
use cardinal_core::{shapes, Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// An online shop in context: customers and staff use it, and it relies on a payment provider and an e-mail
/// service. Double-clicking the shop opens its containers.
pub fn c4() -> Diagram {
    let mut d = Diagram::new(DiagramKind::C4, "");
    let size = |id: &str| shapes::def(id).map_or((210.0, 110.0), |def| def.size);
    let (pw, ph) = size("c4_person");
    let (sw, sh) = size("c4_system");
    let customer = boxed(
        &mut d,
        "c4_person",
        Rect::new(20.0, 20.0, pw, ph),
        tr!("templates.c4.customer"),
    );
    let staff = boxed(
        &mut d,
        "c4_person",
        Rect::new(20.0, 240.0, pw, ph),
        tr!("templates.c4.staff"),
    );
    let shop = boxed(
        &mut d,
        "c4_system",
        Rect::new(330.0, 150.0, sw, sh),
        tr!("templates.c4.shop"),
    );
    let pay = boxed(
        &mut d,
        "c4_external",
        Rect::new(690.0, 40.0, sw, sh),
        tr!("templates.c4.payment"),
    );
    let mail = boxed(
        &mut d,
        "c4_external",
        Rect::new(690.0, 260.0, sw, sh),
        tr!("templates.c4.mail"),
    );
    if let Some(e) = d.get_mut(pay) {
        e.extra.insert(TECH.into(), "REST".into());
    }
    link(&mut d, customer, shop, tr!("templates.c4.buys"));
    link(&mut d, staff, shop, tr!("templates.c4.manages"));
    link(&mut d, shop, pay, tr!("templates.c4.charges"));
    link(&mut d, shop, mail, tr!("templates.c4.sends"));
    d
}
