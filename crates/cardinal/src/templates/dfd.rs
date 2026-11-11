use cardinal_core::{Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// Order handling at level 1: a customer's order is taken and stored, billed through a payment provider and
/// shipped from the warehouse. Processes number themselves 1.0 to 3.0 in the order they are added.
pub fn dfd() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Dfd, "");
    let customer = boxed(
        &mut d,
        "dfd_entity",
        Rect::new(20.0, 175.0, 150.0, 80.0),
        tr!("templates.dfd.customer"),
    );
    let take = boxed(
        &mut d,
        "dfd_process",
        Rect::new(250.0, 160.0, 150.0, 110.0),
        tr!("templates.dfd.take"),
    );
    let bill = boxed(
        &mut d,
        "dfd_process",
        Rect::new(500.0, 300.0, 150.0, 110.0),
        tr!("templates.dfd.bill"),
    );
    let ship = boxed(
        &mut d,
        "dfd_process",
        Rect::new(750.0, 30.0, 150.0, 110.0),
        tr!("templates.dfd.ship"),
    );
    let orders = boxed(
        &mut d,
        "dfd_store",
        Rect::new(480.0, 60.0, 190.0, 50.0),
        tr!("templates.dfd.orders"),
    );
    let payment = boxed(
        &mut d,
        "dfd_entity",
        Rect::new(750.0, 315.0, 150.0, 80.0),
        tr!("templates.dfd.payment"),
    );
    let warehouse = boxed(
        &mut d,
        "dfd_entity",
        Rect::new(990.0, 45.0, 150.0, 80.0),
        tr!("templates.dfd.warehouse"),
    );
    link(&mut d, customer, take, tr!("templates.dfd.order"));
    link(&mut d, take, orders, tr!("templates.dfd.order_details"));
    link(&mut d, take, bill, tr!("templates.dfd.confirmed"));
    link(&mut d, bill, payment, tr!("templates.dfd.charge"));
    link(&mut d, orders, ship, tr!("templates.dfd.to_ship"));
    link(&mut d, ship, warehouse, tr!("templates.dfd.pick_list"));
    d
}
