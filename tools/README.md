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
