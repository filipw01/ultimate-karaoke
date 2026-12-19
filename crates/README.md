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

## Is the last commit whole?

Everybody works in one checkout, so a test run there also sees what others have not committed. `check-head.sh` exports HEAD
into `local/head/tree` and builds and tests all of it there: the crates, the packages (types and tests), the app's page, the
app, the engine's unit tests, the Creator's page and, last and alone, the load tests (`#[ignore]`d tests that measure
shares of the machine, such as `uk-engine`'s `background_gives_way_and_comes_back`). Each step goes through `tools/heavy.sh` by itself, with a
memory limit of its own, so the script needs none around it: start it outside the command sandbox, in the background. It tells
the most memory each step had. Exit code 75 is "no room for this step" and says nothing about HEAD.
Cargo runs with `--locked`: a forgotten `Cargo.lock` fails.

## Windows and macOS

`check-platforms.sh` runs `cargo check --all-targets` for `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` on
Linux, also through `tools/heavy.sh` by itself. It says whether the Rust code compiles there. **Nothing is linked or run.** On 2026-12-17:

| Crate | Without a C compiler for the target | With a fake one |
|---|---|---|
| `uk-core`, `uk-engine`, `uk-audio` | Passes | Passes |
| `uk-video-layer` | The library passes; it has no layer for these systems yet | The same |
| `uk-http`, `uk-media` | Stops at `ring` (C and assembly) | Passes |
| `uk-store` | Stops at the bundled SQLite (C) | Passes |
| `uk-usdb`, `uk-songbook`, `uk-app` | Stops at both | Passes |
| The app, `apps/desktop/src-tauri`, macOS | Stops at `ring` and SQLite | Passes |
| The app, Windows | The same, then at the resource compiler (`llvm-rc`: icon and version) | Passes; the icon has to be there |

Tauri's own libraries for both systems (WebView2, WebKit, AppKit) are plain Rust declarations, so checking needs nothing
from Windows or macOS. Linking does: the Windows SDK or Xcode.

The fake compiler writes empty object files, so the C code itself is unchecked, and so is the linking. Only a build on
the system itself shows those. The libraries loaded at run time (libmpv, PortAudio) are not part of a build at all:
whether they are found shows only when the app runs.

Code behind `#[cfg(windows)]` or `#[cfg(target_os = "macos")]` is compiled by nobody here otherwise. Run the script
after touching such code.
