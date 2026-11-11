use cardinal_core::{edit, Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::{boxed, elbow, link, shape, square};

/// A flowchart that starts, does a step, asks a question, and on yes does a step and ends, or on no does
/// another step and joins the end. `t` holds the start, first step, question, yes step, no step, end, and the
/// yes and no answers.
fn decision_flow(t: [&str; 8]) -> Diagram {
    let [start, first, question, yes_step, no_step, end, yes, no] = t;
    let mut d = Diagram::new(DiagramKind::Flowchart, "");
    let start = shape(&mut d, "flow_terminator", 300.0, 40.0, start);
    let first = shape(&mut d, "flow_process", 300.0, 130.0, first);
    let question = boxed(
        &mut d,
        "flow_decision",
        Rect::new(230.0, 200.0, 140.0, 70.0),
        question,
    );
    let yes_step = shape(&mut d, "flow_process", 300.0, 350.0, yes_step);
    let no_step = shape(&mut d, "flow_process", 500.0, 235.0, no_step);
    let end = shape(&mut d, "flow_terminator", 300.0, 450.0, end);
    link(&mut d, start, first, "");
    link(&mut d, first, question, "");
    link(&mut d, question, yes_step, yes);
    link(&mut d, question, no_step, no);
    link(&mut d, yes_step, end, "");
    let back = link(&mut d, no_step, end, "");
    elbow(&mut d, back, 500.0, 450.0);
    d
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
/// first state. `t` holds the two states, the two outcomes, the event between the states, the event into the
/// choice, the two guards, and the event that loops back.
fn review_loop(t: [&str; 9]) -> Diagram {
    let [first, second, done, back, go, decide, ok, not_ok, again] = t;
    let mut d = Diagram::new(DiagramKind::State, "");
    let initial = shape(&mut d, "uml_initial_state", 40.0, 130.0, "");
    let first = shape(&mut d, "uml_state", 160.0, 130.0, first);
    let second = shape(&mut d, "uml_state", 360.0, 130.0, second);
    let choice = shape(&mut d, "uml_choice", 510.0, 130.0, "");
    let done = shape(&mut d, "uml_state", 660.0, 50.0, done);
    let back = shape(&mut d, "uml_state", 660.0, 220.0, back);
    let fin = shape(&mut d, "uml_final_state", 820.0, 50.0, "");
    link(&mut d, initial, first, "");
    link(&mut d, first, second, go);
    link(&mut d, second, choice, decide);
    link(&mut d, choice, done, ok);
    link(&mut d, choice, back, not_ok);
    link(&mut d, done, fin, "");
    let fix = link(&mut d, back, first, again);
    elbow(&mut d, fix, 160.0, 220.0);
    d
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

/// A work breakdown of `root` into four deliverables of two work packages each.
fn breakdown(root: &str, branches: [(&str, [&str; 2]); 4]) -> Diagram {
    let mut d = Diagram::new(DiagramKind::Wbs, "");
    let root = shape(&mut d, "wbs_package", 450.0, 40.0, root);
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
