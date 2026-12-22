use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use crate::casing::parse_digits;

/// One IPv4 address of this computer, with what kind of network it is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAddress {
    pub ip: String,
    /// How many bits of the address name its network.
    pub prefix_len: u8,
    pub is_wireless: bool,
    pub is_ethernet: bool,
}

/// The address that goes into the beamer's QR code: the one guests' phones can reach. A computer has several (Wi-Fi,
/// Ethernet, VPN, virtual bridges); phones are on the Wi-Fi, so a home / party network address on Wi-Fi wins.
/// With a cable in the same network, the cable: phones reach both, and the computer's own Wi-Fi is the slower way.
pub fn best_address(addresses: &[LocalAddress]) -> Option<&str> {
    addresses
        .iter()
        .filter(|a| !a.is_wireless || !addresses.iter().any(|cable| cable.is_ethernet && is_same_network(a, cable)))
        .filter_map(|a| Some((rank(a)?, &a.ip)))
        .min_by_key(|&(rank, ip)| (Reverse(rank), ip))
        .map(|(_, ip)| ip.as_str())
}

/// Higher is better; `None` = never (self-assigned, carrier-grade NAT / Tailscale, public).
fn rank(address: &LocalAddress) -> Option<i32> {
    let range = match octets(&address.ip)? {
        // Home routers, phone hotspots.
        [192, 168, ..] => 3,
        [10, ..] => 2,
        [172, 16..=31, ..] => 1,
        _ => return None,
    };
    // Virtual bridges and VPNs come last.
    let kind = match (address.is_wireless, address.is_ethernet) {
        (true, _) => 20,
        (false, true) => 10,
        (false, false) => 0,
    };
    Some(kind + range)
}

fn is_same_network(a: &LocalAddress, b: &LocalAddress) -> bool {
    a.prefix_len == b.prefix_len && network(a).is_some_and(|of_a| network(b) == Some(of_a))
}

/// The address without the part that names the computer.
fn network(address: &LocalAddress) -> Option<u32> {
    let ip = octets(&address.ip)?.iter().fold(0, |ip, &octet| ip << 8 | octet.unsigned_abs());
    let host_bits = 32_u32.checked_sub(address.prefix_len.into())?;
    ip.checked_shr(host_bits)
}

fn octets(ip: &str) -> Option<[i32; 4]> {
    let octets: Vec<i32> = ip.split('.').map(|part| parse_digits(part).filter(|&o| o <= 255)).collect::<Option<_>>()?;
    octets.try_into().ok()
}
