# What this project stands on, and its licences

Ultimate Karaoke is [GPL-3.0](LICENSE), like the two projects it is made from. This list says what else is in it or is fetched
by it. **The GPL does not cover the AI models:** some of them may not be used to earn money.

## Code taken over

Ultimate Karaoke is a changed version of these two projects. The changes were made in 2026; git has each one with its date.

| From | By | What | Licence |
|---|---|---|---|
| [Ultrastar DJ](https://github.com/retotito/Ultrastar-DJ) | Reto Küpfer and contributors | Behaviour, rules and tests of the library, the game, microphones, playback, USDB, phones; ported from C# to Rust and TypeScript | GPL-3.0 |
| [Ultrastar Creator Tool](https://github.com/retotito/UltrastarCreatorTool) | Reto Küpfer and contributors | `creator/`: the song engine, with additions, and its documents; the note editor, ported to TypeScript | GPL-3.0 |

## AI models

None is in this repository. The app shows what a model is for, its size and its licence, and fetches it only after you agree.

| Model | For | Size | Licence |
|---|---|--:|---|
| [Demucs v4](https://github.com/facebookresearch/demucs) (htdemucs) | separates voice and music | 84 MB | MIT |
| [Whisper medium](https://huggingface.co/Systran/faster-whisper-medium) | hears the words when no lyrics are found | 1.5 GB | MIT |
| wav2vec2 base, English | times of the words Whisper hears | 378 MB | MIT |
| [Tune Studio aligner](https://huggingface.co/tuneperfect/tunestudio-aligner) | when each syllable is sung | 1.3 GB | **CC-BY-NC-4.0, non-commercial** |
| [FCPE](https://github.com/CNChTu/FCPE) ([ONNX by Tune Perfect](https://huggingface.co/tuneperfect/fcpe-onnx)) | the melody | 48 MB | MIT |
| [GAME](https://github.com/openvpi/GAME) | the sung notes | 362 MB | **CC-BY-NC-SA-4.0, non-commercial** |

Other languages and the better separation bring models of their own, some of them non-commercial too:
[the full list](creator/docs/architecture/ai-models.md).

## Fetched when needed

| What | When | Licence |
|---|---|---|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | the first song from YouTube | GPL-3.0-or-later (the built program) |
| [QuickJS-ng](https://github.com/quickjs-ng/quickjs) | with yt-dlp | MIT |
| [uv](https://github.com/astral-sh/uv) and a [Python 3.12](https://github.com/astral-sh/python-build-standalone) | `tools/setup.sh` | MIT or Apache-2.0; PSF |
| PyTorch, WhisperX, librosa, FastAPI, ONNX Runtime and the other packages in [the list](creator/backend/requirements-lock/linux-x86_64-py3.12.txt) | `tools/setup.sh` | their own; each comes with its licence |

## In the page

| What | Licence |
|---|---|
| [Inter](https://github.com/rsms/inter), the typeface | OFL-1.1 |
| [Material Symbols](https://github.com/google/material-design-icons), the icons | Apache-2.0 |
| [Figtree](https://github.com/erikdkennedy/figtree) and [Bricolage Grotesque](https://github.com/ateliertriay/bricolage), the typefaces on the phones ([licence](crates/uk-songbook/pages/fonts/OFL.txt)) | OFL-1.1 |
| [Lucide](https://github.com/lucide-icons/lucide), the icons on the phones | ISC; those from [Feather](https://github.com/feathericons/feather) MIT |
| [SolidJS](https://github.com/solidjs/solid) | MIT |

## In the program

Rust packages under MIT, Apache-2.0, ISC, BSD, Zlib, Unicode-3.0, CC0-1.0, BSL-1.0, CDLA-Permissive-2.0 and MPL-2.0, among
them [Tauri](https://github.com/tauri-apps/tauri): `Cargo.lock` in `crates/` and `apps/desktop/src-tauri/` names every one.

## From your system

[mpv](https://mpv.io) (libmpv), [PortAudio](https://www.portaudio.com), [ffmpeg](https://ffmpeg.org),
[WebKitGTK](https://webkitgtk.org) and GTK are used from your Linux and are not part of this repository.

## Songs

There are no songs here. Song files, recordings and lyrics belong to their authors; use what you have the right to use.
[USDB](https://usdb.animux.de) and [LRCLIB](https://lrclib.net) are services of others with rules of their own.

## Mac disk image

The app includes the native playback libraries, FFmpeg and PortAudio. See
`Contents/Resources/Licenses/Sources.txt` inside the app for upstream source locations and versions,
and the adjacent folders for Homebrew build recipes and notices. The [yt-dlp binary](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12)
is bundled unchanged. [Python 3.12](https://github.com/astral-sh/python-build-standalone) and the
[Mac packages](creator/backend/requirements-lock/macos-arm64-py3.12.txt) are included under
`Contents/Resources/python` with their distribution metadata.
