use cardinal_core::extra::{CIDR, IP};
use cardinal_core::{Color, Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link, square};

/// Color of fiber links, as the cable picker sets it.
const FIBER: Color = Color(0xb2, 0x6a, 0x00, 255);

/// Adds network device `id` named `name` with address `ip`, its picture's top left at (`x`, `y`) and its default
/// size.
fn device(diagram: &mut Diagram, id: &str, name: &str, ip: &str, x: f32, y: f32) -> ElementId {
    let (w, h) = cardinal_core::shapes::def(id).map_or((56.0, 48.0), |def| def.size);
    let element_id = boxed(diagram, id, Rect::new(x, y, w, h), name);
    if let Some(el) = diagram.get_mut(element_id).filter(|_| !ip.is_empty()) {
        el.extra.insert(IP.into(), ip.into());
    }
    element_id
}

/// Adds a VLAN zone filling `rect`, named `name` and holding addresses `cidr`.
fn zone(diagram: &mut Diagram, name: &str, cidr: &str, rect: Rect) -> ElementId {
    let element_id = boxed(diagram, "net_zone", rect, name);
    if let Some(element) = diagram.get_mut(element_id) {
        element.extra.insert(CIDR.into(), cidr.into());
        element.container = true;
    }
    element_id
}

/// Cables `from` to `to` at `speed`, with the ports at each end.
fn cable(
    diagram: &mut Diagram,
    from: ElementId,
    to: ElementId,
    speed: &str,
    ports: (&str, &str),
) -> Option<ElementId> {
    let line = link(diagram, from, to, speed)?;
    if let Some(connector) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        connector.a.label = ports.0.into();
        connector.line_end.label = ports.1.into();
    }
    Some(line)
}

/// A small office: the internet through a firewall and a router to a core switch, which trunks to an access
/// switch in a server VLAN and another in an office VLAN with a Wi-Fi access point, a workstation and a printer.
pub fn network() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Network, "");
    let internet = boxed(
        &mut diagram,
        "net_cloud",
        Rect::new(20.0, 295.0, 120.0, 70.0),
        tr!("templates.network.internet"),
    );
    let firewall = device(&mut diagram, "net_firewall", "fw01", "", 230.0, 308.0);
    let router = device(&mut diagram, "net_router", "gw01", "", 390.0, 310.0);
    let core = device(&mut diagram, "net_switch", "core01", "", 590.0, 315.0);
    zone(
        &mut diagram,
        tr!("templates.network.servers"),
        "10.0.10.0/24",
        Rect::new(780.0, 0.0, 420.0, 330.0),
    );
    let sw_srv = device(
        &mut diagram,
        "net_switch",
        "sw-srv",
        "10.0.10.2",
        810.0,
        145.0,
    );
    let app1 = device(
        &mut diagram,
        "net_server",
        "app01",
        "10.0.10.11",
        1020.0,
        36.0,
    );
    let app2 = device(
        &mut diagram,
        "net_server",
        "app02",
        "10.0.10.12",
        1020.0,
        136.0,
    );
    let db = device(
        &mut diagram,
        "net_server",
        "db01",
        "10.0.10.20",
        1020.0,
        236.0,
    );
    zone(
        &mut diagram,
        tr!("templates.network.office"),
        "10.0.20.0/24",
        Rect::new(780.0, 360.0, 420.0, 300.0),
    );
    let sw_off = device(
        &mut diagram,
        "net_switch",
        "sw-office",
        "10.0.20.3",
        810.0,
        495.0,
    );
    let printer = device(
        &mut diagram,
        "net_printer",
        "prn01",
        "10.0.20.40",
        1000.0,
        410.0,
    );
    let ap = device(&mut diagram, "net_ap", "ap01", "10.0.20.2", 1000.0, 530.0);
    let pc = device(
        &mut diagram,
        "net_workstation",
        "pc-31",
        "10.0.20.31",
        1120.0,
        528.0,
    );
    let uplink = cable(&mut diagram, internet, firewall, "1 Gb", ("", "WAN"));
    if let Some(element) = uplink.and_then(|line| diagram.get_mut(line)) {
        element.style.border = Some(FIBER);
    }
    cable(&mut diagram, firewall, router, "1 Gb", ("LAN", "Gi0/0"));
    cable(&mut diagram, router, core, "10 Gb", ("Te0/1", "Te1/1"));
    for access in [sw_srv, sw_off] {
        if let Some(line) = cable(&mut diagram, core, access, "10 Gb", ("", "")) {
            square(&mut diagram, line);
        }
    }
    for (access, target) in [
        (sw_srv, app1),
        (sw_srv, app2),
        (sw_srv, db),
        (sw_off, printer),
        (sw_off, ap),
    ] {
        if let Some(line) = cable(&mut diagram, access, target, "", ("", "")) {
            square(&mut diagram, line);
        }
    }
    let wifi = cable(&mut diagram, ap, pc, "Wi-Fi", ("", ""));
    if let Some(connector) = wifi
        .and_then(|line| diagram.get_mut(line))
        .and_then(|e| e.line_mut())
    {
        connector.dashed = true;
    }
    diagram.adopt(&[sw_srv, app1, app2, db]);
    diagram.adopt(&[sw_off, ap, pc, printer]);
    diagram
}

/// A home: the internet through the router to a switch in the family network, with a desktop and a printer, and
/// a Wi-Fi access point in a separate guest network.
pub fn home_network() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Network, "");
    let internet = boxed(
        &mut diagram,
        "net_cloud",
        Rect::new(20.0, 185.0, 120.0, 70.0),
        tr!("templates.network.internet"),
    );
    let router = device(&mut diagram, "net_router", "router", "", 230.0, 200.0);
    zone(
        &mut diagram,
        tr!("templates.home_network.family"),
        "192.168.1.0/24",
        Rect::new(400.0, 0.0, 420.0, 230.0),
    );
    let switch = device(
        &mut diagram,
        "net_switch",
        "sw-home",
        "192.168.1.2",
        430.0,
        95.0,
    );
    let desktop = device(
        &mut diagram,
        "net_workstation",
        "desktop",
        "192.168.1.10",
        650.0,
        36.0,
    );
    let printer = device(
        &mut diagram,
        "net_printer",
        "printer",
        "192.168.1.20",
        650.0,
        136.0,
    );
    zone(
        &mut diagram,
        tr!("templates.home_network.guests"),
        "192.168.50.0/24",
        Rect::new(400.0, 260.0, 420.0, 180.0),
    );
    let ap = device(
        &mut diagram,
        "net_ap",
        "ap-guest",
        "192.168.50.2",
        430.0,
        330.0,
    );
    let laptop = device(
        &mut diagram,
        "net_workstation",
        "laptop",
        "192.168.50.20",
        650.0,
        330.0,
    );
    cable(&mut diagram, internet, router, "500 Mb", ("", "WAN"));
    for target in [switch, ap] {
        if let Some(line) = cable(&mut diagram, router, target, "1 Gb", ("", "")) {
            square(&mut diagram, line);
        }
    }
    for target in [desktop, printer] {
        if let Some(line) = cable(&mut diagram, switch, target, "", ("", "")) {
            square(&mut diagram, line);
        }
    }
    let wifi = cable(&mut diagram, ap, laptop, "Wi-Fi", ("", ""));
    if let Some(connector) = wifi
        .and_then(|line| diagram.get_mut(line))
        .and_then(|e| e.line_mut())
    {
        connector.dashed = true;
    }
    diagram.adopt(&[switch, desktop, printer]);
    diagram.adopt(&[ap, laptop]);
    diagram
}

#[cfg(test)]
mod tests {
    use cardinal_core::network::{address_problem, AddressProblem};

    #[test]
    fn starter_devices_sit_in_their_subnets_until_an_address_moves_out() {
        let mut diagram = super::network();
        assert!(diagram
            .elements
            .iter()
            .all(|e| address_problem(&diagram, e).is_none()));
        let db = diagram
            .elements
            .iter()
            .find(|e| e.text == "db01")
            .unwrap()
            .id;
        let database = diagram.get_mut(db).unwrap();
        database
            .extra
            .insert(cardinal_core::extra::IP.into(), "10.0.20.9".into());
        let element = diagram.get(db).unwrap();
        assert_eq!(
            address_problem(&diagram, element),
            Some(AddressProblem::OutsideZone)
        );
    }
}
