# 0004: Play YouTube previews through the backend

> **Status:** Accepted · **Date:** 2026-12-10

## Context

The YouTube search lists results with a poster. To check that a result is the right recording, or the official music
video for the song folder, users need to watch and hear it before choosing it, inside the app. The app runs in Tauri's
web view (WebKitGTK on Linux, WKWebView on macOS, WebView2 on Windows) and, in development, in a browser.

YouTube's embedded player (`youtube.com/embed/<id>` in an iframe) is unreliable there. Pages served from Tauri's
custom scheme (`tauri://localhost`) send no usable Referer, and YouTube answers "Error 153: video player
configuration error". Uploaders can also turn embedding off. Ultrastar DJ ran into the same limits with embedded
players. None of this can be tested without the packaged app on each system.

## Decision

The backend relays one small file with picture and sound to a plain `<video>` element. yt-dlp, which the app already
manages for search and downloads, picks YouTube's 360p MP4 (H.264 and AAC). The backend waits as long as YouTube asks
(`available_at`), learns the file's size, and serves it from `/api/youtube/preview/<id>` with HTTP ranges, fetching
each range from YouTube's server with yt-dlp's headers. Details: [YouTube import](../features/youtube-import.md).

## Alternatives considered

- **YouTube's embedded player**: fails in the packaged app (no Referer from `tauri://`) and for videos whose uploader
  disabled embedding.
- **Hand the web view YouTube's file address**: the address is tied to this computer and to yt-dlp's headers, expires
  after some hours, is refused until the ad wait is over, and YouTube's server refuses ranges from the end of the file
  (`bytes=-128`), which GStreamer asks for. The relay handles all of that in one place.
- **Download the preview to a temporary file first**: playback would wait for the download, and files would be left
  behind.

## Consequences

- Previews play wherever H.264/AAC MP4 plays: every supported web view and browser. On Linux that needs GStreamer's
  libav (or openh264) plugin; the `.deb` already depends on `gstreamer1.0-libav`.
- Starting takes about 10 seconds: yt-dlp, then YouTube's wait while an ad would play.
- The backend holds one connection to YouTube per playing request and closes it when the player goes away.
- A media element can't carry the app's request checks, so the stream endpoint serves only videos the app asked for
  through its guarded POST in the last hour.
- When YouTube changes, previews depend on yt-dlp updates, like downloads do.
