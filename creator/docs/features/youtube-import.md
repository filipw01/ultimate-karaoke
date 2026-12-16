# YouTube Import (Step 1)

> **Status:** Current · **Last updated:** 2026-12-10

Open **Search YouTube** in Step 1's **Full Mix** card and enter an artist or song title. Results show the video
title, channel and duration when available. Choose **Download** beside the recording you want, or paste a link
directly into the card. The app downloads the audio as the full mix. Vocal separation and everything after work
as with an uploaded file. Each result shows the video's poster (`i.ytimg.com/vi/<id>/mqdefault.jpg`); clicking it
plays the video first (see below).

## Previewing a result

Every list of YouTube results (Step 1, the processing queue, the import panel and **Song files**' **Use video**;
all `YouTubeSearch.svelte`) can play a result before it is chosen: click its poster (▶), or focus it and press
Enter. The video plays below the result with the usual controls, picture and sound, and the result's button stays
usable. One preview plays at a time, in all searches on the page (`lib/youtubePreview.js` `claimPreview`). It stops
and lets go of the stream when it is closed (■ or **Close preview**), when a new search starts or the query
changes, when a result is chosen, when **Search YouTube** is collapsed, and when the search goes away (a closed
dialog, another page). **Open on YouTube** is a `target="_blank"` link: a new tab in a browser; in the app, Tauri's
shell plugin opens it in the system browser (the `shell:allow-open` permission in
`src-tauri/capabilities/default.json`).

Starting takes about 10 seconds: yt-dlp finds the file (about 5 s), then YouTube holds the file back for as long as
the video's ad would play (yt-dlp's `available_at`: usually 4 s, longer with a longer ad). After 6 s "Loading
preview…" adds that it can take up to a minute. A failure is shown in plain words (yt-dlp's reasons, see
[Errors](#errors), or "This video can't be played in the app.") with **Open on YouTube** and **Try again**.

How it works (`services/youtube_preview.py`; the yt-dlp part is `preview_stream` in `services/youtube.py`):

- `POST /api/youtube/preview` `{url}` gets a preview ready. Only the app's own pages may ask (JSON from an allowed
  origin, `_require_this_app`). yt-dlp picks one small file with picture and sound (`PREVIEW_FORMAT`: YouTube's
  360p MP4, format 18, H.264 and AAC; else another single HTTPS file up to 480p) on YouTube's video servers
  (`*.googlevideo.com`). The backend waits until `available_at`, asks for the file's first byte to learn its exact
  size, and answers `{src}` (`/youtube/preview/<id>`). A video without such a file: "YouTube has no small version
  of this video to play here."
- `GET /api/youtube/preview/<id>` relays the file to the `<video>` element with HTTP ranges (`relay`). Every range,
  also `bytes=-128` (which YouTube's server refuses), is asked from YouTube as `bytes=start-end` with the headers
  yt-dlp gave. The answer is 200 or 206 with `Content-Range`, never an attachment; 416 past the end. A media element
  can't send JSON or headers, so only videos the app asked for in the last hour are relayed (404 otherwise), and
  another page's `Origin` gets 403. Redirects are followed only to YouTube's video servers.
- `PreviewStreams` keeps the file's address and resolves it again after 30 minutes, 2 minutes before YouTube's
  `expire`, or when YouTube refuses it (403/404/410, once per request). Nothing is written to disk.
- YouTube's bytes are read in a worker thread, a chunk at a time, only as fast as the player takes them. When the
  player goes away (the preview closed, or a seek starting a new request), the connection to YouTube is closed as
  soon as the read in progress returns (`UpstreamBody`, `_ClosingStreamingResponse` in `main.py`).
- Why not YouTube's own embedded player: [0004](../decisions/0004-youtube-preview-through-the-backend.md).

## Songs you already have

While you type, Step 1's search and the processing queue's search list **Already in your songs**: projects and
song-library charts whose artist and title the query names (`lib/existingSongs.js`; typed words like "abba honey",
or a whole YouTube title like "ABBA - Honey, Honey (Official Video)"). **Open** opens the project where you left it,
or the library chart in the editor, instead of downloading and processing the song again. The list of songs is
loaded when the search box gets focus and kept for 30 seconds (`loadExistingSongs` in `lib/openSong.js`). The
import panel and **Song files** don't show it: there a chart already exists.

Uploads and downloads look the same: a window with a spinner and progress blocks the page until the file is there,
then "Which song is this?" asks for artist, title and language(s), and the card shows the file as
"Artist - Title.wav". **Cancel** stops it: for YouTube, closing the event stream makes the backend kill yt-dlp
(`download_audio(..., cancelled)`) and remove the partial download (and the new session's folder). **🗑 Delete** on
the card removes the file to upload or download another one.

## Importing a chart with its audio from YouTube

The start screen's **Import** panel offers the same search. Its Full Mix card also has a link field, filled in
from the chosen .txt's video (`#VIDEO:v=<id>,…` as USDB charts have it, or a `#YOUTUBE` link), and **⬇ Download**
gets the audio (the same busy window, `TransferModal.svelte`, and stream as above, into a new session); the card then shows the file, ✕
removes it (and that session). **Import Song** sends that `session_id` to `/api/import` instead of an audio file: the
chart is imported into the session, keeping `youtube_url` (so `#YOUTUBE`) and the thumbnail. Picking a mix file
instead, or closing the panel, deletes the downloaded session.

## What is saved in the session

| Field | From |
|---|---|
| `original_audio` | the best audio stream, converted to 44.1 kHz WAV like an upload |
| `artist`, `title` | YouTube Music's own fields, else "Artist – Title" in the video title (labels like "(Official Video)" removed), else the channel name. A new download always replaces them as the proposal for the song window |
| `language` | the uploader's setting, else the language of YouTube's original automatic captions (`xx-orig`); often unknown |
| `youtube_url` | written as the `#YOUTUBE` header on export |
| `youtube_thumbnail` | thumbnail URL (for a cover later) |

Artist and title are a proposal: Step 1 then opens "Which song is this?" (`SongNameModal.svelte`), which checks
the video title against lrclib.net (`services/song_identify.py`) and lets the user correct the names and choose the
language, plus an optional second one (`language2`; written as `#LANGUAGE:English, German` by
`services/ultrastar.py` `language_header`). Uploaded files
get the same window (names from their tags and file name). Step 2 searches LRCLIB only when asked, with the
confirmed names.

## Subtitles as lyrics (Step 2)

Songs imported from YouTube get a **YouTube** tab on each side of Step 2. "Load subtitles" asks
`/api/youtube-subtitles/{id}`: the video's tracks (`services/youtube.py` `subtitle_tracks`), best first, written by
the uploader (in the song's language first), then YouTube's automatic captions in the language it heard
(`-orig`; speech recognition, weak on singing). yt-dlp fetches only the chosen track as WebVTT (`--skip-download`),
`vtt_to_lyrics` makes lyrics lines of it (no timings, tags, "♪", "[Music]"; a line repeated by rolling captions
once). With several tracks the tab offers a choice.

The **import** already loads the uploader's subtitles (not the automatic captions) right after the audio: they
fill the left side's YouTube tab, which Step 2 then shows first (`lyrics_sources.tabs.left = "youtube"`).

**Translations.** Videos often carry translated tracks, or only a translation. The import picks by YouTube's idea
of the language; when the song's languages are confirmed (song window, Step 2, Step 4), `_resync_youtube_subtitles`
asks `subtitles_to_swap`: loaded subtitles in another language are swapped for a track in the song's language, or
removed with a note if the video has none (they'd be wrong lyrics) — only while the text is unchanged by the user;
a later correction brings them back. Step 2's tab lists the tracks by language name (`list_only`) with the song's
preselected. Loading by hand adds a warning when the text itself reads as another language (`text_language`,
langdetect, only for 8+ lines at ≥ 90 %: "la la la" or mixed-language duets give no answer, so it never decides).

## Video for the export (Step 4)

With a YouTube link in the export step's Video row, the **🎬 Video** button downloads the video and saves it. The
**Include** checkbox (off by default) puts it in the song folder and the ZIP, downloading it first if needed.
Downloads run in the shared busy window with progress and Cancel.

- H.264 and AAC in `.mp4`, up to 1080p (`VIDEO_FORMAT`): they play everywhere; YouTube's best is often AV1 or VP9.
- Stored in the session's upload folder as `youtube_video.mp4` (`video_file`, `video_source` in the session). Removed
  by ✕, or when the link changes to another video.
- `#VIDEO` is `Artist - Title.mp4`, renamed with the song. A downloaded video that isn't included is left out of the
  exported `.txt`; a file name typed by hand always stays.
- The ZIP is built in a temporary file; the video is stored in it uncompressed. See also "The Exported File" in
  [ultrastar-grid-gap.md](../architecture/ultrastar-grid-gap.md).

## Tools: yt-dlp and QuickJS

`backend/services/download_tools.py` downloads them on first use into the app's data folder (`tools/`; in dev
`backend/tools/`, gitignored):

- **yt-dlp** ("onedir" zip from the latest GitHub release; starts fast) and **QuickJS-ng** (the JavaScript runtime
  yt-dlp needs for YouTube's checks), both verified against GitHub's SHA-256 digest.
- They are not bundled because YouTube changes often and an old yt-dlp stops working. When a download fails for a
  reason that isn't the video itself, the app updates yt-dlp and tries once more.
- Without network the installed version is kept.

## Safety

- Search terms are passed to yt-dlp in one `ytsearch8:` argument after `--`. The search reads up to eight results
  with `--flat-playlist`. Selecting a result uses the same validated video link and download flow as pasting a link.
- yt-dlp runs with `--ignore-config`, `--no-playlist` and only the bundled QuickJS (`--no-js-runtimes`).
- The UI notes that users should only download songs they have the right to use (YouTube's terms forbid downloads).
- Previews fetch only HTTPS addresses on `*.googlevideo.com` that yt-dlp gave for a validated video id (redirects
  included), relay them only for videos the app asked for, and keep nothing on disk.

## Errors

`services/youtube.py` `explain` turns yt-dlp's errors into messages: private, age-restricted, members-only, not
available in your country, live, removed, no network, "confirm you're not a bot". Previews use the same messages,
plus "YouTube has no small version of this video to play here." and "YouTube didn't send the video (HTTP …)."
(`UpstreamError`, when YouTube's server refuses the file).

## Not (yet) done

- Lyrics shown only in the picture (burned in) can't be read; that would need text recognition on the video.
