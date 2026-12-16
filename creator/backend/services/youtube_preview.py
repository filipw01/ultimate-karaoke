"""Play a YouTube search result before choosing it.

YouTube's own player can't be relied on in the app: pages served by Tauri (`tauri://localhost`) send no usable
Referer, so YouTube's embed refuses to play ("error 153"), and uploaders can turn embedding off. Instead yt-dlp finds
one small file with picture and sound (`youtube.PREVIEW_FORMAT`, 360p MP4) and the backend relays it to a <video>
element with HTTP ranges, so the player can seek. The file's address expires and is bound to this computer, so it
is resolved again when needed and never handed to the web view. Nothing is written to disk.

`PreviewStreams` remembers the videos the app asked for; `relay` answers the player's requests from them.
"""

import asyncio
import http.client
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from typing import Callable, Dict, Optional

from services.http_range import RangeNotSatisfiable, parse_range
from services.youtube import YouTubeError, is_video_server

KEEP_SEC = 60 * 60            # a preview the app asked for plays for up to an hour after its last request
MAX_AGE_SEC = 30 * 60         # then its address is resolved again (YouTube's last about 6 hours, but may end sooner)
EXPIRY_MARGIN_SEC = 120       # resolved again this long before YouTube's `expire`
MAX_WAIT_SEC = 60             # longest wait for an address YouTube holds back (`available_at`)
LIMIT = 16                    # previews remembered at once
UPSTREAM_TIMEOUT_SEC = 20
CHUNK_BYTES = 64 * 1024
OFFLINE = "Couldn't reach YouTube. Check your internet connection and try again."

# Reads from YouTube's server: one at a time per player request (see UpstreamBody).
_reader = ThreadPoolExecutor(max_workers=8, thread_name_prefix="youtube-preview")


class UpstreamError(YouTubeError):
    """YouTube's video server didn't send the file. `status`: its HTTP status (None: not reached)."""

    def __init__(self, message: str, status: Optional[int] = None):
        super().__init__(message, retryable=False)
        self.status = status


class _VideoServerRedirects(urllib.request.HTTPRedirectHandler):
    """Follows redirects only to YouTube's video servers."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not is_video_server(newurl):
            raise urllib.error.HTTPError(newurl, code, "Redirect away from YouTube's video servers", headers, fp)
        return super().redirect_request(req, fp, code, msg, headers, newurl)


_opener = urllib.request.build_opener(_VideoServerRedirects)


def _close_quietly(response) -> None:
    try:
        response.close()
    except Exception:  # noqa: BLE001 - the connection is being dropped anyway
        pass


def _content_range_start(header: Optional[str]) -> Optional[int]:
    """12 from `Content-Range: bytes 12-99/1000`."""
    unit, _, spec = (header or "").strip().partition(" ")
    first = spec.partition("-")[0]
    return int(first) if unit.lower() == "bytes" and first.isdigit() else None


def open_range(stream: dict, start: int, end: int, opener=None, timeout: float = UPSTREAM_TIMEOUT_SEC):
    """Ask YouTube's video server for bytes `start`-`end` (inclusive) of the preview file, with the headers yt-dlp
    gave. Returns the open response (206, or 200 with the whole file when `start` is 0); the caller closes it.
    Raises UpstreamError."""
    if not is_video_server(stream.get("url", "")):
        raise UpstreamError("This video can't be played here.")
    request = urllib.request.Request(stream["url"], headers={**stream.get("headers", {}), "Range": f"bytes={start}-{end}"})
    try:
        response = (opener or _opener).open(request, timeout=timeout)
    except urllib.error.HTTPError as error:
        error.close()
        raise UpstreamError(f"YouTube didn't send the video (HTTP {error.code}).", status=error.code) from error
    except (urllib.error.URLError, OSError, http.client.HTTPException) as error:
        raise UpstreamError(OFFLINE) from error
    if response.status == 206 and _content_range_start(response.headers.get("Content-Range")) == start:
        return response
    if response.status == 200 and start == 0:
        return response
    _close_quietly(response)
    raise UpstreamError(f"YouTube didn't send the video (HTTP {response.status}).", status=response.status)


def total_size(status: int, headers) -> Optional[int]:
    """The whole file's size from a response: `Content-Range: bytes 0-0/12345` (206), else Content-Length (200)."""
    text = (headers.get("Content-Range") or "").rpartition("/")[2] if status == 206 else headers.get("Content-Length")
    text = (text or "").strip()
    return int(text) if text.isdigit() and int(text) > 0 else None


def probe_size(stream: dict, open_range: Callable = open_range) -> int:
    """The preview file's size in bytes, from a request for its first byte. Players also ask for the last bytes of a
    file ("bytes=-128"), which YouTube's server refuses, so ranges are worked out here from the size."""
    response = open_range(stream, 0, 0)
    try:
        size = total_size(response.status, response.headers)
    finally:
        _close_quietly(response)
    if not size:
        raise UpstreamError("YouTube didn't say how big the video is. Try again.")
    return size


class PreviewStreams:
    """The previews the app asked for: video id → where its file is and how big it is.

    A <video> element's requests can't carry the app's checks (JSON from the app's own pages), so the player only gets
    videos the app asked for with `open` in the last hour. An address is resolved again after MAX_AGE_SEC, shortly
    before YouTube's `expire`, or when YouTube refuses it (`expire`). Thread-safe: one resolution per video at a time.
    """

    def __init__(self, resolve: Callable[[str], dict], open_range: Callable = open_range,
                 now: Callable[[], float] = time.time, sleep: Callable[[float], None] = time.sleep):
        self._resolve = resolve
        self.open_range = open_range
        self._now = now
        self._sleep = sleep
        self._entries: Dict[str, dict] = {}
        self._lock = threading.Lock()

    def open(self, vid: str) -> dict:
        """For the app: get the preview of `vid` ready (its file and size). Raises YouTubeError."""
        return self._current(vid, self._entry(vid, create=True))

    def stream(self, vid: str) -> Optional[dict]:
        """For the player: the preview's file (resolved again if needed), None if the app hasn't asked for `vid`
        lately. Raises YouTubeError."""
        entry = self._entry(vid, create=False)
        return self._current(vid, entry) if entry else None

    def expire(self, vid: str, stream: dict) -> None:
        """YouTube refused `stream`'s address: resolve it again on the next request."""
        with self._lock:
            entry = self._entries.get(vid)
            if entry and entry["stream"] is stream:
                entry["stream"] = None

    def _entry(self, vid: str, create: bool) -> Optional[dict]:
        now = self._now()
        with self._lock:
            for old in [key for key, entry in self._entries.items() if now - entry["used"] > KEEP_SEC]:
                del self._entries[old]
            entry = self._entries.get(vid)
            if entry is None and create:
                if len(self._entries) >= LIMIT:
                    del self._entries[min(self._entries, key=lambda key: self._entries[key]["used"])]
                entry = self._entries[vid] = {"stream": None, "lock": threading.Lock()}
            if entry is not None:
                entry["used"] = now
            return entry

    def _current(self, vid: str, entry: dict) -> dict:
        with entry["lock"]:
            stream = entry["stream"]
            if stream is not None and self._now() < stream["fresh_until"]:
                return stream
            try:
                stream = dict(self._resolve(vid))
                self._wait_until_available(stream)
                stream["size"] = probe_size(stream, self.open_range)
            except BaseException:
                with self._lock:  # a video that can't be played isn't remembered: the player gets nothing for it
                    if self._entries.get(vid) is entry:
                        del self._entries[vid]
                raise
            now = self._now()
            fresh_until = now + MAX_AGE_SEC
            if stream.get("expires"):
                fresh_until = max(now + 60, min(fresh_until, stream["expires"] - EXPIRY_MARGIN_SEC))
            stream["fresh_until"] = fresh_until
            entry["stream"] = stream
            return stream

    def _wait_until_available(self, stream: dict) -> None:
        """YouTube refuses a new address (403) until the video's pre-roll ad could have been skipped: yt-dlp's
        `available_at`. Waits as yt-dlp does before its own downloads."""
        if not stream.get("available_at"):
            return
        delay = stream["available_at"] - int(self._now())
        if delay > MAX_WAIT_SEC:
            raise YouTubeError("YouTube holds this video back for over a minute (an ad plays first). "
                               "Open it on YouTube instead.", retryable=False)
        if delay > 0:
            self._sleep(delay)


class UpstreamBody:
    """An open upstream response's body as an async iterator of chunks, at most `length` bytes.

    Each read runs in a worker thread. `close()` (the end, an error, or the player went away) closes the response as
    soon as the read in progress returns: the transfer from YouTube stops, and two threads never use the connection
    at once.
    """

    def __init__(self, response, length: int, chunk_bytes: int = CHUNK_BYTES, executor: ThreadPoolExecutor = None):
        self._response = response
        self._left = length
        self._chunk_bytes = chunk_bytes
        self._executor = executor or _reader
        self._reading = None
        self.closed = False

    def __aiter__(self):
        return self

    async def __anext__(self) -> bytes:
        if self.closed or self._left <= 0:
            self.close()
            raise StopAsyncIteration
        self._reading = self._executor.submit(self._response.read1, min(self._chunk_bytes, self._left))
        try:
            data = await asyncio.wrap_future(self._reading)
        except BaseException:  # cancelled (the player went away) or the connection failed
            self.close()
            raise
        if not data:
            self.close()
            raise StopAsyncIteration
        self._left -= len(data)
        return data

    def close(self) -> None:
        if self.closed:
            return
        self.closed = True
        if self._reading is None:
            _close_quietly(self._response)
        else:  # runs now if the read is over, else in its thread when it returns
            self._reading.add_done_callback(lambda _: _close_quietly(self._response))


@dataclass
class Reply:
    """What to answer the player: a status, headers, and the body (None for an empty answer)."""
    status: int
    headers: Dict[str, str] = field(default_factory=dict)
    body: Optional[UpstreamBody] = None


async def relay(previews: PreviewStreams, vid: str, range_header: Optional[str]) -> Reply:
    """Answer a player's request for the preview of `vid`: the asked range (or the whole file) from YouTube's server,
    404 for a video the app didn't ask for lately, 416 for a range outside the file. An address YouTube refuses
    (403/404/410: expired) is resolved once more. Raises YouTubeError when the video can't be sent."""
    stream = await asyncio.to_thread(previews.stream, vid)
    for retry in (False, True):
        if stream is None:
            return Reply(404)
        size = stream["size"]
        try:
            asked = parse_range(range_header, size)
        except RangeNotSatisfiable:
            return Reply(416, {"Content-Range": f"bytes */{size}", "Accept-Ranges": "bytes"})
        start, end = asked or (0, size - 1)
        try:
            response = await asyncio.to_thread(previews.open_range, stream, start, end)
            break
        except UpstreamError as error:
            if retry or error.status not in (403, 404, 410):
                raise
            previews.expire(vid, stream)
            stream = await asyncio.to_thread(previews.stream, vid)
    length = end - start + 1
    headers = {"Accept-Ranges": "bytes", "Content-Length": str(length), "Content-Type": stream["type"],
               "Cache-Control": "no-store"}
    if asked:
        headers["Content-Range"] = f"bytes {start}-{end}/{size}"
    return Reply(206 if asked else 200, headers, UpstreamBody(response, length))
