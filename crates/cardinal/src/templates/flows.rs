use cardinal_core::{edit, Diagram, DiagramKind, ElementId, LinePath, Point, Rect};
use cardinal_i18n::tr;

use super::{boxed, elbow, link, shape, square};

/// A flowchart that starts, does a step, asks a question, and on yes does a step and ends, or on no does
/// another step and joins the end. `texts` holds the start, first step, question, yes step, no step, end, and the
/// yes and no answers.
fn decision_flow(texts: [&str; 8]) -> Diagram {
    let [start, first, question, yes_step, no_step, end, yes, no] = texts;
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "");
    let start = boxed(
        &mut diagram,
        "flow_terminator",
        Rect::new(210.0, 18.0, 180.0, 44.0),
        start,
    );
    let first = shape(&mut diagram, "flow_process", 300.0, 130.0, first);
    let question = boxed(
        &mut diagram,
        "flow_decision",
        Rect::new(230.0, 200.0, 140.0, 70.0),
        question,
    );
    let yes_step = shape(&mut diagram, "flow_process", 300.0, 350.0, yes_step);
    let no_step = shape(&mut diagram, "flow_process", 500.0, 235.0, no_step);
    let end = boxed(
        &mut diagram,
        "flow_terminator",
        Rect::new(210.0, 428.0, 180.0, 44.0),
        end,
    );
    link(&mut diagram, start, first, "");
    link(&mut diagram, first, question, "");
    link(&mut diagram, question, yes_step, yes);
    link(&mut diagram, question, no_step, no);
    link(&mut diagram, yes_step, end, "");
    if let Some(back) = link(&mut diagram, no_step, end, "") {
        elbow(&mut diagram, back, 500.0, 450.0);
    }
    diagram
}

/// An order approval: receive it, check the stock, then ship or tell the customer.
pub fn flowchart() -> Diagram {
    decision_flow([
        tr!("templates.flowchart.start"),
        tr!("templates.flowchart.receive"),
        tr!("templates.flowchart.in_stock"),
        tr!("templates.flowchart.ship"),
        tr!("templates.flowchart.notify"),
        tr!("templates.flowchart.end"),
        tr!("templates.flowchart.yes"),
        tr!("templates.flowchart.no"),
    ])
}

/// A password reset that never tells whether an e-mail has an account.
pub fn password_reset() -> Diagram {
    decision_flow([
        tr!("templates.password_reset.start"),
        tr!("templates.password_reset.email"),
        tr!("templates.password_reset.found"),
        tr!("templates.password_reset.send"),
        tr!("templates.password_reset.same"),
        tr!("templates.password_reset.end"),
        tr!("templates.flowchart.yes"),
        tr!("templates.flowchart.no"),
    ])
}

/// A state machine of two states in a row, a choice, and two outcomes, one final and one that loops back to the
/// first state. `texts` holds the two states, the two outcomes, the event between the states, the event into the
/// choice, the two guards, and the event that loops back.
fn review_loop(texts: [&str; 9]) -> Diagram {
    let [first, second, done, back, go, decide, ok, not_ok, again] = texts;
    let mut diagram = Diagram::new(DiagramKind::State, "");
    let initial = shape(&mut diagram, "uml_initial_state", 40.0, 130.0, "");
    let first = shape(&mut diagram, "uml_state", 160.0, 130.0, first);
    let second = shape(&mut diagram, "uml_state", 360.0, 130.0, second);
    let choice = shape(&mut diagram, "uml_choice", 510.0, 130.0, "");
    let done = shape(&mut diagram, "uml_state", 660.0, 50.0, done);
    let back = shape(&mut diagram, "uml_state", 660.0, 220.0, back);
    let fin = shape(&mut diagram, "uml_final_state", 820.0, 50.0, "");
    link(&mut diagram, initial, first, "");
    link(&mut diagram, first, second, go);
    link(&mut diagram, second, choice, decide);
    link(&mut diagram, choice, done, ok);
    link(&mut diagram, choice, back, not_ok);
    link(&mut diagram, done, fin, "");
    if let Some(fix) = link(&mut diagram, back, first, again) {
        elbow(&mut diagram, fix, 160.0, 220.0);
    }
    diagram
}

/// The life of a document under review, with a loop back when it is rejected.
pub fn state() -> Diagram {
    review_loop([
        tr!("templates.state.draft"),
        tr!("templates.state.sent"),
        tr!("templates.state.approved"),
        tr!("templates.state.rejected"),
        tr!("templates.state.submit"),
        tr!("templates.state.review"),
        tr!("templates.state.ok"),
        tr!("templates.state.refused"),
        tr!("templates.state.fix"),
    ])
}

/// A support ticket that waits for the customer when it needs more information.
pub fn ticket() -> Diagram {
    review_loop([
        tr!("templates.ticket.open"),
        tr!("templates.ticket.working"),
        tr!("templates.ticket.resolved"),
        tr!("templates.ticket.waiting"),
        tr!("templates.ticket.assign"),
        tr!("templates.ticket.answer"),
        tr!("templates.ticket.solved"),
        tr!("templates.ticket.needs_info"),
        tr!("templates.ticket.reply"),
    ])
}

/// Makes `line` from `parent` to `child` leave the bottom of `parent` and meet the top of `child` through a bus halfway
/// between them, so every child of `parent` hangs from the same rail.
fn bus(diagram: &mut Diagram, line: ElementId, parent: ElementId, child: ElementId) {
    let (Some(from), Some(to)) = (
        diagram.get(parent).map(|e| e.bounds),
        diagram.get(child).map(|e| e.bounds),
    ) else {
        return;
    };
    let rail = (from.bottom() + to.y) / 2.0;
    if let Some(line) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        line.path = LinePath::Orthogonal;
        line.points = vec![
            from.center(),
            Point::new(from.center().x, rail),
            Point::new(to.center().x, rail),
            to.center(),
        ];
        line.smart = false;
    }
}

/// A work breakdown of `root` into four deliverables of two work packages each.
fn breakdown(root: &str, branches: [(&str, [&str; 2]); 4]) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Wbs, "");
    let root = shape(&mut diagram, "wbs_package", 450.0, 40.0, root);
    for (i, (name, tasks)) in branches.into_iter().enumerate() {
        let x = 120.0 + i as f32 * 220.0;
        let part = shape(&mut diagram, "wbs_package", x, 160.0, name);
        let line = edit::add_line(&mut diagram, root, part, true);
        bus(&mut diagram, line, root, part);
        let mut above = part;
        for (j, task) in tasks.into_iter().enumerate() {
            let element_id = shape(
                &mut diagram,
                "wbs_package",
                x,
                270.0 + j as f32 * 90.0,
                task,
            );
            edit::add_line(&mut diagram, above, element_id, true);
            above = element_id;
        }
    }
    diagram
}

/// A small website project split into four deliverables of two work packages each.
pub fn wbs() -> Diagram {
    breakdown(
        tr!("templates.wbs.root"),
        [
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
        ],
    )
}

/// Moving an office: planning, the move itself, IT and settling in.
pub fn office_move() -> Diagram {
    breakdown(
        tr!("templates.office_move.root"),
        [
            (
                tr!("templates.office_move.plan"),
                [
                    tr!("templates.office_move.budget"),
                    tr!("templates.office_move.floor_plan"),
                ],
            ),
            (
                tr!("templates.office_move.moving"),
                [
                    tr!("templates.office_move.packing"),
                    tr!("templates.office_move.transport"),
                ],
            ),
            (
                tr!("templates.office_move.it"),
                [
                    tr!("templates.office_move.network"),
                    tr!("templates.office_move.desks"),
                ],
            ),
            (
                tr!("templates.office_move.settle"),
                [
                    tr!("templates.office_move.signs"),
                    tr!("templates.office_move.welcome"),
                ],
            ),
        ],
    )
}

/// Makes `line` an elbow that turns at each of `turns`.
fn route_through(diagram: &mut Diagram, line: Option<ElementId>, turns: &[Point]) {
    let Some(line) = line else {
        return;
    };
    square(diagram, line);
    let Some(line) = diagram.get_mut(line).and_then(|e| e.line_mut()) else {
        return;
    };
    if turns.is_empty() {
        return;
    }
    let at = line.points.len().min(1);
    line.points.splice(at..at, turns.iter().copied());
    line.smart = false;
}

/// An order followed across customer, sales and warehouse swimlanes: a decision on stock, the card charge, a fork that
/// labels and packs at once, and the join before shipping.
pub fn order_to_delivery() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Activity, "");
    let lanes = [
        tr!("templates.order_delivery.customer"),
        tr!("templates.order_delivery.sales"),
        tr!("templates.order_delivery.warehouse"),
    ];
    // The gaps keep organizing from pushing the lanes apart.
    let columns = [(20.0, 220.0), (260.0, 300.0), (580.0, 400.0)];
    for (name, (x, w)) in lanes.into_iter().zip(columns) {
        let lane = boxed(
            &mut diagram,
            "activity_lane",
            Rect::new(x, 20.0, w, 730.0),
            name,
        );
        if let Some(element) = diagram.get_mut(lane) {
            element.container = true;
        }
    }
    let start = shape(&mut diagram, "activity_initial", 130.0, 80.0, "");
    let place = shape(
        &mut diagram,
        "activity_action",
        130.0,
        150.0,
        tr!("templates.order_delivery.place"),
    );
    let check = shape(
        &mut diagram,
        "activity_action",
        420.0,
        150.0,
        tr!("templates.order_delivery.check"),
    );
    let stock = boxed(
        &mut diagram,
        "activity_decision",
        Rect::new(355.0, 220.0, 130.0, 60.0),
        tr!("templates.order_delivery.in_stock"),
    );
    let apologize = shape(
        &mut diagram,
        "activity_action",
        130.0,
        250.0,
        tr!("templates.order_delivery.apologize"),
    );
    let cancelled = shape(&mut diagram, "activity_final", 130.0, 340.0, "");
    let fork = boxed(
        &mut diagram,
        "activity_fork_join",
        Rect::new(640.0, 395.0, 280.0, 10.0),
        "",
    );
    let charge = shape(
        &mut diagram,
        "activity_action",
        420.0,
        340.0,
        tr!("templates.order_delivery.charge"),
    );
    let label = shape(
        &mut diagram,
        "activity_action",
        715.0,
        480.0,
        tr!("templates.order_delivery.label"),
    );
    let pack = shape(
        &mut diagram,
        "activity_action",
        845.0,
        480.0,
        tr!("templates.order_delivery.pack"),
    );
    let join = boxed(
        &mut diagram,
        "activity_fork_join",
        Rect::new(640.0, 555.0, 280.0, 10.0),
        "",
    );
    let ship = shape(
        &mut diagram,
        "activity_action",
        780.0,
        630.0,
        tr!("templates.order_delivery.ship"),
    );
    let receive = shape(
        &mut diagram,
        "activity_action",
        130.0,
        630.0,
        tr!("templates.order_delivery.receive"),
    );
    let end = shape(&mut diagram, "activity_final", 130.0, 710.0, "");
    diagram.adopt(&[
        start, place, check, stock, apologize, cancelled, fork, charge, label, pack, join, ship,
        receive, end,
    ]);
    let yes = tr!("templates.activity.yes");
    let no = tr!("templates.activity.no");
    for (from, to, text) in [
        (start, place, ""),
        (place, check, ""),
        (check, stock, ""),
        (stock, apologize, no),
        (apologize, cancelled, ""),
        (stock, charge, yes),
        (fork, label, ""),
        (fork, pack, ""),
        (label, join, ""),
        (pack, join, ""),
        (join, ship, ""),
        (ship, receive, ""),
        (receive, end, ""),
    ] {
        if let Some(line) = link(&mut diagram, from, to, text) {
            square(&mut diagram, line);
        }
    }
    let packing = link(&mut diagram, charge, fork, "");
    route_through(&mut diagram, packing, &[Point::new(780.0, 340.0)]);
    diagram
}

/// A sign-in that counts the failed attempts and locks the account after the third one.
pub fn sign_in_lockout() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Activity, "");
    let start = shape(&mut diagram, "activity_initial", 240.0, 40.0, "");
    let enter = boxed(
        &mut diagram,
        "activity_action",
        Rect::new(150.0, 91.0, 180.0, 58.0),
        tr!("templates.lockout.enter"),
    );
    let verify = boxed(
        &mut diagram,
        "activity_action",
        Rect::new(150.0, 191.0, 180.0, 58.0),
        tr!("templates.lockout.verify"),
    );
    let valid = boxed(
        &mut diagram,
        "activity_decision",
        Rect::new(175.0, 290.0, 130.0, 60.0),
        tr!("templates.lockout.valid"),
    );
    let open = boxed(
        &mut diagram,
        "activity_action",
        Rect::new(150.0, 411.0, 180.0, 58.0),
        tr!("templates.lockout.open"),
    );
    let signed_in = shape(&mut diagram, "activity_final", 240.0, 530.0, "");
    let count = boxed(
        &mut diagram,
        "activity_action",
        Rect::new(430.0, 291.0, 180.0, 58.0),
        tr!("templates.lockout.count"),
    );
    let third = boxed(
        &mut diagram,
        "activity_decision",
        Rect::new(455.0, 390.0, 130.0, 60.0),
        tr!("templates.lockout.third"),
    );
    let lock = boxed(
        &mut diagram,
        "activity_action",
        Rect::new(430.0, 501.0, 180.0, 58.0),
        tr!("templates.lockout.lock"),
    );
    let locked = shape(&mut diagram, "activity_final", 520.0, 620.0, "");
    let yes = tr!("templates.activity.yes");
    let no = tr!("templates.activity.no");
    for (from, to, text) in [
        (start, enter, ""),
        (enter, verify, ""),
        (verify, valid, ""),
        (valid, open, yes),
        (open, signed_in, ""),
        (valid, count, no),
        (count, third, ""),
        (third, lock, yes),
        (lock, locked, ""),
    ] {
        if let Some(line) = link(&mut diagram, from, to, text) {
            square(&mut diagram, line);
        }
    }
    let retry = link(&mut diagram, third, enter, no);
    route_through(
        &mut diagram,
        retry,
        &[Point::new(660.0, 420.0), Point::new(660.0, 120.0)],
    );
    diagram
}
