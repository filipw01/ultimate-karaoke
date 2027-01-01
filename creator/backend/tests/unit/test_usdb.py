"""USDB: reading its song list and chart pages, picking the song's chart, the stored account (no network)."""

import io
import os
import urllib.parse

import pytest

import services.usdb as usdb
from services.reference_comparison import parse_ultrastar_file
from services.ultrastar import timings_from_chart


def row(song_id, artist, title, views=100, edition="", language="English", creator="someone", golden="Yes"):
    """A row of USDB's song list as the site writes it (one cell per line)."""
    cells = [
        '<td onclick="show_detail(%d)"><audio><source src="data/sample/%d.mp3"></audio></td>' % (song_id, song_id),
        f'<td><img src="data/cover/{song_id}.jpg" width="38"></td>',
        f"<td>{artist}</td>",
        f'<td><a href="?link=detail&id={song_id}">{title}</a></td>',
        "<td>Pop</td>", "<td>2021</td>", f"<td>{edition}</td>", f"<td>{golden}</td>", f"<td>{language}</td>",
        f"<td>{creator}</td>", '<td><img src="images/star.png"><img src="images/star.png"></td>', f"<td>{views}</td>",
    ]
    return f'<tr class="list_tr1" data-songid="{song_id}" data-lastchange="1700000000">\n' + "\n".join(cells) + "\n</tr>"


def page(*rows):
    return "<html><table>" + "\n".join(rows) + "</table></html>"


class TestPages:
    def test_song_list_rows(self):
        songs = usdb.parse_song_list(page(row(42, "Twenty One Pilots", "Shy Away", views=1234, edition="SingStar"),
                                          row(7, "Simon &amp; Garfunkel", "The Boxer")))
        assert songs[0] == {"id": 42, "artist": "Twenty One Pilots", "title": "Shy Away", "edition": "SingStar",
                            "language": "English", "creator": "someone", "year": "2021", "golden_notes": True,
                            "views": 1234, "url": "https://usdb.animux.de/?link=detail&id=42"}
        assert songs[1]["artist"] == "Simon & Garfunkel"

    def test_rows_without_all_columns_are_skipped(self):
        assert usdb.parse_song_list('<tr class="list_tr2" data-songid="3"><td>x</td></tr>') == []

    def test_chart_page_text_box(self):
        chart = usdb.parse_chart_page('<form><textarea name="txt" cols="80">#TITLE:Rock &amp; Roll\r\n'
                                      ": 0 4 5 Hi\r\nE</textarea></form>")
        assert chart == "#TITLE:Rock & Roll\n: 0 4 5 Hi\nE"

    def test_chart_page_without_chart(self):
        with pytest.raises(usdb.UsdbError):
            usdb.parse_chart_page("<html>nothing</html>")


def song(song_id, artist, title, views=0):
    return {"id": song_id, "artist": artist, "title": title, "views": views}


class TestMatching:
    def test_same_song_by_views_and_others_dropped(self):
        songs = [song(1, "Twenty One Pilots", "Shy Away", 10), song(2, "Twenty One Pilots", "Shy Away", 500),
                 song(3, "Twenty One Pilots", "Stressed Out", 9999), song(4, "Pilots", "Shy Away", 9999)]
        assert [m["id"] for m in usdb.rank_matches(songs, "Twenty One Pilots", "Shy Away")] == [2, 1]

    def test_version_noise_and_case_are_ignored(self):
        matches = usdb.rank_matches([song(1, "QUEEN", "Bohemian Rhapsody")], "Queen", "Bohemian Rhapsody (Remastered 2011)")
        assert [m["id"] for m in matches] == [1] and matches[0]["score"] == 1.0

    def test_guest_artists_still_match(self):
        matches = usdb.rank_matches([song(1, "Calvin Harris", "Feel So Close")], "Calvin Harris feat. Someone",
                                    "Feel So Close")
        assert [m["id"] for m in matches] == [1]

    def test_duets_only_preferred_for_a_duet(self):
        songs = [song(1, "Elton John", "Don't Go Breaking My Heart [DUET]", 900),
                 song(2, "Elton John", "Don't Go Breaking My Heart", 100)]
        assert [m["id"] for m in usdb.rank_matches(songs, "Elton John", "Don't Go Breaking My Heart")] == [2, 1]
        assert [m["id"] for m in usdb.rank_matches(songs, "Elton John", "Don't Go Breaking My Heart", duet=True)] == [1, 2]

    def test_nothing_without_artist_or_title(self):
        assert usdb.rank_matches([song(1, "A", "B")], "", "B") == []

    def test_at_most_a_few_matches(self):
        songs = [song(i, "Adele", "Hello", i) for i in range(10)]
        assert len(usdb.rank_matches(songs, "Adele", "Hello")) == usdb.MAX_MATCHES

    def test_search_title_drops_version_noise(self):
        assert usdb.search_title("Bohemian Rhapsody (Remastered 2011)") == "Bohemian Rhapsody"
        assert usdb.search_title("Song - Live at Wembley") == "Song"
        assert usdb.search_title("(Intro)") == "(Intro)"

    def test_search_pattern_ignores_punctuation(self):
        assert usdb.search_pattern("Honey, Honey") == "Honey%Honey"
        assert usdb.search_pattern("Don't Stop Me Now") == "Don%t%Stop%Me%Now"
        assert usdb.search_pattern("AC/DC") == "AC%DC"
        assert usdb.search_pattern("Ça plane pour moi") == "Ça%plane%pour%moi"

    def test_main_artist(self):
        assert usdb.main_artist("Calvin Harris ft. Ellie Goulding") == "Calvin Harris"
        assert usdb.main_artist("Simon & Garfunkel") == "Simon"
        assert usdb.main_artist("Adele") == "Adele"


class TestAccount:
    def test_round_trip_private_and_removal(self, tmp_path):
        path = tmp_path / "usdb-account.json"
        assert usdb.read_account(path) == {"username": "", "password": ""}
        usdb.write_account(path, "me", "secret")
        assert usdb.read_account(path) == {"username": "me", "password": "secret"}
        if os.name == "posix":
            assert path.stat().st_mode & 0o777 == 0o600
        assert not usdb.is_signed_out(path)
        usdb.write_account(path, "", "")
        assert usdb.read_account(path) == {"username": "", "password": ""} and "secret" not in path.read_text()
        assert usdb.is_signed_out(path)

    def test_unreadable_account_is_empty(self, tmp_path):
        path = tmp_path / "usdb-account.json"
        path.write_text("not json")
        assert usdb.read_account(path) == {"username": "", "password": ""}


class FakeOpener:
    """Answers USDB requests from a list of pages, recording what was asked."""

    def __init__(self, *pages):
        self.pages = list(pages)
        self.requests = []

    def open(self, request, timeout=None):
        data = urllib.parse.parse_qs(request.data.decode(), keep_blank_values=True) if request.data else {}
        self.requests.append((request.full_url, {key: values[0] for key, values in data.items()}))
        return io.BytesIO(self.pages.pop(0).encode())


class TestClient:
    def test_logs_in_once_then_searches(self):
        opener = FakeOpener("welcome", page(row(5, "Adele", "Hello")), page())
        client = usdb.UsdbClient("me", "pw", opener)
        assert [s["id"] for s in client.search("Adele", "Hello")] == [5]
        client.search(title="Hello")
        login, search, _ = opener.requests
        assert login[1] == {"user": "me", "pass": "pw", "login": "Login"}
        assert search[0].endswith("index.php?link=list") and search[1]["interpret"] == "Adele"

    def test_wrong_password(self):
        client = usdb.UsdbClient("me", "bad", FakeOpener("Login or Password invalid, please try again."))
        with pytest.raises(usdb.UsdbLoginError):
            client.search("Adele", "Hello")

    def test_no_account(self):
        with pytest.raises(usdb.UsdbLoginError):
            usdb.UsdbClient("", "", FakeOpener()).search("Adele", "Hello")

    def test_expired_login_logs_in_again(self):
        opener = FakeOpener("welcome", "You are not logged in. Login to use this function.", "welcome",
                            "<textarea>#BPM:100\n: 0 1 0 la\nE</textarea>")
        client = usdb.UsdbClient("me", "pw", opener)
        assert client.chart(9) == "#BPM:100\n: 0 1 0 la\nE"
        assert opener.requests[-1][0].endswith("link=gettxt&id=9") and opener.requests[-1][1] == {"wd": "1"}

    def test_unreachable(self):
        class Down:
            def open(self, request, timeout=None):
                raise OSError("network down")
        with pytest.raises(usdb.UsdbError):
            usdb.UsdbClient("me", "pw", Down()).search("Adele", "Hello")

    def test_find_matches_falls_back_to_title_only(self):
        opener = FakeOpener("welcome", page(), page(row(8, "Beatles", "Let It Be"), row(9, "Other", "Let It Be")))
        matches = usdb.find_matches(usdb.UsdbClient("me", "pw", opener), "The Beatles", "Let It Be")
        assert [m["id"] for m in matches] == [8]
        assert opener.requests[1][1]["interpret"] == "The%Beatles" and opener.requests[1][1]["title"] == "Let%It%Be"
        assert opener.requests[2][1]["interpret"] == ""


class TestTimingsFromChart:
    def test_beats_to_seconds_and_duet_notes_once(self):
        parsed = parse_ultrastar_file("#BPM:150\n#GAP:1000\nP1\n: 0 4 60 Hi\nR 4 2 62 yo\nP2\n: 0 4 60 Hi\n: 8 4 64 there\nE")
        timings = timings_from_chart(parsed, method="usdb")
        assert [(t["syllable"], t["start"], t["end"], t["midi_note"], t["is_rap"]) for t in timings] == [
            ("Hi", 1.0, 1.4, 60, False), ("yo", 1.4, 1.6, 62, True), ("there", 1.8, 2.2, 64, False)]
        assert {t["method"] for t in timings} == {"usdb"}


# ── The endpoints ────────────────────────────────────────────────────────────

class JsonRequest:
    def __init__(self, body=None, origin="tauri://localhost"):
        self.body = body or {}
        self.headers = {"origin": origin, "content-type": "application/json"}

    async def json(self):
        return self.body


class FakeClient:
    def __init__(self, songs=(), chart=""):
        self.songs, self.text, self.searches = list(songs), chart, []

    def search(self, artist="", title=""):
        self.searches.append((artist, title))
        return self.songs

    def chart(self, song_id):
        return self.text


USDB_CHART = ("#ARTIST:twenty one pilots\n#TITLE:Shy Away\n#CREATOR:Charter\n#BPM:150\n#GAP:1000\n"
              "#VIDEO:v=abcdefghijk,co=cover.jpg\n: 0 4 0 Shy\n- 6\n: 8 4 2 a~\nE\n")


@pytest.fixture
def app(tmp_path, monkeypatch):
    import main

    for setting in ("UPLOAD_DIR", "SESSIONS_DIR", "DOWNLOADS_DIR"):
        directory = tmp_path / setting
        directory.mkdir()
        monkeypatch.setattr(main, setting, str(directory))
    monkeypatch.setattr(main, "_DATA_DIR", str(tmp_path))
    monkeypatch.setattr(main, "sessions", {})
    monkeypatch.setattr(main.song_autosave, "schedule", lambda session: None)
    (tmp_path / "DOWNLOADS_DIR" / "song_s1.txt").write_text("#TITLE:Shy Away\n#BPM:300\n#GAP:0\n: 0 1 60 ai\nE\n")
    main.sessions["s1"] = {
        "id": "s1", "artist": "Twenty One Pilots", "title": "Shy Away", "status": "generated",
        "result": {"txt_file": "song_s1.txt", "bpm": 300, "gap_ms": 0, "beat_phase_sec": 0.12,
                   "syllable_timings": [{"syllable": "ai", "start": 0, "end": 0.05}],
                   "ultrastar_content": "#TITLE:Shy Away\n#BPM:300\n#GAP:0\n: 0 1 60 ai\nE\n",
                   "audio_duration": 200},
    }
    return main


def run(coroutine):
    import asyncio
    return asyncio.run(coroutine)


def test_match_needs_an_account_then_looks_up_once(app, monkeypatch):
    assert run(app.usdb_match("s1", JsonRequest()))["status"] == "no_account"
    assert not app.sessions["s1"].get("usdb_checked")

    client = FakeClient([{"id": 3, "artist": "Twenty One Pilots", "title": "Shy Away", "views": 5}])
    monkeypatch.setattr(app, "_usdb_client", lambda: client)
    found = run(app.usdb_match("s1", JsonRequest()))
    assert found["status"] == "ok" and [m["id"] for m in found["matches"]] == [3]
    assert run(app.usdb_match("s1", JsonRequest()))["status"] == "skipped"
    assert run(app.usdb_match("s1", JsonRequest({"force": True})))["status"] == "ok"
    assert client.searches[0] == ("Twenty%One%Pilots", "Shy%Away")


def test_match_offline_tries_again_next_time(app, monkeypatch):
    class Offline(FakeClient):
        def search(self, artist="", title=""):
            raise usdb.UsdbError("Couldn't reach USDB")
    monkeypatch.setattr(app, "_usdb_client", lambda: Offline())
    assert run(app.usdb_match("s1", JsonRequest()))["status"] == "unavailable"
    assert not app.sessions["s1"].get("usdb_checked")


def test_imported_charts_are_not_looked_up(app, monkeypatch):
    app.sessions["s1"]["imported"] = True
    monkeypatch.setattr(app, "_usdb_client", lambda: FakeClient())
    assert run(app.usdb_match("s1", JsonRequest()))["status"] == "skipped"


def test_apply_replaces_the_chart_and_backs_up_the_generated_one(app, monkeypatch, tmp_path):
    from services.backup_service import list_backups
    monkeypatch.setattr(app, "_usdb_client", lambda: FakeClient(chart=USDB_CHART))
    answer = run(app.usdb_apply("s1", JsonRequest({"song_id": 3})))
    assert answer == {"status": "ok", "song_id": 3, "note_count": 2}

    session = app.sessions["s1"]
    result = session["result"]
    assert (result["bpm"], result["gap_ms"], result["beat_phase_sec"], result["pitch_method"]) == (150, 1000, 0.0, "usdb")
    assert [(t["syllable"], t["start"], t["midi_note"]) for t in result["syllable_timings"]] == [
        ("Shy", 1.0, 60), ("a~", 1.8, 62)]
    content = result["ultrastar_content"]
    assert "#ARTIST:Twenty One Pilots" in content and "#CREATOR:Charter" in content and ": 8 4 62 a~" in content
    assert "#YOUTUBE:https://www.youtube.com/watch?v=abcdefghijk" in content
    assert result["txt_file"] != "song_s1.txt" and not (tmp_path / "DOWNLOADS_DIR" / "song_s1.txt").exists()
    assert session["usdb_id"] == 3 and session["creator"] == "Charter"
    backups = list_backups(app.SESSIONS_DIR, "s1")
    assert len(backups) == 1


def test_apply_without_account(app):
    from fastapi import HTTPException
    with pytest.raises(HTTPException) as error:
        run(app.usdb_apply("s1", JsonRequest({"song_id": 3})))
    assert error.value.status_code == 400


def test_endpoints_require_the_app_origin(app):
    from fastapi import HTTPException
    for route in (app.usdb_match, app.usdb_apply):
        with pytest.raises(HTTPException) as error:
            run(route("s1", JsonRequest(origin="https://other.invalid")))
        assert error.value.status_code == 403


def test_account_is_checked_with_usdb_before_it_is_stored(app, monkeypatch, tmp_path):
    from fastapi import HTTPException
    logins = []

    def login(self):
        logins.append((self.username, self.password))
        if self.password != "right":
            raise usdb.UsdbLoginError("USDB didn't accept the username or password.")
    monkeypatch.setattr(usdb.UsdbClient, "login", login)

    with pytest.raises(HTTPException):
        run(app.set_usdb_account(JsonRequest({"username": "me", "password": "wrong"})))
    assert run(app.get_usdb_account()) == {"username": "", "configured": False, "signed_out": False}
    run(app.set_usdb_account(JsonRequest({"username": "me", "password": "right"})))
    assert run(app.get_usdb_account()) == {"username": "me", "configured": True, "signed_out": False}
    assert usdb.read_account(tmp_path / "usdb-account.json")["password"] == "right"
    run(app.set_usdb_account(JsonRequest({"username": ""})))
    assert run(app.get_usdb_account())["configured"] is False


def test_the_chart_s_times_move_with_the_recording():
    from services.ultrastar import times_moved
    assert times_moved({"GAP": "1000,5", "PREVIEWSTART": "30.5", "END": "180000"}, 1500) == {
        "GAP": "2500", "PREVIEWSTART": "32", "END": "181500"}
    assert times_moved({"GAP": "1000"}, -300) == {"GAP": "700"}


# ── The queue: USDB's chart instead of notes of the app's own ─────────────────

@pytest.fixture
def queue(tmp_path, monkeypatch):
    """The app's queue with USDB in front; `fits` is what the check of the chart says."""
    import main
    from services import chart_fit, forced_alignment
    from tests.unit.test_processing_retry import Studio
    studio = Studio(main, tmp_path, monkeypatch)
    studio.fits, studio.client = [300], FakeClient([song(3, "Singer", "Song"), song(4, "Singer", "Song")], USDB_CHART)
    studio.queue.usdb_chart = main._usdb_for_queue
    monkeypatch.setattr(main, "_usdb_client", lambda: studio.client)
    monkeypatch.setattr(forced_alignment, "Listener", lambda path: path)
    monkeypatch.setattr(chart_fit, "fit", lambda parsed, listener, language: studio.fits.pop(0))
    import librosa
    monkeypatch.setattr(librosa, "get_duration", lambda path: 200.0)
    return studio


def in_a_loop(test):
    """The queue works in the loop it was started in."""
    import functools
    return functools.wraps(test)(lambda *args, **kwargs: run(test(*args, **kwargs)))


OWN = ["lrclib", "tempo", "pitch", "align ctc", "notes", "write"]


@in_a_loop
async def test_a_new_song_gets_usdbs_chart_and_nothing_else_is_worked_out(queue):
    session = queue.add()
    assert await queue.finish() == ["separate demucs"]
    row = queue.row()
    assert (row["state"], row["draft"], row["alignment"]) == ("ready", False, "usdb")
    assert {step: row["steps"][step]["state"] for step in row["steps"]} == {
        "download": "done", "separate": "done", "lyrics": "done",
        **dict.fromkeys(("tempo", "pitch", "align", "notes", "write"), "skipped")}
    assert row["steps"]["lyrics"]["usdb"] == {"id": 3, "shift_ms": 300}
    result = session["result"]
    assert "#GAP:1300" in result["ultrastar_content"] and result["gap_ms"] == 1300
    assert result["syllable_timings"][0]["start"] == 1.3 and result["audio_duration"] == 200.0
    assert session["usdb_checked"] and session["status"] == "generated" and session["lyrics"].startswith("Shy")
    assert [each["id"] for each in queue.published] == ["song"]
    queue.restart()
    assert queue.row()["state"] == "ready"


@in_a_loop
async def test_the_next_chart_is_tried_when_the_first_is_of_another_recording(queue):
    queue.fits = [None, 0]
    session = queue.add()
    assert await queue.finish() == ["separate demucs"]
    assert session["usdb_id"] == 4 and session["result"]["gap_ms"] == 1000


@in_a_loop
async def test_without_a_chart_that_fits_the_song_is_made_as_before(queue):
    queue.fits = [None, None]
    session = queue.add()
    assert await queue.finish() == ["separate demucs", *OWN]
    assert queue.row()["draft"] and not session.get("usdb_checked")
    offered = await queue.main.usdb_match("song", JsonRequest())
    assert [(chart["id"], chart["unfit"]) for chart in offered["matches"]] == [(3, True), (4, True)]


@pytest.mark.parametrize("problem", [usdb.UsdbLoginError("no account"), usdb.UsdbError("offline"), ValueError("surprise")])
@in_a_loop
async def test_usdb_out_of_reach_does_not_stop_a_song(queue, monkeypatch, problem):
    def fail():
        raise problem
    monkeypatch.setattr(queue.main, "_usdb_client", fail)
    queue.add()
    assert await queue.finish() == ["separate demucs", *OWN]
    assert queue.row()["state"] == "ready"


@in_a_loop
async def test_a_duet_is_left_for_the_editor(queue):
    queue.client.text = "#TITLE:Song\n#ARTIST:Singer\n#BPM:150\n#GAP:0\nP1\n: 0 4 0 Hi\nP2\n: 8 4 0 You\nE\n"
    queue.add()
    assert await queue.finish() == ["separate demucs", *OWN]


@in_a_loop
async def test_what_somebody_chose_is_done_instead(queue):
    queue.add(step_settings={"notes": {"engine": "fcpe"}})
    assert await queue.finish() == ["separate demucs", *OWN]
    queue.add("other", step_settings={"lyrics": {"source": "lrclib"}})
    assert await queue.finish() == ["separate demucs", *OWN]
    queue.add("both", step_settings={"lyrics": {"source": "usdb"}, "notes": {"engine": "fcpe"}})
    assert await queue.finish() == ["separate demucs"]


@in_a_loop
async def test_notes_of_ones_own_after_usdbs(queue):
    session = queue.add()
    await queue.finish()
    plan = queue.queue.retry(session, "lyrics", {}, replace_done=True)
    assert plan["rerun"] == ["lyrics", "tempo", "pitch", "align", "notes", "write"]
    assert await queue.finish() == OWN
    assert queue.row()["draft"]
    # From the alignment on: the words of USDB's chart stay
    queue.add("again")
    queue.fits = [0]
    await queue.finish()
    plan = queue.queue.retry(queue.sessions["again"], "align", {}, replace_done=True)
    assert plan["rerun"] == ["tempo", "pitch", "align", "notes", "write"]
    assert await queue.finish() == OWN[1:]


@in_a_loop
async def test_the_aligner_is_asked_for_before_it_is_downloaded(queue, monkeypatch):
    from services.downloads import DownloadNeeded
    entry = {"id": "aligner", "name": "Aligner", "bytes": 1}

    def refuse(session, step, settings):
        if step == "align":
            raise DownloadNeeded([entry])
    monkeypatch.setattr(queue.main, "_require_downloads", refuse)
    queue.add()
    await queue.finish()
    assert queue.row()["state"] == "failed" and queue.row()["downloads"] == [entry]
