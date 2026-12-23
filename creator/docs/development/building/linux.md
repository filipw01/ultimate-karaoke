# Linux Build & Run

> **Status:** Current · **Last updated:** 2026-12-08

Use browser mode to run the built editor and backend together on Linux. The backend serves the editor and API
at the same loopback address, and the browser handles audio playback. The Linux Tauri release is still disabled
pending a packaged-app check. See the [Linux backlog](../../plans/backlog.md).

## Tauri development and audio playback

WebKitGTK uses GStreamer to play audio. For HTTP media, it may spool audio into `/var/tmp`. If the Tauri dev
process runs inside a restricted agent/container sandbox where `/var/tmp` is read-only, playback fails with
`NotSupportedError` / media error 4 even though the audio URL and decoder are valid. Changing `TMPDIR` does not
redirect WebKit's media cache. Launch development from a normal desktop shell with writable `/var/tmp`:

```bash
cd frontend && npm run tauri dev
```

If an agent or container sandbox launches the app, grant that process access to `/var/tmp`. A normal unsandboxed
Linux build and install should already have this access; this playback failure was specific to the restricted
development launch.

## Build and run from source

Install Python 3.12, Node.js (the release workflow uses 22), FFmpeg with ffprobe, and a browser. In this example,
run the commands from the repository root:

```bash
python3.12 -m venv .venv
.venv/bin/python -m pip install -r backend/requirements.txt
npm --prefix frontend ci
npm --prefix frontend run build
.venv/bin/python backend/main.py --browser
```

Open [the local editor](http://127.0.0.1:8001/) and keep the backend running while you use it.
Stop it with Ctrl+C. Stop any previous backend first if port 8001 is in use.

Choose **Continue without models** to open and edit an existing chart or work with audio and lyrics you supply.
In browser mode, type the absolute path to your songs folder in Settings or Song Library.

## Enable AI features

Install the CPU AI packages into the same environment:

```bash
.venv/bin/python -m pip install --index-url https://download.pytorch.org/whl/cpu torch==2.8.0 torchaudio==2.8.0 torchvision==0.23.0
.venv/bin/python -m pip install -r backend/requirements-ai.txt onnxruntime==1.24.4 whisperx==3.8.5 faster-whisper==1.2.1
```

Restart and select **Download Models** on the setup screen. See [AI models](../../architecture/ai-models.md)
for the models and their licenses.

## Build a standalone local backend

With the AI packages and frontend build from above, create a PyInstaller bundle:

```bash
.venv/bin/pyinstaller backend/backend.spec --distpath dist-backend --noconfirm --clean
mkdir -p dist-backend/frontend
cp -a frontend/dist/. dist-backend/frontend/
./dist-backend/backend/backend --browser
```

Keep the `backend` and `frontend` folders together. Open the same local URL as for the source build.
`backend.spec` takes no library from the system it is built on (it lists them as "left to the system"), so the glibc a
package needs is that of the Python wheels, 2.28 with the versions above, and not the build system's. That is worked out
from the files, not tried on an old system. From the system it uses glibc, `libstdc++`, `libgcc_s` and `libz`.

It bundles the first `ffmpeg` on the `PATH`: put a static one there, such as the one in the `imageio-ffmpeg` wheel. An
`ffprobe` is only bundled from the same folder. Without one the engine uses the system's. The release workflow's ffmpeg
has none. The
[release workflow](../../../.github/workflows/release.yml) has separate, disabled Tauri steps for a Debian installer.

## Data and logs

Browser mode and the packaged Linux backend store sessions and downloads under
`$XDG_DATA_HOME/ultimate-karaoke-engine`, defaulting to `~/.local/share/ultimate-karaoke-engine`.
Backend logs are printed in the terminal.
