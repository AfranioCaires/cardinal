use crate::extra::{CIDR, IP};
use crate::model::*;

/// The IPv4 address written as four dotted numbers in `text`.
pub fn parse_ip(text: &str) -> Option<u32> {
    let parts: Vec<u8> = text
        .trim()
        .split('.')
        .map(|p| p.parse::<u8>().ok())
        .collect::<Option<_>>()?;
    let [first, second, third, fourth] = parts.as_slice() else {
        return None;
    };
    Some(u32::from_be_bytes([*first, *second, *third, *fourth]))
}

/// The network address and prefix length of the IPv4 block `text`, such as `10.0.20.0/24`.
pub fn parse_cidr(text: &str) -> Option<(u32, u8)> {
    let (ip, len) = text.trim().split_once('/')?;
    let len: u8 = len.trim().parse().ok().filter(|l| *l <= 32)?;
    Some((parse_ip(ip)?, len))
}

/// Whether address `ip` falls inside the block `net`/`len`.
pub fn in_block(ip: u32, (net, len): (u32, u8)) -> bool {
    let mask = u32::MAX.checked_shl(32 - len as u32).unwrap_or(0);
    ip & mask == net & mask
}

/// What is wrong with the address of network device `element` in `diagram`: unreadable, or outside the subnet of the
/// zone that holds it. `None` when there is no address or it is fine.
pub fn address_problem(diagram: &Diagram, element: &Element) -> Option<AddressProblem> {
    let ip = element
        .extra
        .get(IP)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())?;
    let Some(ip) = parse_ip(ip) else {
        return Some(AddressProblem::Unreadable);
    };
    let block = diagram
        .owner_path(element.id)
        .into_iter()
        .skip(1)
        .filter_map(|z| diagram.get(z))
        .find_map(|z| z.extra.get(CIDR).and_then(|c| parse_cidr(c)))?;
    (!in_block(ip, block)).then_some(AddressProblem::OutsideZone)
}

/// A problem with the address of a network device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressProblem {
    /// Not four dotted numbers from 0 to 255.
    Unreadable,
    /// Outside the subnet of the zone the device sits in.
    OutsideZone,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_against_their_block() {
        let block = parse_cidr("10.0.20.0/24").unwrap();
        assert!(in_block(parse_ip("10.0.20.11").unwrap(), block));
        assert!(!in_block(parse_ip("10.0.21.1").unwrap(), block));
        assert!(in_block(
            parse_ip("8.8.8.8").unwrap(),
            parse_cidr("0.0.0.0/0").unwrap()
        ));
        assert!(parse_ip("10.0.300.1").is_none());
        assert!(parse_ip("10.0.1").is_none());
        assert!(parse_cidr("10.0.0.0/33").is_none());
    }
}
