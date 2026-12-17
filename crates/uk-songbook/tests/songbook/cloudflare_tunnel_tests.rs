use uk_songbook::find_url;

#[test]
fn find_url_only_the_announced_address() {
    let lamp = "https://tired-camel-river-lamp.trycloudflare.com";
    let announced = format!("2026-10-07T11:43:20Z INF |  {lamp}                                   |");
    let cases = [
        (announced.as_str(), Some(lamp)),
        ("INF Requesting new quick Tunnel on trycloudflare.com...", None),
        ("INF +--------------------------------------------------------------------------------------------+", None),
        (r#"ERR failed to request quick Tunnel: Post "https://api.trycloudflare.com/tunnel": dial tcp"#, None),
        // Not from C#:
        ("", None),
        ("https://", None),
        ("see https://developers.cloudflare.com and HTTPS://A-1.TryCloudflare.com/x", Some("HTTPS://A-1.TryCloudflare.com")),
    ];
    for (line, url) in cases {
        assert_eq!(url, find_url(line), "{line}");
    }
}
