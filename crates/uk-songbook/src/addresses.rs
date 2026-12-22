use netdev::interface::types::InterfaceType;
use uk_core::songbook::LocalAddress;

/// This computer's IPv4 addresses in the networks it is connected to. [`best_address`](uk_core::songbook::best_address)
/// picks the one for the QR code.
pub fn local_addresses() -> Vec<LocalAddress> {
    let mut addresses = Vec::new();
    for network in netdev::get_interfaces() {
        let is_tunnel = network.is_tun() || network.if_type == InterfaceType::Tunnel;
        if !network.is_up() || !network.is_oper_up() || network.is_loopback() || is_tunnel {
            continue;
        }

        let is_wireless = network.if_type == InterfaceType::Wireless80211;
        // Linux calls the bridges of virtual machines and containers Ethernet too.
        let is_cable = matches!(network.if_type, InterfaceType::Ethernet | InterfaceType::GigabitEthernet);
        let is_ethernet = is_cable && network.is_physical();
        addresses.extend(network.ipv4.iter().map(|net| LocalAddress {
            ip: net.addr().to_string(),
            prefix_len: net.prefix_len(),
            is_wireless,
            is_ethernet,
        }));
    }

    addresses
}
