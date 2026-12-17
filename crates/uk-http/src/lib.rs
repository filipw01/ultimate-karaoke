//! HTTPS for every crate that speaks to a server. `reqwest` panics when no TLS provider was chosen, and no feature of it
//! chooses `ring`, so clients come from [`client`] and only this crate depends on `reqwest`. `crates/README.md` has the
//! rule and what enforces it.

pub use reqwest;

/// A new client's settings. Use this instead of `reqwest::Client::builder()`, `reqwest::Client::new()` or `reqwest::get`.
pub fn client() -> reqwest::ClientBuilder {
    // `ring` lacks post-quantum algorithms, hence "deprecated"; the provider that has them needs cmake to build.
    // An error only says that one was chosen already.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    #[expect(clippy::disallowed_methods)] // the one place
    reqwest::Client::builder()
}
