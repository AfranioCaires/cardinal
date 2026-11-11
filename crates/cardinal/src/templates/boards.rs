use cardinal_core::{Bends, Color, Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link, square};

/// Dark text kept readable on the light card fills in either theme.
const CARD_INK: Color = Color(32, 32, 36, 255);

/// Makes `holder` a container and puts `held` inside it.
fn hold(d: &mut Diagram, holder: ElementId, held: &[ElementId]) {
    if let Some(e) = d.get_mut(holder) {
        e.container = true;
    }
    d.adopt(held);
}

/// Links `a` to `b` with an orthogonal, rounded line.
fn wire(d: &mut Diagram, a: ElementId, b: ElementId, text: &str) {
    let line = link(d, a, b, text);
    square(d, line);
    if let Some(l) = d.get_mut(line).and_then(|e| e.line_mut()) {
        l.bends = Bends::Rounded;
    }
}

/// Web and mobile clients calling a cloud API that stores data and queues background work.
pub fn architecture() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Free, "");
    let cloud = boxed(
        &mut d,
        "free_container",
        Rect::new(260.0, 20.0, 470.0, 300.0),
        tr!("templates.architecture.cloud"),
    );
    let api = boxed(
        &mut d,
        "free_rounded_rectangle",
        Rect::new(310.0, 80.0, 130.0, 58.0),
        tr!("templates.architecture.api"),
    );
    let worker = boxed(
        &mut d,
        "free_rounded_rectangle",
        Rect::new(310.0, 220.0, 130.0, 58.0),
        tr!("templates.architecture.worker"),
    );
    let db = boxed(
        &mut d,
        "free_cylinder",
        Rect::new(580.0, 65.0, 100.0, 90.0),
        tr!("templates.architecture.database"),
    );
    let queue = boxed(
        &mut d,
        "free_rectangle",
        Rect::new(565.0, 220.0, 130.0, 58.0),
        tr!("templates.architecture.queue"),
    );
    hold(&mut d, cloud, &[api, worker, db, queue]);
    let web = boxed(
        &mut d,
        "free_rounded_rectangle",
        Rect::new(40.0, 60.0, 130.0, 58.0),
        tr!("templates.architecture.browser"),
    );
    let mobile = boxed(
        &mut d,
        "free_rounded_rectangle",
        Rect::new(40.0, 200.0, 130.0, 58.0),
        tr!("templates.architecture.mobile"),
    );
    wire(&mut d, web, api, "HTTPS");
    wire(&mut d, mobile, api, "HTTPS");
    wire(&mut d, api, db, "");
    wire(&mut d, api, queue, tr!("templates.architecture.enqueue"));
    wire(&mut d, worker, queue, tr!("templates.architecture.consume"));
    d
}

/// Three columns of cards: to do, doing and done.
pub fn kanban() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Free, "");
    let columns = [
        (
            tr!("templates.kanban.todo"),
            Color(255, 241, 186, 255),
            vec![
                tr!("templates.kanban.scope"),
                tr!("templates.kanban.research"),
                tr!("templates.kanban.budget"),
            ],
        ),
        (
            tr!("templates.kanban.doing"),
            Color(214, 232, 255, 255),
            vec![
                tr!("templates.kanban.prototype"),
                tr!("templates.kanban.copy"),
            ],
        ),
        (
            tr!("templates.kanban.done"),
            Color(214, 245, 224, 255),
            vec![tr!("templates.kanban.kickoff")],
        ),
    ];
    for (i, (title, fill, cards)) in columns.into_iter().enumerate() {
        let x = 20.0 + i as f32 * 240.0;
        let column = boxed(
            &mut d,
            "free_container",
            Rect::new(x, 20.0, 220.0, 420.0),
            title,
        );
        let held: Vec<ElementId> = cards
            .into_iter()
            .enumerate()
            .map(|(j, text)| {
                let r = Rect::new(x + 15.0, 70.0 + j as f32 * 74.0, 190.0, 58.0);
                let card = boxed(&mut d, "free_rounded_rectangle", r, text);
                if let Some(e) = d.get_mut(card) {
                    e.style.fill = Some(fill);
                    e.style.text_color = Some(CARD_INK);
                }
                card
            })
            .collect();
        hold(&mut d, column, &held);
    }
    d
}
