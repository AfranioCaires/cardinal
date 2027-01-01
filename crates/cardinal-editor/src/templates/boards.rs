use cardinal_core::{shapes, Bends, Color, Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link, square};

/// Makes `holder` a container and puts `held` inside it.
pub(super) fn hold(diagram: &mut Diagram, holder: ElementId, held: &[ElementId]) {
    if let Some(element) = diagram.get_mut(holder) {
        element.container = true;
    }
    diagram.adopt(held);
}

/// Links `from` to `to` with an orthogonal, rounded line.
fn wire(diagram: &mut Diagram, from: ElementId, to: ElementId, text: &str) {
    let Some(line) = link(diagram, from, to, text) else {
        return;
    };
    square(diagram, line);
    if let Some(connector) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        connector.bends = Bends::Rounded;
    }
}

/// Adds system design shape `id` filling `rect`, with the shape's default text.
fn part(diagram: &mut Diagram, id: &str, rect: Rect) -> ElementId {
    let text = shapes::def(id).map_or("", |def| def.text());
    boxed(diagram, id, rect, text)
}

/// Web and mobile clients reaching services in a cloud network through a load balancer and a gateway, with a
/// cache, a database, a queue drained by a worker, and object storage.
pub fn architecture() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, "");
    let tile = |x: f32, y: f32| Rect::new(x, y, 130.0, 84.0);
    let zone = boxed(
        &mut diagram,
        "sys_zone",
        Rect::new(290.0, 20.0, 840.0, 420.0),
        tr!("templates.architecture.cloud"),
    );
    let lb = part(&mut diagram, "sys_load_balancer", tile(320.0, 170.0));
    let gateway = part(&mut diagram, "sys_gateway", tile(490.0, 170.0));
    let auth = part(&mut diagram, "sys_auth", tile(490.0, 320.0));
    let api = boxed(
        &mut diagram,
        "sys_service",
        tile(660.0, 170.0),
        tr!("templates.architecture.api"),
    );
    let queue = part(&mut diagram, "sys_queue", tile(660.0, 320.0));
    let cache = part(&mut diagram, "sys_cache", tile(840.0, 50.0));
    let db = part(
        &mut diagram,
        "sys_database",
        Rect::new(855.0, 165.0, 100.0, 96.0),
    );
    let worker = part(
        &mut diagram,
        "sys_worker",
        Rect::new(840.0, 327.0, 130.0, 70.0),
    );
    let bucket = part(&mut diagram, "sys_bucket", tile(985.0, 320.0));
    hold(
        &mut diagram,
        zone,
        &[lb, gateway, auth, api, queue, cache, db, worker, bucket],
    );
    let cdn = part(&mut diagram, "sys_cdn", tile(110.0, 20.0));
    let web = part(&mut diagram, "sys_client", tile(110.0, 150.0));
    let mobile = part(&mut diagram, "sys_mobile", tile(110.0, 290.0));
    let user = part(&mut diagram, "sys_user", Rect::new(20.0, 210.0, 44.0, 80.0));
    wire(&mut diagram, user, web, "");
    wire(&mut diagram, user, mobile, "");
    wire(&mut diagram, web, cdn, "");
    wire(&mut diagram, web, lb, "HTTPS");
    wire(&mut diagram, mobile, lb, "");
    wire(&mut diagram, lb, gateway, "");
    wire(&mut diagram, gateway, auth, "");
    wire(&mut diagram, gateway, api, "");
    wire(&mut diagram, api, cache, "");
    wire(&mut diagram, api, db, "");
    wire(
        &mut diagram,
        api,
        queue,
        tr!("templates.architecture.enqueue"),
    );
    wire(
        &mut diagram,
        worker,
        queue,
        tr!("templates.architecture.consume"),
    );
    wire(&mut diagram, worker, bucket, "");
    diagram
}

/// Customers and couriers using their apps, which reach an orders service and a dispatch service through a
/// gateway; orders are stored and published on a queue that dispatch and notifications consume, and dispatch
/// asks a maps service outside the cloud for routes.
pub fn delivery() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, "");
    let tile = |x: f32, y: f32| Rect::new(x, y, 130.0, 84.0);
    let zone = boxed(
        &mut diagram,
        "sys_zone",
        Rect::new(290.0, 20.0, 760.0, 400.0),
        tr!("templates.architecture.cloud"),
    );
    let gateway = part(&mut diagram, "sys_gateway", tile(320.0, 160.0));
    let orders = boxed(
        &mut diagram,
        "sys_service",
        tile(490.0, 60.0),
        tr!("templates.delivery.orders"),
    );
    let dispatch = boxed(
        &mut diagram,
        "sys_service",
        tile(490.0, 260.0),
        tr!("templates.delivery.dispatch"),
    );
    let queue = part(&mut diagram, "sys_queue", tile(660.0, 160.0));
    let db = part(
        &mut diagram,
        "sys_database",
        Rect::new(855.0, 54.0, 100.0, 96.0),
    );
    let notify = boxed(
        &mut diagram,
        "sys_service",
        tile(840.0, 260.0),
        tr!("templates.delivery.notifications"),
    );
    hold(
        &mut diagram,
        zone,
        &[gateway, orders, dispatch, queue, db, notify],
    );
    let maps = boxed(
        &mut diagram,
        "sys_external",
        tile(490.0, 460.0),
        tr!("templates.delivery.maps"),
    );
    let customer = boxed(
        &mut diagram,
        "sys_user",
        Rect::new(20.0, 62.0, 44.0, 80.0),
        tr!("templates.delivery.customer"),
    );
    let courier = boxed(
        &mut diagram,
        "sys_user",
        Rect::new(20.0, 262.0, 44.0, 80.0),
        tr!("templates.delivery.courier"),
    );
    let shop_app = boxed(
        &mut diagram,
        "sys_mobile",
        tile(110.0, 60.0),
        tr!("templates.delivery.customer_app"),
    );
    let courier_app = boxed(
        &mut diagram,
        "sys_mobile",
        tile(110.0, 260.0),
        tr!("templates.delivery.courier_app"),
    );
    wire(&mut diagram, customer, shop_app, "");
    wire(&mut diagram, courier, courier_app, "");
    wire(&mut diagram, shop_app, gateway, "HTTPS");
    wire(&mut diagram, courier_app, gateway, "");
    wire(&mut diagram, gateway, orders, "");
    wire(&mut diagram, gateway, dispatch, "");
    wire(&mut diagram, orders, db, "");
    wire(
        &mut diagram,
        orders,
        queue,
        tr!("templates.delivery.publishes"),
    );
    wire(
        &mut diagram,
        dispatch,
        queue,
        tr!("templates.architecture.consume"),
    );
    wire(
        &mut diagram,
        notify,
        queue,
        tr!("templates.architecture.consume"),
    );
    wire(
        &mut diagram,
        dispatch,
        maps,
        tr!("templates.delivery.routes"),
    );
    diagram
}

/// Columns named by the first of each pair, holding a card for each of its texts.
fn board(columns: Vec<(&str, Vec<&str>)>) -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Free, "");
    for (i, (title, cards)) in columns.into_iter().enumerate() {
        let x = 20.0 + i as f32 * 240.0;
        let column = boxed(
            &mut diagram,
            "free_container",
            Rect::new(x, 20.0, 220.0, 420.0),
            title,
        );
        let held: Vec<ElementId> = cards
            .into_iter()
            .enumerate()
            .map(|(j, text)| {
                let rect = Rect::new(x + 15.0, 70.0 + j as f32 * 74.0, 190.0, 58.0);
                boxed(&mut diagram, "free_rounded_rectangle", rect, text)
            })
            .collect();
        hold(&mut diagram, column, &held);
    }
    diagram
}

/// Three columns of cards: to do, doing and done.
pub fn kanban() -> Diagram {
    board(vec![
        (
            tr!("templates.kanban.todo"),
            vec![
                tr!("templates.kanban.scope"),
                tr!("templates.kanban.research"),
                tr!("templates.kanban.budget"),
            ],
        ),
        (
            tr!("templates.kanban.doing"),
            vec![
                tr!("templates.kanban.prototype"),
                tr!("templates.kanban.copy"),
            ],
        ),
        (
            tr!("templates.kanban.done"),
            vec![tr!("templates.kanban.kickoff")],
        ),
    ])
}

/// A sprint retrospective: what went well, what to improve and the actions agreed.
pub fn retro() -> Diagram {
    board(vec![
        (
            tr!("templates.retro.well"),
            vec![
                tr!("templates.retro.pairing"),
                tr!("templates.retro.release"),
            ],
        ),
        (
            tr!("templates.retro.improve"),
            vec![
                tr!("templates.retro.meetings"),
                tr!("templates.retro.tests"),
                tr!("templates.retro.scope"),
            ],
        ),
        (
            tr!("templates.retro.actions"),
            vec![tr!("templates.retro.agenda"), tr!("templates.retro.ci")],
        ),
    ])
}

/// Excalidraw's own light backgrounds.
const YELLOW: Color = Color(255, 236, 153, 255);
const GREEN: Color = Color(178, 242, 187, 255);
const BLUE: Color = Color(165, 216, 255, 255);
const RED: Color = Color(255, 201, 201, 255);

/// Adds hand-drawn shape `id` filling `rect`, filled with `fill`.
fn sketched(diagram: &mut Diagram, id: &str, rect: Rect, fill: Color, text: &str) -> ElementId {
    let element_id = boxed(diagram, id, rect, text);
    if let Some(element) = diagram.get_mut(element_id) {
        element.style.fill = Some(fill);
    }
    element_id
}

/// A question in the middle of a whiteboard with ideas around it, one of them already broken into a first step.
pub fn brainstorm() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Excalidraw, "");
    let question = sketched(
        &mut diagram,
        "sketch_ellipse",
        Rect::new(330.0, 210.0, 280.0, 130.0),
        YELLOW,
        tr!("templates.brainstorm.question"),
    );
    let ideas = [
        (40.0, 60.0, BLUE, tr!("templates.brainstorm.checklist")),
        (370.0, 30.0, GREEN, tr!("templates.brainstorm.buddy")),
        (700.0, 60.0, RED, tr!("templates.brainstorm.sandbox")),
        (40.0, 410.0, GREEN, tr!("templates.brainstorm.videos")),
        (700.0, 410.0, BLUE, tr!("templates.brainstorm.docs")),
    ];
    let cards: Vec<_> = ideas
        .into_iter()
        .map(|(x, y, fill, text)| {
            let rect = Rect::new(x, y, 210.0, 80.0);
            sketched(&mut diagram, "sketch_rectangle", rect, fill, text)
        })
        .collect();
    for &card in &cards {
        link(&mut diagram, question, card, "");
    }
    let next = sketched(
        &mut diagram,
        "sketch_rectangle",
        Rect::new(370.0, 460.0, 210.0, 80.0),
        YELLOW,
        tr!("templates.brainstorm.next"),
    );
    if let Some(&videos) = cards.get(3) {
        link(&mut diagram, videos, next, "");
    }
    diagram
}

/// A hand-drawn retrospective: what went well and what hurt, with arrows from the problems to the actions.
pub fn sketch_retro() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Excalidraw, "");
    let columns = [
        (
            tr!("templates.sketch_retro.well"),
            GREEN,
            [
                tr!("templates.sketch_retro.reviews"),
                tr!("templates.sketch_retro.demo"),
                tr!("templates.sketch_retro.help"),
            ],
        ),
        (
            tr!("templates.sketch_retro.hurt"),
            RED,
            [
                tr!("templates.sketch_retro.deploys"),
                tr!("templates.sketch_retro.unclear"),
                tr!("templates.sketch_retro.alerts"),
            ],
        ),
        (
            tr!("templates.sketch_retro.actions"),
            BLUE,
            [
                tr!("templates.sketch_retro.pipeline"),
                tr!("templates.sketch_retro.criteria"),
                tr!("templates.sketch_retro.tune"),
            ],
        ),
    ];
    let mut cards = Vec::new();
    for (i, (title, fill, texts)) in columns.into_iter().enumerate() {
        let x = 20.0 + i as f32 * 320.0;
        let heading = Rect::new(x, 20.0, 250.0, 50.0);
        sketched(&mut diagram, "sketch_rectangle", heading, fill, title);
        let held: Vec<_> = texts
            .into_iter()
            .enumerate()
            .map(|(j, text)| {
                let rect = Rect::new(x + 15.0, 100.0 + j as f32 * 112.0, 220.0, 82.0);
                sketched(&mut diagram, "sketch_rectangle", rect, YELLOW, text)
            })
            .collect();
        cards.push(held);
    }
    if let [_, hurt, actions] = cards.as_slice() {
        for (&problem, &action) in hurt.iter().zip(actions) {
            link(&mut diagram, problem, action, "");
        }
    }
    diagram
}
