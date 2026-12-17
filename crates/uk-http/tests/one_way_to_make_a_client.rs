use std::fs;
use std::path::Path;

/// Without a provider this panics while the client is built.
#[tokio::test]
async fn a_client_can_open_tls_connections() {
    let client = uk_http::client().no_proxy().build().unwrap();

    // Nothing listens there: the answer is an error, not a panic
    assert!(client.get("https://127.0.0.1:9/").send().await.is_err());
}

#[test]
fn no_other_crate_depends_on_reqwest_or_chooses_a_tls_provider() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for entry in fs::read_dir(crates).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let Ok(manifest) = fs::read_to_string(crates.join(&name).join("Cargo.toml")) else { continue };
        let depends_on = |dependency: &str| manifest.lines().any(|line| line.starts_with(&format!("{dependency} =")));

        assert!(name == "uk-http" || !depends_on("reqwest"), "{name}: use uk_http::client()");
        // uk-media reads YouTube with ureq and hands it `ring` by name
        assert!(["uk-http", "uk-media"].contains(&name.as_str()) || !depends_on("rustls"), "{name}: use uk_http::client()");
    }
}
