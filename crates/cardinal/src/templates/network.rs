use cardinal_core::extra::{CIDR, IP};
use cardinal_core::{Color, Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link, square};

/// Color of fiber links, as the cable picker sets it.
const FIBER: Color = Color(0xe8, 0x89, 0x0c, 255);

/// Adds network device `id` named `name` with address `ip`, its picture's top left at (`x`, `y`) and its default
/// size.
fn device(d: &mut Diagram, id: &str, name: &str, ip: &str, x: f32, y: f32) -> ElementId {
    let (w, h) = cardinal_core::shapes::def(id).map_or((56.0, 48.0), |def| def.size);
    let e = boxed(d, id, Rect::new(x, y, w, h), name);
    if let Some(el) = d.get_mut(e).filter(|_| !ip.is_empty()) {
        el.extra.insert(IP.into(), ip.into());
    }
    e
}

/// Adds a VLAN zone filling `r`, named `name` and holding addresses `cidr`.
fn zone(d: &mut Diagram, name: &str, cidr: &str, r: Rect) -> ElementId {
    let z = boxed(d, "net_zone", r, name);
    if let Some(e) = d.get_mut(z) {
        e.extra.insert(CIDR.into(), cidr.into());
        e.container = true;
    }
    z
}

/// Cables `a` to `b` at `speed`, with the ports at each end.
fn cable(
    d: &mut Diagram,
    a: ElementId,
    b: ElementId,
    speed: &str,
    ports: (&str, &str),
) -> ElementId {
    let line = link(d, a, b, speed);
    if let Some(l) = d.get_mut(line).and_then(|e| e.line_mut()) {
        l.a.label = ports.0.into();
        l.b.label = ports.1.into();
    }
    line
}

/// A small office: the internet through a firewall and a router to a core switch, which trunks to an access
/// switch in a server VLAN and another in an office VLAN with a Wi-Fi access point, a workstation and a printer.
pub fn network() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Network, "");
    let internet = boxed(
        &mut d,
        "net_cloud",
        Rect::new(20.0, 295.0, 120.0, 70.0),
        tr!("templates.network.internet"),
    );
    let firewall = device(&mut d, "net_firewall", "fw01", "", 230.0, 308.0);
    let router = device(&mut d, "net_router", "gw01", "", 390.0, 310.0);
    let core = device(&mut d, "net_switch", "core01", "", 560.0, 315.0);
    zone(
        &mut d,
        tr!("templates.network.servers"),
        "10.0.10.0/24",
        Rect::new(720.0, 0.0, 420.0, 330.0),
    );
    let sw_srv = device(&mut d, "net_switch", "sw-srv", "10.0.10.2", 750.0, 145.0);
    let app1 = device(&mut d, "net_server", "app01", "10.0.10.11", 960.0, 36.0);
    let app2 = device(&mut d, "net_server", "app02", "10.0.10.12", 960.0, 136.0);
    let db = device(&mut d, "net_server", "db01", "10.0.10.20", 960.0, 236.0);
    zone(
        &mut d,
        tr!("templates.network.office"),
        "10.0.20.0/24",
        Rect::new(720.0, 360.0, 420.0, 270.0),
    );
    let sw_off = device(&mut d, "net_switch", "sw-office", "10.0.20.3", 750.0, 495.0);
    let printer = device(&mut d, "net_printer", "prn01", "10.0.20.40", 940.0, 410.0);
    let ap = device(&mut d, "net_ap", "ap01", "10.0.20.2", 940.0, 530.0);
    let pc = device(
        &mut d,
        "net_workstation",
        "pc-31",
        "10.0.20.31",
        1060.0,
        528.0,
    );
    let uplink = cable(&mut d, internet, firewall, "1 Gb", ("", "WAN"));
    if let Some(e) = d.get_mut(uplink) {
        e.style.border = Some(FIBER);
    }
    cable(&mut d, firewall, router, "1 Gb", ("LAN", "Gi0/0"));
    cable(&mut d, router, core, "10 Gb", ("Te0/1", "Te1/1"));
    for access in [sw_srv, sw_off] {
        let line = cable(&mut d, core, access, "10 Gb", ("", ""));
        square(&mut d, line);
    }
    for (access, target) in [
        (sw_srv, app1),
        (sw_srv, app2),
        (sw_srv, db),
        (sw_off, printer),
        (sw_off, ap),
    ] {
        let line = cable(&mut d, access, target, "", ("", ""));
        square(&mut d, line);
    }
    let wifi = cable(&mut d, ap, pc, "Wi-Fi", ("", ""));
    if let Some(l) = d.get_mut(wifi).and_then(|e| e.line_mut()) {
        l.dashed = true;
    }
    d.adopt(&[sw_srv, app1, app2, db]);
    d.adopt(&[sw_off, ap, pc, printer]);
    d
}

/// A home: the internet through the router to a switch in the family network, with a desktop and a printer, and
/// a Wi-Fi access point in a separate guest network.
pub fn home_network() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Network, "");
    let internet = boxed(
        &mut d,
        "net_cloud",
        Rect::new(20.0, 185.0, 120.0, 70.0),
        tr!("templates.network.internet"),
    );
    let router = device(&mut d, "net_router", "router", "", 230.0, 200.0);
    zone(
        &mut d,
        tr!("templates.home_network.family"),
        "192.168.1.0/24",
        Rect::new(400.0, 0.0, 420.0, 230.0),
    );
    let switch = device(&mut d, "net_switch", "sw-home", "192.168.1.2", 430.0, 95.0);
    let desktop = device(
        &mut d,
        "net_workstation",
        "desktop",
        "192.168.1.10",
        650.0,
        36.0,
    );
    let printer = device(
        &mut d,
        "net_printer",
        "printer",
        "192.168.1.20",
        650.0,
        136.0,
    );
    zone(
        &mut d,
        tr!("templates.home_network.guests"),
        "192.168.50.0/24",
        Rect::new(400.0, 260.0, 420.0, 180.0),
    );
    let ap = device(&mut d, "net_ap", "ap-guest", "192.168.50.2", 430.0, 330.0);
    let laptop = device(
        &mut d,
        "net_workstation",
        "laptop",
        "192.168.50.20",
        650.0,
        330.0,
    );
    cable(&mut d, internet, router, "500 Mb", ("", "WAN"));
    for target in [switch, ap] {
        let line = cable(&mut d, router, target, "1 Gb", ("", ""));
        square(&mut d, line);
    }
    for target in [desktop, printer] {
        let line = cable(&mut d, switch, target, "", ("", ""));
        square(&mut d, line);
    }
    let wifi = cable(&mut d, ap, laptop, "Wi-Fi", ("", ""));
    if let Some(l) = d.get_mut(wifi).and_then(|e| e.line_mut()) {
        l.dashed = true;
    }
    d.adopt(&[switch, desktop, printer]);
    d.adopt(&[ap, laptop]);
    d
}

#[cfg(test)]
mod tests {
    use cardinal_core::network::{address_problem, AddressProblem};

    #[test]
    fn starter_devices_sit_in_their_subnets_until_an_address_moves_out() {
        let mut d = super::network();
        assert!(d.elements.iter().all(|e| address_problem(&d, e).is_none()));
        let db = d.elements.iter().find(|e| e.text == "db01").unwrap().id;
        let e = d.get_mut(db).unwrap();
        e.extra
            .insert(cardinal_core::extra::IP.into(), "10.0.20.9".into());
        let e = d.get(db).unwrap();
        assert_eq!(address_problem(&d, e), Some(AddressProblem::OutsideZone));
    }
}
