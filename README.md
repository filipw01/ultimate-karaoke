<p align="center"><img src="apps/desktop/src-tauri/icons/icon.svg" alt="A microphone leaning on a sofa" width="112"></p>

<h1 align="center">Ultimate Karaoke</h1>

<p align="center"><b>Karaoke for the couch: one TV, a few microphones, and everybody's phone.</b></p>

<p align="center">
  <img src="docs/pictures/singing.png" alt="Two singers on the TV: their notes above and below, the words between them" width="900">
</p>

Ultimate Karaoke joins two projects by **[Reto Küpfer](https://github.com/retotito)** in one app for the living room.
Both were the great inspiration for it, and both are its base:

- **[Ultrastar DJ](https://github.com/retotito/Ultrastar-DJ)**, the karaoke party with a DJ booth on a laptop
- **[Ultrastar Creator Tool](https://github.com/retotito/UltrastarCreatorTool)**, which makes UltraStar songs with the help of AI

For a DJ booth, see the two projects above.

> [!IMPORTANT]
> **This is early.** The full setup was tested on Linux (Bazzite, KDE Plasma, Wayland). The
> [Mac](#apple-silicon-mac), [Linux](#linux-appimage) and [Windows](#windows-x64) downloads are experimental.
> Five to eight singers were never tried with that many people, and phones as microphones only with one iPhone.

## Downloads

Choose one installer from [GitHub Releases](https://github.com/filipw01/ultimate-karaoke/releases).
No terminal is needed. The app uses the JSON files and Mac archive for automatic updates.

| Computer | Download | Status |
|---|---|---|
| [Apple Silicon Mac](#apple-silicon-mac) | [v0.1.0-macos.3 DMG](https://github.com/filipw01/ultimate-karaoke/releases/download/v0.1.0-macos.3/Ultimate-Karaoke-v0.1.0-macos.3-arm64.dmg) | Preview with guided microphone setup, macOS 27.2 or newer |
| [Windows x64](#windows-x64) | `Ultimate-Karaoke-x64-Setup.exe` | Installer verified on Windows Server 2025, first public build pending |
| [Linux x86_64](#linux-appimage) | `Ultimate-Karaoke-x86_64.AppImage` | AppImage verified on Ubuntu 24.04, first public build pending |

Already installed? Open **Settings → About → Check for updates**. Enable **Include preview releases**
to receive prereleases. Finish singing and save your work before updating.

## What it does

- **Sing UltraStar songs** with one to eight microphones, real ones or [phones](#a-phone-as-a-microphone): notes, words, points,
  duets, and the song's video behind them. In a duet for two or more, one voice's words are at the top of the screen and the
  other's at the bottom, each with its singers beside them. Before a long break or intro the TV counts
  down to the next words. After each song the TV shows places, points and how the song went.
- **Everybody's phone is a remote.** Scan the code on the TV, give a name, choose a song. No app and no account. A phone
  also starts and pauses, orders the queue, says who sings, sets the volumes and the settings, and rates the song.
- **Nobody has to sign in to sing.** Choose a song, pick up a microphone and sing a few notes: it starts.
- **Make a song that is missing** from a YouTube link or an audio file. The computer separates the voice, finds the words
  and the melody, and writes the notes. You correct them in the note editor.
- **[USDB](https://usdb.animux.de)**, the large collection of UltraStar song texts, with your own free account there.
- **Every evening is kept**: who sang what, the best scores, and how they change over time.
- In **English and Polish**.

| | |
|---|---|
| ![The start of the evening: a code to scan and the microphones](docs/pictures/start.png) | ![The songs, with tonight's queue beside them](docs/pictures/songs.png) |
| The start of the evening: scan the code, or just pick up a microphone | All your songs, and what is sung tonight |
| ![The Workshop: songs that are being made](docs/pictures/workshop.png) | <img src="docs/pictures/phone.png" alt="A phone: the songs, and below them the next one with who sings it, which microphone to take, and Start" height="230"> <img src="docs/pictures/phone-rating.png" alt="A phone after a song: the queue, stars for the song, and the next one to start" height="230"> |
| The Workshop makes new songs | A phone says which microphone is yours and starts the song; after it you give stars |
| ![Eight singers on the TV in a duet: one voice's words at the top, the other's at the bottom, four singers beside each](docs/pictures/eight.png) | ![The TV between songs: the big cover of the next song, and who takes which microphone](docs/pictures/next.png) |
| Eight can sing at once, here a duet: each voice has its own edge of the screen | Between songs: what is next, and who takes which microphone |

Every song and singer in these pictures is invented.

## Windows x64

1. Look for **Ultimate-Karaoke-x64-Setup.exe** in [GitHub Releases](https://github.com/filipw01/ultimate-karaoke/releases).
   If there is no Windows release yet, the installer is still in testing.
2. On a 64-bit Windows PC with the Microsoft Edge WebView2 Runtime, double-click Setup and follow the prompts.
   Setup installs for your account. Windows may show an unknown publisher warning because the installer
   has no Authenticode certificate. Only run a download you trust.
3. Start **Ultimate Karaoke** from the Start menu and follow [The first evening](#the-first-evening).

Setup includes the CPU Workshop, Python, FFmpeg, mpv, PortAudio and yt-dlp. Optional AI models
download separately when you choose to set up the Workshop.

To update, finish your session and save your work. Open **Settings → About → Check for updates**.
Choose **Review update → Update now**. The app verifies the signature, launches Setup and reopens
after installation. For a manual update, close the app and run the newer installer.
To uninstall, use **Settings → Apps → Installed apps**. Your settings and scores stay in
`%APPDATA%\UltimateKaraoke`, separate from the program.

## Apple Silicon Mac

1. Download the **arm64.dmg** file from [GitHub Releases](https://github.com/filipw01/ultimate-karaoke/releases).
   The [first Mac preview](https://github.com/filipw01/ultimate-karaoke/releases/tag/v0.1.0-macos.1)
   requires macOS 27.2 or newer.
2. Open the disk image, drag **Ultimate Karaoke** onto **Applications**, then eject the disk image.
3. Open the app from Applications. Allow microphone and local network access when you want to sing and connect phones.

The app includes the playback tools, Python and the workshop. Installation needs no Terminal, Homebrew
or separate downloads. Online features and optional AI model downloads still need internet access.
The app is locally signed without Apple notarization. macOS may block it on first launch.
Only for a copy you trust, look for **Open Anyway** under System Settings → Privacy & Security.

**Updating from the first preview** (`v0.1.0-macos.1`) requires one more manual installation.
Quit the app and replace it with a newer DMG build. If you used the earlier `.command` installer,
check for a second copy in your home folder's Applications folder.

**Starting with [the second preview](https://github.com/filipw01/ultimate-karaoke/releases/tag/v0.1.0-macos.2)**, the app checks GitHub at launch. Choose **Review update**
to read what changed, then **Update now** to download, verify and restart. Finish your session and
save your work first. You can also use **Settings → About → Check for updates**.

Builds after the second preview show download progress, size and estimated time remaining when
the server provides a total. **Cancel download** discards the partial download and keeps the
current app. You can retry from the same window. Once installation begins, let it finish.

Preview builds include previews by default. Turn off **Include preview releases** to wait for a
newer stable version. If the update fails, retry or install the latest compatible DMG manually.
The `.tar.gz` and `.json` downloads on GitHub are for the app.


The DMG no longer uses the old `~/Library/Application Support/Ultimate Karaoke Engine` environment.
To uninstall, move the app to the Trash. Keep `~/Library/Application Support/UltimateKaraoke`
for settings, scores and the library.

Tested on macOS 27.3 with silent navigation, a synthetic video frame and the engine health check.
Live microphones, speakers, phones, full-song video and AI model runs still need a Mac trial.
Intel Macs are unsupported. For source builds and releases see [Mac tools](tools/README.md#apple-silicon).

## Linux AppImage

For an **x86_64 PC** with Ubuntu 24.04 or a compatible desktop, look for
**Ultimate-Karaoke-x86_64.AppImage** in [GitHub Releases](https://github.com/filipw01/ultimate-karaoke/releases).
If there is no Linux release yet, use the [source build](#install-on-linux).

1. Save the AppImage in a folder you can write to, such as **Home → Applications**.
2. Right-click it, open **Properties** and enable **Executable as Program** or **Allow executing file as program**.
3. Double-click the file to start. Continue with [The first evening](#the-first-evening).

The file includes Python, the CPU Workshop, FFmpeg, mpv, PortAudio and yt-dlp. Your desktop supplies
GTK 3, WebKitGTK 4.1, graphics drivers and FUSE for mounting the image. Optional AI models download
when you choose to set up the Workshop. Leave the file in a writable folder for in-app updates.

## What you need

The build tools below are only for building from source on Linux.

**A computer** with Linux on x86_64. To sing, any PC of the last years should do. To make songs, plan for 16 GB of memory
and 10 GB of free disk space (5 GB for the app and its song engine, almost 4 GB for the AI models); a graphics card is not needed.

**Microphones**: one to eight, USB or a USB receiver, or [phones](#a-phone-as-a-microphone): no real one is needed. Two on one
receiver work when each has its own channel. The settings offer four real ones; when all four are set up, **Add a microphone**
brings the fifth to the eighth, one by one. A phone takes a place by itself.

**Wi-Fi** that the computer and the phones share.

**These programs**, from your distribution:

| | Fedora | Debian, Ubuntu (names not tried) |
|---|---|---|
| Plays, records, converts | `mpv-libs portaudio ffmpeg` | `libmpv2 libportaudio2 ffmpeg` |
| Builds the app | `gcc pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel` | `build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev` |
| Prepares Python | `python3` | `python3-venv` |

On Fedora, `ffmpeg` with all formats comes from [RPM Fusion](https://rpmfusion.org).

**Rust** from [rustup.rs](https://rustup.rs) (tested with 1.100) and **Node.js** 22.12 or newer from
[nodejs.org](https://nodejs.org) (tested with 26).

To sing songs that play from YouTube, as many from USDB do, install **yt-dlp** too: the app does not fetch it by itself for
that. You do not need Python 3.12: the setup brings its own, into this folder only.

## Install on Linux

1. Get the code:

   ```sh
   git clone https://github.com/filipw01/ultimate-karaoke.git
   cd ultimate-karaoke
   ```

2. Build it. The script first says what is missing, if anything. It never asks for your password.

   ```sh
   tools/setup.sh
   ```

   It fetches what it needs from the internet and builds the app: a few minutes on a fast computer with 16 cores, longer
   on others. Only want to sing songs you already have? `tools/setup.sh --no-engine` is much smaller.

3. Put it in your programs menu:

   ```sh
   tools/install-local.sh apps/desktop/src-tauri/target/release/ultimate-karaoke
   ```

   Then start **Ultimate Karaoke** from the menu. Keep the folder you cloned: the Python of the song engine stays there.
   To try the app without installing it, start `apps/desktop/src-tauri/target/release/ultimate-karaoke`.

## The first evening

1. **Songs.** Settings → **Songs and folders** → **Add folder**: a folder of UltraStar songs, each with its `.txt`, audio and
   perhaps a video. Your files stay where they are. No songs yet? This makes one of twenty seconds, with a computer's voice
   and no real words, to try everything:

   ```sh
   python3 apps/desktop/tools/song-check-song.py ~/karaoke-test/"Twenty seconds"
   ```

2. **Microphones.** Settings → **Microphones**: choose a device for each, and its channel if two share a receiver. Give it a
   name and a colour. Between songs, choose **Check microphones** here or on a joined phone under **Tonight → Settings →
   Microphones**. Sing a loud line and adjust the gain until the peaks land in the green zone. If the input clips even
   with the gain turned down, reduce the level on the receiver or move the mic farther away.
   Choose **Check timing**, hold the mic near the speakers and play five tones to measure the delay for scoring.
   **Skip for now** keeps the current delay. Review the result, then save or go on to the next microphone.
   Cancel discards changes for the current mic. A [phone](#a-phone-as-a-microphone) can be checked the same way.
3. **The TV.** Move the window to the TV and make it full screen with your desktop (in KDE: right-click the title bar →
   More Actions → Full Screen).
4. **Phones.** Scan the code on the TV with the phone's camera (a click on the code shows it large), or type the address. Give a name, choose a song, done.
5. **Sing.** The TV says who takes which microphone. The song starts when everyone was heard, or with Enter, or with
   **Start** on a phone.

Without a phone the keyboard does it all: Tab and the arrows move, Enter chooses, Esc goes back, and `?` shows every key.

## A phone as a microphone

With no real microphone, or beside them: up to eight together. Tried with one iPhone (Safari), where it worked;
**not yet on an Android phone, nor with several real phones at once**.

1. On the phone's page: **Tonight** → **People and microphones** → **This phone**, **Use it**. When you are to sing and no real
   microphone is left for you, the page offers **Use my phone** itself.
2. The browser warns that it does not know the page, and the page says beforehand what to tap. A browser gives a page the
   microphone only over HTTPS, and your computer made the certificate for that itself, so nobody vouches for it. The browser
   may warn again another day.
3. Tap **Turn on the microphone**, allow it, and sing something until it says **We hear you**.

Hold the lower edge before your mouth, a hand away. Keep the page open and the screen on; while you sing, its buttons are locked.
Your voice comes out of the speakers like any microphone's, a little later. Its volume is on the phone under **Sound** →
**Your voice in the speakers**, and in Settings → **Microphones** as MIX; at 0 you are still scored. Keep the phone away from the
speakers, or it may howl. The sound goes over your Wi-Fi to your computer, on port **4849**, which opens the
first time a phone asks for it.

## Make a song

1. Open **Workshop** → **Set up**. The app lists the AI models it needs, with size and licence, and downloads them only
   when you agree: **about 3.7 GB**, once. (Neither this download nor making a song was tried from a fresh copy yet;
   setting up, singing and installing were.)
2. Choose **Add songs**: a YouTube link or search, or audio files. From a phone: **Make a song**.
3. Wait. A song takes minutes, and longer on a slow computer. While somebody sings, the work pauses by itself.
4. Listen to the draft and correct it with **Open in editor**. If a step failed, **Fix** tries it again another way.

> [!NOTE]
> Two of the models, and so the songs you make with them, are for **non-commercial use only**. A private evening is fine. Use only
> music you have the right to use, and mind YouTube's terms.

## Where your data is

For Mac paths see [Apple Silicon Mac](#apple-silicon-mac). The following paths are for Linux.

| | |
|---|---|
| Your songs | where they were. New ones go to the folder you choose in Settings → Making songs |
| Settings, scores, song list, work of the Workshop, the certificate for phones | `~/.config/UltimateKaraoke` |
| AI models | the aligner, FCPE and GAME in `~/.config/UltimateKaraoke/creator/models`; Whisper, Demucs and the word models in `~/.cache/huggingface` and `~/.cache/torch` |
| The app | The AppImage where you saved it, or `~/.local/share/ultimate-karaoke` for a source installation |

There is no account and no server of ours. The app goes online for what you use (YouTube, USDB, lyrics, models). While it
runs it also checks at youtube.com that the internet is there, and at its start it asks GitHub for a newer yt-dlp.
Anyone on your Wi-Fi can open the phone page; Settings → **Phones** has a PIN for it. **Your USDB password is stored as plain
text** in the settings folder, so use one you use nowhere else.

## Update and remove on Linux

**AppImage**. Open **Settings → About → Check for updates**, then **Review update → Update now**.
Finish your session and save your work first. The app verifies the signature, replaces the AppImage
and restarts. Enable **Include preview releases** to receive previews. For a manual update, quit the app,
replace the file and enable execution again. To uninstall, delete the AppImage. Your library, settings
and scores stay in place.

**Source installation**. Update in the folder you cloned:

```sh
git pull
tools/setup.sh
tools/install-local.sh apps/desktop/src-tauri/target/release/ultimate-karaoke
```

The install before is kept: if the new one is worse, close it and start `~/.local/share/ultimate-karaoke.prev/launch`.

Remove the app; your data stays:

```sh
tools/install-local.sh --uninstall
```

Then delete the folder you cloned. To remove your scores and settings too, delete `~/.config/UltimateKaraoke`; three of the AI
models are in it and go too. The others are in `~/.cache/huggingface` and `~/.cache/torch`, which other programs may use as well.

## Problems and answers

| Problem | Answer |
|---|---|
| The phone does not open the page | Is it on the same Wi-Fi, not a guest network and not mobile data? A firewall may block port 4747. Fedora: `sudo firewall-cmd --add-port=4747/tcp` (add `--permanent` to keep it). Another program may use the port: close it first |
| The points are too low although the singing is right | Calibrate the microphone again, with the speakers you sing with. Every speaker has its own delay, Bluetooth the longest |
| A phone as a microphone: no page after the warning, or the TV does not hear it | A firewall may block port 4849. Fedora: `sudo firewall-cmd --add-port=4849/tcp` (add `--permanent` to keep it). Keep the page open and allow the microphone. If the warning offers no way on, try another browser |
| A microphone is not heard | Settings → Microphones: does its bar move? If not, choose the device again, or the other channel |
| A YouTube song does not play or download | To play it, yt-dlp must be installed (start the app again after that). YouTube changes often: Settings → YouTube and USDB, look for a new yt-dlp. If YouTube refuses for a while, the app waits and asks again by itself |
| "Song engine" says it failed | Run `tools/setup.sh` again. If you moved the cloned folder, delete `.venv` in it first, then set up and install again |
| The computer gets slow while a song is made | Making songs needs several GB of memory. Close other programs, or pause the Workshop |
| Something else | Settings → **Log and problems** has the logs. Look through them before you share them: they can name your songs and folders |

## For developers

[Release automation](tools/README.md#release-all-platforms) builds, tests and signs all three
downloads from a single version tag. A normal merge to `main` does not publish an update.

| Folder | Contents |
|---|---|
| `apps/desktop/` | The app: Tauri 2 around a SolidJS 2 page ([README](apps/desktop/README.md)) |
| `crates/` | The Rust core: library, game, microphones, playback, phones |
| `packages/` | The TypeScript packages of the page |
| `creator/` | The song engine, in Python ([README](creator/README.md)) |
| `docs/` | The [plan](docs/plan.md), decisions, and the [drawings and rules of the interface](docs/ui/README.md) |
| `tools/` | Setup, install, and guards for heavy jobs and for sound in tests ([README](tools/README.md)) |
| `fixtures/`, `spikes/` | Shared test data; experiments, such as the [first one with phones as microphones](spikes/phone-mic/RESULT.md) |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to report a problem or change something |

## Licence

[GPL-3.0](LICENSE), like both source projects. Ultimate Karaoke is a changed version of
[Ultrastar DJ](https://github.com/retotito/Ultrastar-DJ) and
[Ultrastar Creator Tool](https://github.com/retotito/UltrastarCreatorTool), both under the GPL-3.0, changed since 2026. The AI models have licences of their own, two of them non-commercial.
[THIRD-PARTY.md](THIRD-PARTY.md) lists everything this stands on.

## Thanks

This app would not exist without **[Reto Küpfer](https://github.com/retotito)** and everyone who helped on his projects.

- From **[Ultrastar DJ](https://github.com/retotito/Ultrastar-DJ)** come the library, the game and its points, the microphones
  and their calibration, the queue, the phones by QR code, USDB and the singing sessions. They were ported here together with
  their tests.
- From **[Ultrastar Creator Tool](https://github.com/retotito/UltrastarCreatorTool)** come the whole song engine, added to
  here but not rewritten, and the note editor.

New here is the couch: no DJ and no second screen, the phones as remotes for everything, and both halves in one window.

Thanks also to [Tune Perfect](https://huggingface.co/tuneperfect) for the aligner, to [openvpi](https://github.com/openvpi) for GAME,
to the people of [USDB](https://usdb.animux.de) and [LRCLIB](https://lrclib.net), and to everyone behind
[UltraStar Deluxe](https://usdx.eu), with which all of this began.
