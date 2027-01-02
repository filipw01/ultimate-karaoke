# Tools for every workstream

- `heavy.sh <command>`: one heavy job at a time, inside a memory limit. AGENTS.md says when.
- `own-sound.sh <command>`: the command plays and records on a sound server of its own.
- `install-local.sh [<binary>] [--data-from <folder>] [--prefix <home>] [--uninstall]`: installs the app for this user on
  this Linux machine (`~/.local/share/ultimate-karaoke`, a menu launcher, `~/.local/bin/ultimate-karaoke`); the engine's
  Python stays in this checkout. `--help` says the rest.

## own-sound.sh

The owner's sound server is not for tests. A silent output made there (`pactl load-module module-null-sink`) is the system's
default as soon as the real ones are gone, for example while the screen is off and its HDMI sound with it: then the owner's
programs play into it, the test's microphone hears them, and the owner's programs are moved back and forth by every output that
the test makes and removes. And WirePlumber moves a stream that plays on the default output, a test's or the owner's, to the
next default when it changes.

So every check that plays or records sound runs inside `own-sound.sh`:

```sh
tools/heavy.sh tools/own-sound.sh cargo test -p uk-media --test media -- recorded_ --ignored --test-threads=1
apps/desktop/tools/song-check.sh <program> <work folder>     # starts it by itself
```

**What it starts:** `pipewire`, `wireplumber --profile=policy` (linking and defaults; no ALSA, Bluetooth or camera devices)
and `pipewire-pulse`, with a runtime, state and configuration folder of their own under `$TMPDIR`, and no D-Bus session. Its
only output at the start is the silent `auto_null`. The owner's speakers, microphones and settings are not seen and not
changed.

**For the command:** `PIPEWIRE_RUNTIME_DIR` and `PULSE_SERVER` name the private server; `pactl`, `parec`, `pw-link`, mpv and
PortAudio (through ALSA's `pipewire` plugin) follow them. `UK_OWN_SOUND` is set; a test that makes outputs refuses to run
without it. Inside already, the script only runs the command.

**How it ends:** with the command, also when the command fails or the script is interrupted; the servers get `--pdeathsig`,
so they end even when the script is killed (`kill -9`: then only its folder `$TMPDIR/uk-sound.*` is left). The folder is
removed; `OWN_SOUND_LOGS=<folder>` keeps the servers' logs.

A test that needs a real output says so in its name (`…_on_the_real_output`), is `#[ignore]`d and is never run by a script.

## Release all platforms

Use [Release all platforms](../.github/workflows/release.yml) for a shared release.
After the workflow is merged, push a **new annotated tag** on a reviewed commit from `main`.
The base version must match `apps/desktop/src-tauri/tauri.conf.json`, its Cargo package
and `tools/mac/Info.plist`. For version 0.1.0, use `v0.1.0-preview.1` or `v0.1.0-rc.1`
for a prerelease, or `v0.1.0` for a stable release. Increase the final number for each preview.
The shared preview sequence sorts after `v0.1.0-macos.3`.

For example, after checking the commit and choosing a fresh tag, replace the message with
short release notes. The app displays the tag message above the installation instructions.

```sh
git fetch origin main
git tag -a v0.1.0-preview.1 origin/main -m "Set microphone levels and check timing from the TV or a phone."
git push origin refs/tags/v0.1.0-preview.1
```

**Pushing the tag authorizes publication.** The three native builds run in parallel.
Each uses the repository secret `MAC_UPDATER_PRIVATE_KEY` for update signatures.
The publishing job checks the tag still points to the built commit, validates the three
manifests, uploads a draft and compares all seven SHA-256 digests before making it public.
A failed build blocks publication. If an upload failed, inspect the draft and remove only
the incomplete draft before rerunning the failed job. Never move a published tag.

The platform-specific workflows below remain available for individual releases.
Use distinct platform tags for those manual runs. Pull requests use disposable keys on
Windows and Linux and skip Mac release signing. They cannot publish through these workflows.

## Apple Silicon

`mac/build.sh` builds the [Mac installer](../README.md#apple-silicon-mac). On macOS, `heavy.sh` uses a file
lock and samples the process group's resident memory once per second. It can miss short spikes and children
that create their own group. Nested jobs share the outer budget. The PipeWire isolation in `own-sound.sh`
requires Linux. Keep Mac tests silent.

For a local build, install Xcode Command Line Tools, Rust, Node.js 22.12 or later and Homebrew.
Only builders need these tools. Run from the checkout root.

```sh
brew install uv mpv portaudio ffmpeg ffmpeg@7 sdl3
tools/setup.sh --check
tools/setup.sh
tools/mac/verify.sh local/Ultimate-Karaoke-v0.1.0-dev.g<commit>-arm64.dmg
tools/heavy.sh clang -fobjc-arc -framework AppKit -framework QuartzCore -framework WebKit \
  tools/mac/video-check.m -o local/video-check
tools/heavy.sh local/video-check
```

The last check uses one synthetic pixel to verify the view order, coordinate conversion, colour, frame
ownership and cleanup. Full-screen playback still needs a manual check.

The verifier mounts the DMG read-only, copies the app, ejects the image and checks the signature,
bundled tools, isolated engine and silent UI with a temporary home. The highest deployment target among
the native playback libraries sets the minimum macOS version. Check it before announcing a release.

Without a release tag the image holds **Ultimate Karaoke Dev**: an app of its own that installs beside the release.
Its name is in the Dock, and with its version in the window's title, on the start screen and in About. It does not
look for updates. Both apps use the same settings and songs, so only one of them runs at a time: opening the second
shows the first.

### Publishing Mac updates

For a Mac-only release, use **Actions → Mac release → Run workflow** on main.
Enter a fresh tag matching the version in `tools/mac/Info.plist`, such as `v0.1.0-macos.2`, and
short release notes for the app. A suffix marks a prerelease. An existing tag stops publication.

Before the first signed release, put the base64 encoding of the entire Minisign `.pub` file
in `plugins.updater.pubkey` in `apps/desktop/src-tauri/tauri.conf.json` and commit the public key.
An empty value disables the updater. The workflow needs the raw Ed25519 Minisign secret key
in the GitHub Actions secret `MAC_UPDATER_PRIVATE_KEY`.
Keep an offline backup outside the checkout. Losing the private key requires another
manual DMG installation for existing users.
Only run signing on reviewed code. Update signing is separate from Apple notarization.

For a local release, build and verify the DMG from a clean commit. Install Minisign and set
`UK_SIGNING_KEY_FILE` to the matching private key path outside the checkout. Run:

```sh
tools/mac/sign.sh v0.1.0-macos.2
tools/heavy.sh cargo test --release --locked --features tauri/custom-protocol \
  --manifest-path apps/desktop/src-tauri/Cargo.toml -- --ignored signed_package_replaces_only_the_test_bundle
```

The signer checks the embedded tag and commit, then signs the app archive with the version in
the trusted comment. The test rejects tampering and installs into a disposable bundle. Publish
the DMG, `Ultimate-Karaoke-arm64.app.tar.gz` and `macos-arm64.json` together under that tag.
The app skips incomplete releases and builds requiring a newer macOS.

## Linux AppImage

Build on Ubuntu 24.04 x86_64 with the Linux source prerequisites, uv, jq, curl and squashfs-tools.
The verification step also uses Xvfb, xauth, D-Bus, PipeWire, WirePlumber and pactl.
See [the workflow](../.github/workflows/build-linux.yml) for the package list. Use a clean commit
because the Workshop comes from Git and the desktop is built from the working tree.

```sh
tools/linux/build.sh v0.1.0-linux.1
tools/linux/verify.sh v0.1.0-linux.1
```

The output is `local/Ultimate-Karaoke-x86_64.AppImage`. Verification extracts it, checks the
media tools and the engine in a temporary home, then starts the AppImage under Xvfb with isolated
sound and data. It checks the version shown to the UI. This does not test FUSE or physical devices.

Pull requests use a disposable Minisign key for the replacement test. Only the test process
accepts this temporary public key. The AppImage always uses the public key in the desktop config.

For a release, run **Linux AppImage** on reviewed `main` with a new tag matching the app version
and release notes. The workflow uses the existing updater key (`MAC_UPDATER_PRIVATE_KEY`),
tests signature and version rejection and replacement, and creates a draft for review.
Publish the AppImage and `linux-x86_64.json` together. The updater skips releases missing either file.

## Windows x64

The [Windows installer workflow](../.github/workflows/build-windows.yml) builds on a Windows 2025
runner with Visual Studio C++ tools, Rust, Node, uv, 7-Zip and Inno Setup 6.
The CPU package versions are pinned in `creator/backend/requirements-lock/win32-x86_64-py3.12.txt`.
The Workshop source comes from the current commit. Setup installs per user under
`%LOCALAPPDATA%\Programs\Ultimate Karaoke` by default.

Pull requests use a disposable signing key. The checks install into a fresh temporary folder,
load the native libraries, start the engine on a private port, exercise the UI and both video
layers, reinstall over a previous version marker, uninstall and check that settings remain.
The updater test verifies the signature and rejects changed bytes and mismatched versions.
Setup runs separately because the production updater exits after handing off to Windows.

For a release, run **Windows installer** from reviewed `main` with a new tag such as
`v0.1.0-windows.1` and release notes. The workflow signs the verified installer using the shared
`MAC_UPDATER_PRIVATE_KEY` secret and prepares a draft with `Ultimate-Karaoke-x64-Setup.exe`
and `windows-x86_64.json`. Publish both together. Update signing is separate from Authenticode.
