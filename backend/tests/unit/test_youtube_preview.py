"""Previews of YouTube search results: the file yt-dlp picks, the relay to the player with ranges, and the endpoints
(fakes for yt-dlp and YouTube's server, no network)."""

import asyncio
import json
import subprocess
import threading
import urllib.error
import urllib.request

import pytest

from services import youtube_preview
from services.youtube import NO_PREVIEW, PREVIEW_FORMAT, YouTube, YouTubeError, is_video_server, preview_source
from services.youtube_preview import (KEEP_SEC, LIMIT, MAX_AGE_SEC, MAX_WAIT_SEC, OFFLINE, PreviewStreams, UpstreamBody,
                                      UpstreamError, open_range, probe_size, relay, total_size)

VID = "_KztNIg4cvE"
VIDEO_SERVER = "https://rr3---sn-4g5e6nzl.googlevideo.com/videoplayback"
CONTENT = bytes(range(256)) * 40      # a 10,240-byte "video"


# ── the file yt-dlp picks ─────────────────────────────────────
class FakeTools:
    folder = "/tmp/tools"

    def __init__(self):
        self.version = 1

    def ensure(self, tool, update=False, on_progress=None):
        if update:
            self.version += 1
        return f"/tools/{tool}/v{self.version}"


def completed(stdout="", stderr="", code=0):
    return subprocess.CompletedProcess([], code, stdout, stderr)


def format_18(**changes):
    info = {"id": VID, "format_id": "18", "ext": "mp4", "protocol": "https", "height": 360,
            "vcodec": "avc1.42001E", "acodec": "mp4a.40.2", "available_at": 1796856457,
            "url": f"{VIDEO_SERVER}?expire=1796877057&itag=18&id=o-abc",
            "http_headers": {"User-Agent": "Mozilla/5.0", "Accept": "*/*", "Range": "bytes=0-", "Sec-Fetch-Mode": "navigate"}}
    info.update(changes)
    return info


def test_the_preview_is_one_small_file_from_youtubes_video_servers_with_ytdlps_headers():
    seen = []

    def run(args, **kwargs):
        seen.append(args)
        return completed(json.dumps(format_18()))
    stream = YouTube(FakeTools(), None, run=run).preview_stream(VID)

    args = seen[0]
    assert args[args.index("-f") + 1] == PREVIEW_FORMAT and PREVIEW_FORMAT.startswith("18/")
    assert "--skip-download" in args and args[-2:] == ["--", f"https://www.youtube.com/watch?v={VID}"]
    assert stream == {"url": f"{VIDEO_SERVER}?expire=1796877057&itag=18&id=o-abc", "type": "video/mp4", "height": 360,
                      "headers": {"User-Agent": "Mozilla/5.0", "Accept": "*/*", "Sec-Fetch-Mode": "navigate"},
                      "expires": 1796877057, "available_at": 1796856457}


@pytest.mark.parametrize("changes", [
    {"requested_formats": [{"format_id": "134"}, {"format_id": "140"}]},  # picture and sound in two files
    {"protocol": "m3u8_native"},
    {"url": "http://rr3---sn-4g5e6nzl.googlevideo.com/videoplayback?itag=18"},
    {"url": "https://example.com/videoplayback?itag=18"},
    {"url": "https://googlevideo.com.example.com/videoplayback"},
    {"vcodec": "none"},
    {"acodec": "none"},
    {"url": None},
])
def test_what_cant_be_relayed_is_refused_in_plain_words(changes):
    with pytest.raises(YouTubeError) as error:
        preview_source(format_18(**changes))
    assert str(error.value) == NO_PREVIEW and not error.value.retryable


def test_unknown_or_odd_fields_are_left_out():
    stream = preview_source(format_18(url=f"{VIDEO_SERVER}?expire=soon", available_at="later", ext="webm",
                                      http_headers={"User-Agent": "UA", "Host": "x", "Cookie": None}))
    assert stream["expires"] is None and stream["available_at"] is None
    assert stream["headers"] == {"User-Agent": "UA"} and stream["type"] == "video/webm"


def test_a_video_without_a_small_file_says_so_after_trying_a_newer_yt_dlp():
    calls = []

    def run(args, **kwargs):
        calls.append(args[0])
        return completed(stderr=f"ERROR: [youtube] {VID}: Requested format is not available. Use --list-formats", code=1)
    with pytest.raises(YouTubeError) as error:
        YouTube(FakeTools(), None, run=run).preview_stream(VID)
    assert str(error.value) == NO_PREVIEW and not error.value.retryable
    assert calls == ["/tools/yt-dlp/v1", "/tools/yt-dlp/v2"]


def test_a_private_video_keeps_its_reason():
    run = lambda *a, **k: completed(stderr=f"ERROR: [youtube] {VID}: Private video. Sign in", code=1)  # noqa: E731
    with pytest.raises(YouTubeError, match="private"):
        YouTube(FakeTools(), None, run=run).preview_stream(VID)


def test_the_id_is_checked_before_yt_dlp_runs():
    with pytest.raises(YouTubeError, match="isn't a YouTube video"):
        YouTube(FakeTools(), None, run=lambda *a, **k: pytest.fail("unexpected call")).preview_stream("--exec x")


@pytest.mark.parametrize("url, expected", [
    ("https://rr1---sn-ab5l6nrz.googlevideo.com/videoplayback?itag=18", True),
    ("https://RR1---SN-AB5L6NRZ.GOOGLEVIDEO.COM/videoplayback", True),
    ("http://rr1---sn-ab5l6nrz.googlevideo.com/videoplayback", False),
    ("https://googlevideo.com.evil.example/videoplayback", False),
    ("https://evilgooglevideo.com/videoplayback", False),
    ("https://www.youtube.com/watch?v=" + VID, False),
    ("https://[::1/videoplayback", False),
    ("", False),
])
def test_only_youtubes_video_servers_over_https(url, expected):
    assert is_video_server(url) is expected


# ── YouTube's server ──────────────────────────────────────────
class FakeResponse:
    """An upstream response; `read1` waits for `block` when given."""

    def __init__(self, status=206, headers=None, body=b"", block=None, fail=None):
        self.status = status
        self.headers = headers or {}
        self.body = body
        self.block = block
        self.fail = fail
        self.closed = False
        self.reading = threading.Event()

    def read1(self, n):
        self.reading.set()
        if self.block is not None:
            self.block.wait(5)
        if self.fail:
            raise self.fail
        data, self.body = self.body[:n], self.body[n:]
        return data

    def close(self):
        self.closed = True


class FakeOpener:
    def __init__(self, answer):
        self.answer = answer
        self.requests = []

    def open(self, request, timeout=None):
        self.requests.append(request)
        if isinstance(self.answer, Exception):
            raise self.answer
        return self.answer


STREAM = {"url": VIDEO_SERVER + "?itag=18", "headers": {"User-Agent": "UA"}, "type": "video/mp4"}


def test_a_range_is_asked_for_with_ytdlps_headers():
    response = FakeResponse(206, {"Content-Range": "bytes 10-19/10240"})
    opener = FakeOpener(response)
    assert open_range(STREAM, 10, 19, opener=opener) is response
    request = opener.requests[0]
    assert request.full_url == STREAM["url"]
    assert request.get_header("Range") == "bytes=10-19" and request.get_header("User-agent") == "UA"


def test_a_whole_file_answer_is_accepted_only_from_the_start():
    assert open_range(STREAM, 0, 99, opener=FakeOpener(FakeResponse(200, {"Content-Length": "10240"}))).status == 200
    response = FakeResponse(200, {"Content-Length": "10240"})
    with pytest.raises(UpstreamError):
        open_range(STREAM, 100, 199, opener=FakeOpener(response))
    assert response.closed


def test_another_part_than_asked_is_refused():
    response = FakeResponse(206, {"Content-Range": "bytes 0-99/10240"})
    with pytest.raises(UpstreamError):
        open_range(STREAM, 100, 199, opener=FakeOpener(response))
    assert response.closed


def test_youtube_refusing_or_unreachable_is_told_apart():
    refused = urllib.error.HTTPError(STREAM["url"], 403, "Forbidden", {}, None)
    with pytest.raises(UpstreamError) as error:
        open_range(STREAM, 0, 0, opener=FakeOpener(refused))
    assert error.value.status == 403
    with pytest.raises(UpstreamError) as error:
        open_range(STREAM, 0, 0, opener=FakeOpener(urllib.error.URLError("Name or service not known")))
    assert error.value.status is None and str(error.value) == OFFLINE
    with pytest.raises(UpstreamError) as error:
        open_range(STREAM, 0, 0, opener=FakeOpener(TimeoutError("timed out")))
    assert str(error.value) == OFFLINE


def test_other_addresses_are_never_fetched():
    opener = FakeOpener(FakeResponse())
    with pytest.raises(UpstreamError):
        open_range({**STREAM, "url": "https://example.com/video.mp4"}, 0, 0, opener=opener)
    assert opener.requests == []


def test_redirects_are_followed_only_to_youtubes_video_servers():
    handler = youtube_preview._VideoServerRedirects()
    request = urllib.request.Request(STREAM["url"], headers={"Range": "bytes=0-0"})
    moved = handler.redirect_request(request, None, 302, "Found", {}, "https://rr5---sn-x.googlevideo.com/videoplayback")
    assert moved.full_url.startswith("https://rr5---sn-x.googlevideo.com/") and moved.get_header("Range") == "bytes=0-0"
    with pytest.raises(urllib.error.HTTPError):
        handler.redirect_request(request, None, 302, "Found", {}, "http://127.0.0.1:8001/api/sessions")


def test_the_size_comes_from_the_first_byte():
    assert total_size(206, {"Content-Range": "bytes 0-0/11829048"}) == 11829048
    assert total_size(200, {"Content-Length": "11829048"}) == 11829048
    assert total_size(206, {"Content-Range": "bytes 0-0/*"}) is None and total_size(200, {}) is None
    answered = FakeResponse(206, {"Content-Range": "bytes 0-0/10240"})
    asked = []

    def server(stream, start, end):
        asked.append((start, end))
        return answered
    assert probe_size(STREAM, server) == 10240 and asked == [(0, 0)] and answered.closed
    with pytest.raises(UpstreamError):
        probe_size(STREAM, lambda *a: FakeResponse(206, {}))


# ── the previews the app asked for ────────────────────────────
class Clock:
    def __init__(self, t=1_000_000.4):
        self.t = t
        self.slept = []

    def __call__(self):
        return self.t

    def sleep(self, seconds):
        self.slept.append(seconds)
        self.t += seconds


class FakeYouTubeServer:
    """YouTube's video server for `CONTENT`; the first `refuse` requests get 403."""

    def __init__(self, content=CONTENT, refuse=0):
        self.content = content
        self.refuse = refuse
        self.asked = []
        self.responses = []

    def __call__(self, stream, start, end):
        self.asked.append((stream["url"], start, end))
        if self.refuse:
            self.refuse -= 1
            raise UpstreamError("YouTube didn't send the video (HTTP 403).", status=403)
        response = FakeResponse(206, {"Content-Range": f"bytes {start}-{end}/{len(self.content)}"},
                                self.content[start:end + 1])
        self.responses.append(response)
        return response


def resolver(available_in=None, expires_in=None, clock=None, fail=None):
    def resolve(vid):
        resolve.calls.append(vid)
        if fail:
            raise fail
        now = clock() if clock else 0
        return {"url": f"{VIDEO_SERVER}?id={vid}&n={len(resolve.calls)}", "headers": {"User-Agent": "UA"},
                "type": "video/mp4", "height": 360,
                "expires": now + expires_in if expires_in else None,
                "available_at": int(now) + available_in if available_in else None}
    resolve.calls = []
    return resolve


def test_the_app_asks_once_and_the_player_reuses_it():
    resolve, server = resolver(), FakeYouTubeServer()
    previews = PreviewStreams(resolve, open_range=server)
    stream = previews.open(VID)
    assert stream["size"] == len(CONTENT) and previews.open(VID) is stream and previews.stream(VID) is stream
    assert resolve.calls == [VID] and [asked[1:] for asked in server.asked] == [(0, 0)]


def test_youtube_is_asked_only_once_the_ad_could_have_been_skipped():
    clock = Clock()
    server = FakeYouTubeServer()
    previews = PreviewStreams(resolver(available_in=4, clock=clock), open_range=server, now=clock, sleep=clock.sleep)
    previews.open(VID)
    assert clock.slept == [4] and len(server.asked) == 1


def test_a_wait_over_a_minute_is_not_made():
    clock = Clock()
    previews = PreviewStreams(resolver(available_in=MAX_WAIT_SEC + 5, clock=clock), open_range=FakeYouTubeServer(),
                              now=clock, sleep=clock.sleep)
    with pytest.raises(YouTubeError, match="over a minute"):
        previews.open(VID)
    assert clock.slept == [] and previews.stream(VID) is None


def test_the_player_gets_nothing_the_app_didnt_ask_for():
    resolve = resolver()
    assert PreviewStreams(resolve, open_range=FakeYouTubeServer()).stream(VID) is None
    assert resolve.calls == []


def test_a_preview_unused_for_an_hour_is_forgotten():
    clock = Clock()
    previews = PreviewStreams(resolver(), open_range=FakeYouTubeServer(), now=clock)
    previews.open(VID)
    clock.t += KEEP_SEC - 1
    assert previews.stream(VID) is not None        # each request keeps it
    clock.t += KEEP_SEC + 1
    assert previews.stream(VID) is None


def test_the_address_is_resolved_again_after_a_while_or_before_it_expires():
    clock = Clock()
    resolve = resolver(clock=clock)
    previews = PreviewStreams(resolve, open_range=FakeYouTubeServer(), now=clock)
    first = previews.open(VID)
    clock.t += MAX_AGE_SEC + 1
    assert previews.stream(VID) is not first and len(resolve.calls) == 2

    resolve = resolver(clock=clock, expires_in=600)
    previews = PreviewStreams(resolve, open_range=FakeYouTubeServer(), now=clock)
    first = previews.open(VID)
    clock.t += 600 - 60                               # within the margin before YouTube's `expire`
    assert previews.stream(VID) is not first and len(resolve.calls) == 2


def test_a_video_that_cant_be_played_is_not_remembered():
    previews = PreviewStreams(resolver(fail=YouTubeError("This video is private.", retryable=False)),
                              open_range=FakeYouTubeServer())
    with pytest.raises(YouTubeError, match="private"):
        previews.open(VID)
    assert previews.stream(VID) is None


def test_a_refused_address_is_resolved_again_but_a_newer_one_is_kept():
    resolve = resolver()
    previews = PreviewStreams(resolve, open_range=FakeYouTubeServer())
    old = previews.open(VID)
    previews.expire(VID, old)
    new = previews.stream(VID)
    assert new is not old and len(resolve.calls) == 2
    previews.expire(VID, old)                         # a late refusal of the old address
    assert previews.stream(VID) is new


def test_only_the_latest_previews_are_remembered():
    clock = Clock()
    previews = PreviewStreams(resolver(), open_range=FakeYouTubeServer(), now=clock)
    ids = [f"video{n:06d}" for n in range(LIMIT + 1)]
    for vid in ids:
        previews.open(vid)
        clock.t += 1
    assert previews.stream(ids[0]) is None and previews.stream(ids[-1]) is not None


def test_requests_at_the_same_time_resolve_once():
    started, go = threading.Event(), threading.Event()
    calls = []

    def slow_resolve(vid):
        calls.append(vid)
        started.set()
        go.wait(5)
        return resolver()(vid)
    previews = PreviewStreams(slow_resolve, open_range=FakeYouTubeServer())
    first = threading.Thread(target=previews.open, args=(VID,))
    first.start()
    started.wait(5)
    second = threading.Thread(target=previews.open, args=(VID,))
    second.start()
    go.set()
    first.join(5)
    second.join(5)
    assert calls == [VID]


# ── answering the player ──────────────────────────────────────
def opened(server=None, resolve=None):
    previews = PreviewStreams(resolve or resolver(), open_range=server or FakeYouTubeServer())
    previews.open(VID)
    return previews


async def body_of(reply):
    return b"".join([chunk async for chunk in reply.body])


def test_the_whole_file_without_a_range():
    server = FakeYouTubeServer()
    reply = asyncio.run(relay(opened(server), VID, None))
    assert reply.status == 200 and "Content-Range" not in reply.headers
    assert reply.headers["Content-Length"] == str(len(CONTENT)) and reply.headers["Content-Type"] == "video/mp4"
    assert reply.headers["Accept-Ranges"] == "bytes" and server.asked[-1][1:] == (0, len(CONTENT) - 1)
    assert asyncio.run(body_of(reply)) == CONTENT and server.responses[-1].closed


@pytest.mark.parametrize("header, start, end", [
    ("bytes=100-199", 100, 199),
    ("bytes=10000-", 10000, len(CONTENT) - 1),
    ("bytes=-128", len(CONTENT) - 128, len(CONTENT) - 1),   # YouTube's server refuses these: asked as a plain range
    ("bytes=10200-99999", 10200, len(CONTENT) - 1),
])
def test_ranges_are_asked_for_from_the_start_of_the_file(header, start, end):
    server = FakeYouTubeServer()
    reply = asyncio.run(relay(opened(server), VID, header))
    assert reply.status == 206 and reply.headers["Content-Range"] == f"bytes {start}-{end}/{len(CONTENT)}"
    assert server.asked[-1][1:] == (start, end) and asyncio.run(body_of(reply)) == CONTENT[start:end + 1]


def test_a_range_past_the_end_is_416_without_asking_youtube():
    server = FakeYouTubeServer()
    reply = asyncio.run(relay(opened(server), VID, f"bytes={len(CONTENT)}-"))
    assert (reply.status, reply.body) == (416, None) and reply.headers["Content-Range"] == f"bytes */{len(CONTENT)}"
    assert len(server.asked) == 1                     # only the size, when the preview was opened


def test_a_video_the_app_didnt_ask_for_is_404():
    server = FakeYouTubeServer()
    reply = asyncio.run(relay(PreviewStreams(resolver(), open_range=server), VID, None))
    assert (reply.status, reply.body) == (404, None) and server.asked == []


def test_an_expired_address_is_resolved_again_once():
    server, resolve = FakeYouTubeServer(), resolver()
    previews = opened(server, resolve)
    server.refuse = 1
    reply = asyncio.run(relay(previews, VID, "bytes=0-99"))
    assert reply.status == 206 and asyncio.run(body_of(reply)) == CONTENT[:100]
    assert len(resolve.calls) == 2 and server.asked[-1][0].endswith("&n=2")

    server.refuse = 3                                 # refused again after resolving: give up
    with pytest.raises(UpstreamError):
        asyncio.run(relay(previews, VID, "bytes=0-99"))


def test_other_upstream_failures_are_not_retried():
    resolve = resolver()
    previews = opened(resolve=resolve)

    def offline(stream, start, end):
        raise UpstreamError(OFFLINE)
    previews.open_range = offline
    with pytest.raises(UpstreamError):
        asyncio.run(relay(previews, VID, None))
    assert len(resolve.calls) == 1


# ── the body: stops the transfer when the player goes ─────────
def test_the_body_ends_at_its_length_and_closes_the_connection():
    response = FakeResponse(body=CONTENT)
    body = UpstreamBody(response, 1000, chunk_bytes=300)
    chunks = asyncio.run(_collect(body))
    assert [len(c) for c in chunks] == [300, 300, 300, 100] and b"".join(chunks) == CONTENT[:1000]
    assert response.closed and body.closed


async def _collect(body):
    return [chunk async for chunk in body]


def test_a_player_going_away_closes_the_connection_once_the_read_in_progress_returns():
    release = threading.Event()
    response = FakeResponse(body=CONTENT, block=release)
    body = UpstreamBody(response, len(CONTENT))

    async def play_then_leave():
        reading = asyncio.ensure_future(body.__anext__())
        await asyncio.sleep(0.05)
        reading.cancel()                              # what Starlette does when the player disconnects
        with pytest.raises(asyncio.CancelledError):
            await reading
        assert body.closed and not response.closed    # the read in its thread still uses the connection
        release.set()
        for _ in range(200):
            if response.closed:
                break
            await asyncio.sleep(0.01)
    asyncio.run(play_then_leave())
    assert response.closed


def test_a_failing_connection_is_closed_and_reported():
    response = FakeResponse(fail=ConnectionResetError("reset"))
    with pytest.raises(ConnectionResetError):
        asyncio.run(_collect(UpstreamBody(response, 100)))
    assert response.closed


def test_closing_before_reading_closes_at_once():
    response = FakeResponse(body=CONTENT)
    UpstreamBody(response, 100).close()
    assert response.closed


# ── the endpoints ─────────────────────────────────────────────
class Request:
    def __init__(self, headers=None, body=None):
        self.headers = headers or {}
        self.body = body

    async def json(self):
        return self.body


APP = {"origin": "http://localhost:5173", "content-type": "application/json"}


@pytest.fixture
def previews(monkeypatch):
    import main
    server = FakeYouTubeServer()
    previews = PreviewStreams(resolver(), open_range=server)
    previews.server = server
    monkeypatch.setattr(main, "_preview_streams", previews)
    return previews


def test_only_the_app_can_start_a_preview(previews):
    import main
    from fastapi import HTTPException
    for headers, status in [({"origin": "https://example.com", "content-type": "application/json"}, 403),
                            ({"origin": "http://localhost:5173", "content-type": "text/plain"}, 415)]:
        with pytest.raises(HTTPException) as error:
            asyncio.run(main.youtube_preview(Request(headers, {"url": VID})))
        assert error.value.status_code == status
    assert previews.stream(VID) is None


def test_starting_a_preview_returns_the_players_address(previews):
    import main
    from utils.error_handler import ServiceError
    answer = asyncio.run(main.youtube_preview(Request(APP, {"url": f"https://youtu.be/{VID}"})))
    assert answer == {"src": f"/youtube/preview/{VID}"} and previews.stream(VID)["size"] == len(CONTENT)
    with pytest.raises(ServiceError):
        asyncio.run(main.youtube_preview(Request(APP, {"url": "https://vimeo.com/1"})))


def test_a_preview_that_cant_start_says_why(monkeypatch):
    import main
    from utils.error_handler import ServiceError
    monkeypatch.setattr(main, "_preview_streams", PreviewStreams(
        resolver(fail=YouTubeError("This video isn't available in your country.", retryable=False)),
        open_range=FakeYouTubeServer()))
    with pytest.raises(ServiceError) as error:
        asyncio.run(main.youtube_preview(Request(APP, {"url": VID})))
    assert error.value.detail == "This video isn't available in your country."


async def play(response, leave_when=None):
    """Run a response as the server would; the player disconnects once `leave_when` (a threading.Event) is set."""
    sent = []

    async def receive():
        if leave_when is None:
            await asyncio.sleep(3600)
        while not leave_when.is_set():
            await asyncio.sleep(0.01)
        return {"type": "http.disconnect"}

    async def send(message):
        sent.append(message)
    await response({"type": "http", "asgi": {"spec_version": "2.4"}}, receive, send)
    return sent


def test_the_player_gets_ranges_as_a_media_response(previews):
    import main
    previews.open(VID)
    response = asyncio.run(main.youtube_preview_stream(VID, Request({"range": "bytes=10-19"})))
    sent = asyncio.run(play(response))
    headers = dict(sent[0]["headers"])
    assert sent[0]["status"] == 206 and headers[b"content-range"] == f"bytes 10-19/{len(CONTENT)}".encode()
    assert headers[b"content-type"] == b"video/mp4" and b"content-disposition" not in headers
    assert b"".join(m.get("body", b"") for m in sent[1:]) == CONTENT[10:20]
    assert previews.server.responses[-1].closed


def test_the_player_leaving_closes_the_connection_to_youtube(previews):
    import main
    previews.open(VID)
    release = threading.Event()
    previews.open_range = lambda stream, start, end: FakeResponse(206, {"Content-Range": f"bytes {start}-{end}/1"},
                                                                  CONTENT, block=release)
    response = asyncio.run(main.youtube_preview_stream(VID, Request()))
    upstream = response.body_iterator._response

    async def leave_then_let_the_read_end():
        await play(response, leave_when=upstream.reading)   # disconnects while YouTube's bytes are being read
        assert not upstream.closed                    # its read is still in progress
        release.set()
        for _ in range(200):
            if upstream.closed:
                break
            await asyncio.sleep(0.01)
    asyncio.run(leave_then_let_the_read_end())
    assert upstream.closed


def test_the_player_gets_nothing_for_other_pages_or_videos(previews):
    import main
    from fastapi import HTTPException
    previews.open(VID)
    for vid, headers, status in [(VID, {"origin": "https://example.com"}, 403), ("y" * 11, {}, 404),
                                 ("../../etc/x", {}, 404), (VID + "\n", {}, 404)]:
        with pytest.raises(HTTPException) as error:
            asyncio.run(main.youtube_preview_stream(vid, Request(headers)))
        assert error.value.status_code == status


def test_a_range_past_the_end_is_answered_without_a_body(previews):
    import main
    previews.open(VID)
    response = asyncio.run(main.youtube_preview_stream(VID, Request({"range": "bytes=999999-"})))
    assert response.status_code == 416 and response.headers["content-range"] == f"bytes */{len(CONTENT)}"


def test_youtube_failing_for_the_player_is_502(previews):
    import main
    from fastapi import HTTPException
    previews.open(VID)

    def offline(stream, start, end):
        raise UpstreamError(OFFLINE)
    previews.open_range = offline
    with pytest.raises(HTTPException) as error:
        asyncio.run(main.youtube_preview_stream(VID, Request()))
    assert error.value.status_code == 502 and error.value.detail == OFFLINE
