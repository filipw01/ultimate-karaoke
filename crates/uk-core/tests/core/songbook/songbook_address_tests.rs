use uk_core::songbook::{LocalAddress, best_address};

/// (address, wireless, ethernet)
fn best(addresses: &[(&str, bool, bool)]) -> Option<String> {
    let addresses: Vec<LocalAddress> = addresses
        .iter()
        .map(|&(ip, is_wireless, is_ethernet)| LocalAddress { ip: ip.to_owned(), is_wireless, is_ethernet })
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
