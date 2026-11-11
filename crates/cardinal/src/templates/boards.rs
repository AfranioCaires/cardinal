use cardinal_core::{shapes, Bends, Color, Diagram, DiagramKind, ElementId, Rect};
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

/// Adds system design shape `id` filling `r`, with the shape's default text.
fn part(d: &mut Diagram, id: &str, r: Rect) -> ElementId {
    let text = shapes::def(id).map_or("", |def| def.text());
    boxed(d, id, r, text)
}

/// Web and mobile clients reaching services in a cloud network through a load balancer and a gateway, with a
/// cache, a database, a queue drained by a worker, and object storage.
pub fn architecture() -> Diagram {
    let mut d = Diagram::new(DiagramKind::SystemDesign, "");
    let tile = |x: f32, y: f32| Rect::new(x, y, 130.0, 84.0);
    let zone = boxed(
        &mut d,
        "sys_zone",
        Rect::new(290.0, 20.0, 840.0, 420.0),
        tr!("templates.architecture.cloud"),
    );
    let lb = part(&mut d, "sys_load_balancer", tile(320.0, 170.0));
    let gateway = part(&mut d, "sys_gateway", tile(490.0, 170.0));
    let auth = part(&mut d, "sys_auth", tile(490.0, 320.0));
    let api = boxed(
        &mut d,
        "sys_service",
        tile(660.0, 170.0),
        tr!("templates.architecture.api"),
    );
    let queue = part(&mut d, "sys_queue", tile(660.0, 320.0));
    let cache = part(&mut d, "sys_cache", tile(840.0, 50.0));
    let db = part(&mut d, "sys_database", Rect::new(855.0, 165.0, 100.0, 96.0));
    let worker = part(&mut d, "sys_worker", Rect::new(840.0, 327.0, 130.0, 70.0));
    let bucket = part(&mut d, "sys_bucket", tile(985.0, 320.0));
    hold(
        &mut d,
        zone,
        &[lb, gateway, auth, api, queue, cache, db, worker, bucket],
    );
    let cdn = part(&mut d, "sys_cdn", tile(110.0, 20.0));
    let web = part(&mut d, "sys_client", tile(110.0, 150.0));
    let mobile = part(&mut d, "sys_mobile", tile(110.0, 290.0));
    let user = part(&mut d, "sys_user", Rect::new(20.0, 210.0, 44.0, 80.0));
    wire(&mut d, user, web, "");
    wire(&mut d, user, mobile, "");
    wire(&mut d, web, cdn, "");
    wire(&mut d, web, lb, "HTTPS");
    wire(&mut d, mobile, lb, "");
    wire(&mut d, lb, gateway, "");
    wire(&mut d, gateway, auth, "");
    wire(&mut d, gateway, api, "");
    wire(&mut d, api, cache, "");
    wire(&mut d, api, db, "");
    wire(&mut d, api, queue, tr!("templates.architecture.enqueue"));
    wire(&mut d, worker, queue, tr!("templates.architecture.consume"));
    wire(&mut d, worker, bucket, "");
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
