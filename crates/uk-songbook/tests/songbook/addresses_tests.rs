//! Not from C#. What comes out depends on the computer.

use std::net::Ipv4Addr;

use uk_songbook::local_addresses;

#[test]
fn local_addresses_are_those_others_can_use() {
    for address in local_addresses() {
        let ip: Ipv4Addr = address.ip.parse().unwrap();
        assert!(!ip.is_loopback(), "{ip}");
        assert!(!(address.is_wireless && address.is_ethernet), "{address:?}");
    }
}
