use cardinal_core::{Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// A level 1 data flow: an entity feeds the first process, which keeps a store and hands over to the second
/// process, which talks to a second entity; the store feeds the third process, which talks to a third entity.
/// Processes number themselves 1.0 to 3.0 in the order they are added. `texts` holds the first entity, the three
/// processes, the store, the second and third entities, then the six flows.
fn level_one(texts: [&str; 13]) -> Diagram {
    let [source, first, second, third, store, partner, receiver, f1, f2, f3, f4, f5, f6] = texts;
    let mut diagram = Diagram::new(DiagramKind::Dfd, "");
    let source = boxed(
        &mut diagram,
        "dfd_entity",
        Rect::new(20.0, 175.0, 150.0, 80.0),
        source,
    );
    let first = boxed(
        &mut diagram,
        "dfd_process",
        Rect::new(250.0, 160.0, 150.0, 110.0),
        first,
    );
    let second = boxed(
        &mut diagram,
        "dfd_process",
        Rect::new(500.0, 300.0, 150.0, 110.0),
        second,
    );
    let third = boxed(
        &mut diagram,
        "dfd_process",
        Rect::new(820.0, 30.0, 150.0, 110.0),
        third,
    );
    let store = boxed(
        &mut diagram,
        "dfd_store",
        Rect::new(480.0, 60.0, 190.0, 50.0),
        store,
    );
    let partner = boxed(
        &mut diagram,
        "dfd_entity",
        Rect::new(750.0, 315.0, 150.0, 80.0),
        partner,
    );
    let receiver = boxed(
        &mut diagram,
        "dfd_entity",
        Rect::new(1110.0, 45.0, 150.0, 80.0),
        receiver,
    );
    link(&mut diagram, source, first, f1);
    link(&mut diagram, first, store, f2);
    link(&mut diagram, first, second, f3);
    link(&mut diagram, second, partner, f4);
    link(&mut diagram, store, third, f5);
    link(&mut diagram, third, receiver, f6);
    diagram
}

/// Order handling at level 1: a customer's order is taken and stored, billed through a payment provider and
/// shipped from the warehouse.
pub fn dfd() -> Diagram {
    level_one([
        tr!("templates.dfd.customer"),
        tr!("templates.dfd.take"),
        tr!("templates.dfd.bill"),
        tr!("templates.dfd.ship"),
        tr!("templates.dfd.orders"),
        tr!("templates.dfd.payment"),
        tr!("templates.dfd.warehouse"),
        tr!("templates.dfd.order"),
        tr!("templates.dfd.order_details"),
        tr!("templates.dfd.confirmed"),
        tr!("templates.dfd.charge"),
        tr!("templates.dfd.to_ship"),
        tr!("templates.dfd.pick_list"),
    ])
}

/// Payroll at level 1: employees' hours are recorded and kept, pay is calculated and sent to the bank, and
/// payslips go to human resources.
pub fn payroll() -> Diagram {
    level_one([
        tr!("templates.payroll.employee"),
        tr!("templates.payroll.record"),
        tr!("templates.payroll.calculate"),
        tr!("templates.payroll.issue"),
        tr!("templates.payroll.timesheets"),
        tr!("templates.payroll.bank"),
        tr!("templates.payroll.hr"),
        tr!("templates.payroll.hours"),
        tr!("templates.payroll.timesheet"),
        tr!("templates.payroll.approved"),
        tr!("templates.payroll.transfer"),
        tr!("templates.payroll.month"),
        tr!("templates.payroll.payslip"),
    ])
}
