use uk_core::songbook::{LocalAddress, best_address};

/// (address, wireless, ethernet)
fn best(addresses: &[(&str, bool, bool)]) -> Option<String> {
    best_with_prefix(24, addresses)
}

fn best_with_prefix(prefix_len: u8, addresses: &[(&str, bool, bool)]) -> Option<String> {
    let addresses: Vec<LocalAddress> = addresses
        .iter()
        .map(|&(ip, is_wireless, is_ethernet)| LocalAddress { ip: ip.to_owned(), prefix_len, is_wireless, is_ethernet })
        .collect();
    best_address(&addresses).map(str::to_owned)
}

#[test]
fn wifi_home_network_wins() {
    let parallels_bridge = ("10.211.55.2", false, false);
    let wifi = ("192.168.1.23", true, false);
    let ethernet = ("192.168.2.5", false, true);

    assert_eq!(Some("192.168.1.23"), best(&[parallels_bridge, wifi, ethernet]).as_deref());
}

#[test]
fn never_link_local_or_tailscale() {
    assert_eq!(None, best(&[("169.254.10.1", true, false), ("100.101.3.4", false, false)]));
}

#[test]
fn ethernet_when_there_is_no_wifi() {
    assert_eq!(Some("10.0.0.7"), best(&[("10.0.0.7", false, true), ("172.20.0.1", false, false)]).as_deref());
}

#[test]
fn garbage_is_ignored() {
    assert_eq!(None, best(&[("fe80::1", true, false), ("300.1.1.1", true, false)]));
}

/// Not from C#, like those below.
#[test]
fn a_cable_in_the_same_network_wins_over_wifi() {
    let (wifi, cable) = (("192.168.88.46", true, false), ("192.168.88.44", false, true));

    assert_eq!(Some("192.168.88.44"), best(&[wifi, cable]).as_deref());
    assert_eq!(Some("192.168.88.44"), best(&[cable, wifi]).as_deref());
}

#[test]
fn how_far_a_network_reaches_is_in_its_prefix() {
    let addresses = [("192.168.1.23", true, false), ("192.168.2.5", false, true)];

    assert_eq!(Some("192.168.2.5"), best_with_prefix(16, &addresses).as_deref());
    for prefix_len in [24, 0, 33] {
        assert_eq!(Some("192.168.1.23"), best_with_prefix(prefix_len, &addresses).as_deref(), "{prefix_len}");
    }
}

#[test]
fn a_cable_elsewhere_or_a_virtual_bridge_leaves_wifi_first() {
    let wifi = ("192.168.1.23", true, false);

    assert_eq!(Some("192.168.1.23"), best(&[wifi, ("192.168.1.1", false, false)]).as_deref());
    // The cable replaces only the Wi-Fi of its own network.
    let others = [("10.0.0.8", true, false), ("10.0.0.7", false, true)];
    assert_eq!(Some("192.168.1.23"), best(&[wifi, others[0], others[1]]).as_deref());
}
