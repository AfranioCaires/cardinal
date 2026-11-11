use cardinal_core::{edit, Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, elbow, link, shape, square};

/// An order approval: receive it, check the stock, then ship or tell the customer.
pub fn flowchart() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Flowchart, "");
    let start = shape(
        &mut d,
        "flow_terminator",
        300.0,
        40.0,
        tr!("templates.flowchart.start"),
    );
    let receive = shape(
        &mut d,
        "flow_process",
        300.0,
        130.0,
        tr!("templates.flowchart.receive"),
    );
    let stock = boxed(
        &mut d,
        "flow_decision",
        Rect::new(230.0, 200.0, 140.0, 70.0),
        tr!("templates.flowchart.in_stock"),
    );
    let ship = shape(
        &mut d,
        "flow_process",
        300.0,
        350.0,
        tr!("templates.flowchart.ship"),
    );
    let notify = shape(
        &mut d,
        "flow_process",
        500.0,
        235.0,
        tr!("templates.flowchart.notify"),
    );
    let end = shape(
        &mut d,
        "flow_terminator",
        300.0,
        450.0,
        tr!("templates.flowchart.end"),
    );
    link(&mut d, start, receive, "");
    link(&mut d, receive, stock, "");
    link(&mut d, stock, ship, tr!("templates.flowchart.yes"));
    link(&mut d, stock, notify, tr!("templates.flowchart.no"));
    link(&mut d, ship, end, "");
    let back = link(&mut d, notify, end, "");
    elbow(&mut d, back, 500.0, 450.0);
    d
}

/// The life of a document under review, with a loop back when it is rejected.
pub fn state() -> Diagram {
    let mut d = Diagram::new(DiagramKind::State, "");
    let initial = shape(&mut d, "uml_initial_state", 40.0, 130.0, "");
    let draft = shape(
        &mut d,
        "uml_state",
        160.0,
        130.0,
        tr!("templates.state.draft"),
    );
    let sent = shape(
        &mut d,
        "uml_state",
        360.0,
        130.0,
        tr!("templates.state.sent"),
    );
    let choice = shape(&mut d, "uml_choice", 510.0, 130.0, "");
    let approved = shape(
        &mut d,
        "uml_state",
        660.0,
        50.0,
        tr!("templates.state.approved"),
    );
    let rejected = shape(
        &mut d,
        "uml_state",
        660.0,
        220.0,
        tr!("templates.state.rejected"),
    );
    let fin = shape(&mut d, "uml_final_state", 820.0, 50.0, "");
    link(&mut d, initial, draft, "");
    link(&mut d, draft, sent, tr!("templates.state.submit"));
    link(&mut d, sent, choice, tr!("templates.state.review"));
    link(&mut d, choice, approved, tr!("templates.state.ok"));
    link(&mut d, choice, rejected, tr!("templates.state.refused"));
    link(&mut d, approved, fin, "");
    let fix = link(&mut d, rejected, draft, tr!("templates.state.fix"));
    elbow(&mut d, fix, 160.0, 220.0);
    d
}

/// A small website project split into four deliverables of two work packages each.
pub fn wbs() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Wbs, "");
    let root = shape(
        &mut d,
        "wbs_package",
        450.0,
        40.0,
        tr!("templates.wbs.root"),
    );
    let branches = [
        (
            tr!("templates.wbs.plan"),
            [tr!("templates.wbs.scope"), tr!("templates.wbs.schedule")],
        ),
        (
            tr!("templates.wbs.design"),
            [tr!("templates.wbs.wireframes"), tr!("templates.wbs.visual")],
        ),
        (
            tr!("templates.wbs.build"),
            [tr!("templates.wbs.frontend"), tr!("templates.wbs.backend")],
        ),
        (
            tr!("templates.wbs.launch"),
            [tr!("templates.wbs.tests"), tr!("templates.wbs.go_live")],
        ),
    ];
    for (i, (name, tasks)) in branches.into_iter().enumerate() {
        let x = 120.0 + i as f32 * 220.0;
        let part = shape(&mut d, "wbs_package", x, 160.0, name);
        let line = edit::add_line(&mut d, root, part, true);
        square(&mut d, line);
        let mut above = part;
        for (j, task) in tasks.into_iter().enumerate() {
            let t = shape(&mut d, "wbs_package", x, 270.0 + j as f32 * 90.0, task);
            edit::add_line(&mut d, above, t, true);
            above = t;
        }
    }
    d
}
