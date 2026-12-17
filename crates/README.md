# Crates

One Cargo workspace; every folder named `uk-*` is a member. What each crate is for is in its `Cargo.toml`
(`description`) and `src/lib.rs`; what it took from Ultrastar DJ is in its `PORTING.md`.

Dependencies between them: `uk-core` and `uk-http` depend on none of ours. The others depend on `uk-core`, and on
`uk-http` when they speak to a server; `uk-usdb` and `uk-songbook` also on `uk-store`. `uk-app` may depend on all.

## HTTPS clients

**`uk_http::client()` is the only way to make one.** TLS is rustls with `ring` (a C compiler is enough; the
alternative, `aws-lc-rs`, needs cmake). `reqwest` has no feature that chooses `ring`, and panics when a client is
built before somebody chose a provider. It also panics in crates that only use `http://`, because Cargo builds one
`reqwest` with the features of all crates together. So only `uk-http` depends on `reqwest` and `rustls`, and others
write `use uk_http::reqwest;`.

Two things enforce it: a test in `uk-http` reads every crate's manifest, and `clippy.toml` refuses
`reqwest::Client::new`, `reqwest::Client::builder` and `reqwest::get`.

Two exceptions, both with `ureq`, which has no async runtime: `uk-media` reads YouTube's streams and hands `ring` to
its client by name; `uk-engine` only speaks plain HTTP to the engine on this computer.

For the same reason a client may unpack gzip although its own crate did not ask for it: say `.no_gzip()` when you
need the bytes as they were sent.
