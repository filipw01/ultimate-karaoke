"""Write game-ready song files without running media conversions on every chart edit."""

import asyncio
import hashlib
import json
import re
import subprocess
import tempfile
from pathlib import Path
from threading import Event

from services.audio_export import AUDIO_FORMATS, audio_for_export
from services.library_chart import fingerprint, keep_original, tag_values, update_chart
from services.lyrics_search import normalize
from services.song_export import export_file
from services.song_library import chart_file
from services.ultrastar import format_for_download
from services.youtube import VIDEO_HEIGHTS, video_id
from utils.app_paths import user_data_dir

# The file with the session's id in each song folder the engine makes. Folders made before 2026-12-24 have it under the
# second name, and keep it.
SESSION_FILES = (".ultimate-karaoke", ".ultrastar-creator")

DEFAULT_SETTINGS = {"folder": "", "video_height": 720, "audio_format": "mp3"}

_MEDIA = {
    "MP3": ("original_audio", ""),
    "VOCALS": ("vocal_audio", " [VOC]"),
    "INSTRUMENTAL": ("instrumental_audio", " [INSTR]"),
    "COVER": ("cover_file", " [CO]"),
    "BACKGROUND": ("bgimage_file", " [BG]"),
}


def read_settings(path):
    try:
        return {**DEFAULT_SETTINGS, **json.loads(Path(path).read_text(encoding="utf-8"))}
    except (OSError, ValueError, TypeError):
        return DEFAULT_SETTINGS.copy()


def write_settings(path, values):
    folder = str(values.get("folder") or "").strip()
    if folder:
        folder_path = Path(folder).expanduser()
        if not folder_path.is_absolute() or not folder_path.is_dir():
            raise ValueError("Choose an existing folder for your songs.")
        folder = str(folder_path.resolve())
    height = values.get("video_height", DEFAULT_SETTINGS["video_height"])
    fmt = values.get("audio_format", DEFAULT_SETTINGS["audio_format"])
    if height not in VIDEO_HEIGHTS or fmt not in AUDIO_FORMATS:
        raise ValueError("Choose a supported video quality and audio format.")
    settings = {"folder": folder, "video_height": height, "audio_format": fmt}
    export_file(str(path), json.dumps(settings).encode())
    return settings


def output_folder(root, stem, session_id, previous=None, library_chart=None):
    root = Path(root).expanduser().resolve()
    if not root.is_dir():
        raise ValueError("The songs folder is unavailable. Choose a songs library folder.")
    if library_chart:
        chart = Path(library_chart).resolve()
        if not chart.is_file() or not chart.is_relative_to(root):
            raise ValueError("The chart is outside the selected songs library. Choose its parent library folder.")
        target = chart.parent
        if previous and Path(previous).resolve() != target:
            raise ValueError("The song's output folder changed. Reopen the chart from the songs library.")
        return target
    if previous:
        target = Path(previous)
        marker = next((path for path in map(target.joinpath, SESSION_FILES) if path.exists()), target / SESSION_FILES[0])
        if target.is_symlink() or marker.is_symlink() or not marker.is_file() or marker.read_text() != session_id:
            raise ValueError("The song's output folder was moved or changed. Restore it to resume autosaving.")
        return target
    # Existing folders may be unrelated songs. Reserve a new one without overwriting them.
    number = 1
    while True:
        target = root / (stem if number == 1 else f"{stem} ({number})")
        try:
            target.mkdir()
        except FileExistsError:
            number += 1
            continue
        (target / SESSION_FILES[0]).write_text(session_id)
        return target


def source_signature(path):
    info = Path(path).stat()
    return [str(path), info.st_size, info.st_mtime_ns]


def remember_library_media(session, directory, sources):
    """Which file of a library song's folder each of the session's copies was made from, and all files that were there:
    the autosave refers to the first while the copy is unchanged, and never replaces or removes any of them."""
    directory = Path(directory)
    session["library_media"] = {**session.get("library_media", {}), **{
        key: {"name": Path(source).relative_to(directory).as_posix(), "signature": source_signature(session[key])}
        for key, source in sources.items() if session.get(key) and Path(session[key]).is_file()}}
    if "library_files" not in session:
        output = session.get("song_output", {})   # a session from before this record: the app's files are known
        own = {asset["name"] for asset in [*output.get("media", {}).values(), output.get("video", {})] if asset}
        own.add(output.get("obsolete_video"))
        session["library_files"] = sorted(p.name for p in directory.iterdir() if p.is_file() and p.name not in own)


def library_original(directory, session, key):
    """The name of the library song's own file for `key`, if the session still has what was opened."""
    known = session.get("library_media", {}).get(key)
    path = session.get(key)
    if known and path and Path(path).is_file() and source_signature(path) == known["signature"] \
            and (directory / known["name"]).is_file():
        return known["name"]
    return None


def library_state(session, settings=None):
    """What the files in a library song's folder depend on. While it is what it was when the song was opened or last
    saved, there is nothing to save: writing the chart again would still change it (encoding, line ends, the order of
    its headers, headers the app doesn't know). `settings` count once the app has files of its own there."""
    directory = Path(session["library_chart"]).parent
    files = []
    for key in [*(key for key, _ in _MEDIA.values()), "video_file"]:
        path = session.get(key)
        files.append(library_original(directory, session, key)
                     or (source_signature(path) if path and Path(path).is_file() else None))
    output = session.get("song_output")
    content = (session.get("result") or {}).get("ultrastar_content") or ""
    return [hashlib.sha256(content.encode()).hexdigest(), files, bool(session.get("song_video_excluded")),
            session.get("song_video_url") or "", session.get("video_gap") or 0,
            [settings["audio_format"], settings["video_height"], output.get("video")] if output and settings else None]


def is_library_file(session, name):
    """Whether the file was in the library song's folder before the app wrote there (in any case: SONG.MP3 is song.mp3
    on Windows and macOS)."""
    return name.casefold() in {known.casefold() for known in session.get("library_files", [])}


def free_name(session, stem, suffix):
    name, number = f"{stem}{suffix}", 1
    while is_library_file(session, name):
        number += 1
        name = f"{stem} ({number}){suffix}"
    return name


def sync_media(directory, stem, session, saved, audio_format, ffmpeg):
    media = {}
    for tag, (key, label) in _MEDIA.items():
        path = session.get(key)
        if not path or not Path(path).is_file():
            continue
        original = library_original(directory, session, key)
        if original:
            media[tag] = {"name": original}
            continue
        audio = tag in {"MP3", "VOCALS", "INSTRUMENTAL"}
        signature = [*source_signature(path), audio_format if audio else None]
        old = saved.get(tag, {})
        if old.get("signature") == signature and (directory / old["name"]).is_file():
            media[tag] = old
            continue
        source, temporary = audio_for_export(path, audio_format, ffmpeg) if audio else (path, False)
        name = free_name(session, f"{stem}{label}", Path(source).suffix.lower())
        try:
            export_file(str(directory / name), source)
        finally:
            if temporary:
                Path(source).unlink(missing_ok=True)
        media[tag] = {"name": name, "signature": signature}
    return media


def write_chart(directory, stem, content, media, include_video):
    owned = {*_MEDIA, "AUDIO", "VIDEO"}
    if not include_video or "VIDEO" not in media:
        owned.add("VIDEOGAP")
    game_chart = format_for_download(content)
    lines = [line for line in game_chart.splitlines()
             if not (line.startswith("#") and line[1:].partition(":")[0].upper() in owned)]
    if "MP3" not in media and "VOCALS" in media:
        media = {**media, "MP3": media["VOCALS"]}
    first_note = next((i for i, line in enumerate(lines) if not line.startswith("#")), len(lines))
    lines[first_note:first_note] = [f"#{tag}:{asset['name']}" for tag, asset in media.items()]
    text = "\r\n".join(lines) + "\r\n"
    path = directory / f"{stem}.txt"
    data = text.encode("utf-8")
    if not path.is_file() or path.read_bytes() != data:
        export_file(str(path), data)
    return str(path)


def library_tags(session, chart, media, include_video):
    """What a save changes about the files a library chart names: {tag: name, or None to take it out}. A tag whose file is
    still the one it was opened with, or whose file the app couldn't read, isn't in it and stays."""
    directory = chart.parent
    old = tag_values(chart.read_bytes())
    tags = {}
    for tag, (key, _) in _MEDIA.items():
        written = [name for name in ("MP3", "AUDIO") if name in old] if tag == "MP3" else [tag]
        name = media.get(tag, {}).get("name")
        if name:
            current = old.get("AUDIO") or old.get("MP3") if tag == "MP3" else old.get(tag)
            untagged = not current and library_original(directory, session, key)   # found by its name
            if not untagged and chart_file(directory, current or "") != chart_file(directory, name):
                tags.update(dict.fromkeys(written or ["MP3"], name))
        elif not session.get(key) and (key in session.get("library_media", {})
                                       or tag in session.get("song_output", {}).get("media", {})):
            tags.update(dict.fromkeys(written, None))   # it was there and the user removed it
    if not include_video:
        return {**tags, "VIDEO": None, "VIDEOGAP": None}
    if "VIDEO" in media and chart_file(directory, old.get("VIDEO", "")) != chart_file(directory, media["VIDEO"]["name"]):
        tags["VIDEO"] = media["VIDEO"]["name"]
    try:
        old_gap = float(old.get("VIDEOGAP", "").replace(",", ".") or 0)
    except ValueError:
        old_gap = 0
    gap = session.get("video_gap") or 0
    if gap != old_gap:
        tags["VIDEOGAP"] = gap or None
    return tags


def write_library_chart(session, chart, content, media, include_video, originals):
    """Save a library song into its own file (services/library_chart.py)."""
    chart = Path(chart)
    before = chart.read_bytes()
    after = update_chart(before, content, library_tags(session, chart, media, include_video),
                         session.get("library_removed_tags") or ())
    if after != before:
        if fingerprint(before) != session.get("library_written"):
            keep_original(originals, chart, before)
        export_file(str(chart), after)
        session["library_written"] = fingerprint(after)
    return str(chart)


def find_video(youtube, artist, title):
    if not artist or not title:
        raise ValueError("Enter the artist and title or set a video link.")
    wanted = normalize(artist), normalize(title)
    videos = youtube.search(f"{artist} {title} official music video"[:200])
    fallback = None
    for video in videos:
        song = video["song"]
        if (normalize(song["artist"]), normalize(song["title"])) != wanted:
            continue
        vid = video_id(video["url"])
        if re.search(r"\bofficial (?:music )?video\b", video["title"], re.IGNORECASE):
            return vid
        if not re.search(r"\b(?:lyric(?:s)?(?: video)?|official audio|audio only)\b", video["title"], re.IGNORECASE):
            fallback = fallback or vid
    if fallback:
        return fallback
    raise ValueError("No matching music video found. Set a YouTube video link in Song files.")


def prepare_video(youtube_factory, ffmpeg, settings, session, work_dir, cancelled):
    height = settings["video_height"]
    local = session.get("video_file")
    override = session.get("song_video_url")
    if local and Path(local).is_file() and not override and not session.get("video_source"):
        video = Path(work_dir, "video.mp4")
        result = subprocess.run(
            [ffmpeg or "ffmpeg", "-y", "-i", local, "-map", "0:v:0", "-map", "0:a:0?",
             "-vf", f"scale=-2:trunc(min(ih\\,{height})/2)*2", "-c:v", "libx264", "-crf", "24", "-pix_fmt", "yuv420p",
             "-c:a", "aac", "-b:a", "128k", str(video)],
            capture_output=True, timeout=600,
        )
        if result.returncode:
            raise ValueError("Couldn't prepare the local video at the preferred quality.")
        return str(video)
    youtube = youtube_factory()
    vid = video_id(override or session.get("youtube_url") or "")
    vid = vid or find_video(youtube, session.get("artist"), session.get("title"))
    return youtube.download_video(vid, str(work_dir), cancelled=cancelled, max_height=height)


def video_spec(session, settings):
    if session.get("song_video_excluded"):
        return None
    local = session.get("video_file")
    url = session.get("song_video_url") or session.get("youtube_url")
    height = settings["video_height"]
    if local and Path(local).is_file() and not session.get("song_video_url") and not session.get("video_source"):
        return [height, "local", *source_signature(local)]
    return [height, "youtube", video_id(url)] if url else [height, "search", session.get("artist"), session.get("title")]


class SongAutosave:
    def __init__(self, settings, persist, song_name, youtube, ffmpeg, originals=None):
        self.settings = settings
        self.persist = persist
        self.song_name = song_name
        self.youtube = youtube
        self.ffmpeg = ffmpeg
        self.originals = originals or (lambda: user_data_dir() / "library-originals")
        self.jobs = {}

    def status(self, session):
        job = self.jobs.get(session["id"], {})
        output = session.get("song_output", {})
        return {"path": output.get("path"), "saving": bool(job.get("writer")),
                "error": session.get("autosave_error"), "video_status": job.get("video_status"),
                "include_video": not session.get("song_video_excluded"),
                "video_url": session.get("song_video_url") or "",
                "video_gap": session.get("video_gap") or 0}

    def schedule(self, session, *, retry_video=False):
        if not (session.get("result") or {}).get("ultrastar_content"):
            return
        sid = session["id"]
        job = self.jobs.setdefault(sid, {})
        job["dirty"] = True
        if retry_video:
            job.pop("failed_video", None)
            job["asked"] = job["video_wanted"] = True
        if not job.get("writer"):
            job["writer"] = asyncio.create_task(self._save(session, job))

    async def settle(self, session):
        """Wait until nothing is being written for the song, and stop a video that is on its way."""
        job = self.jobs.get(session["id"], {})
        while job.get("writer") or job.get("video_job"):
            if job.get("video_job"):
                job["video_job"][1].set()
            await asyncio.sleep(.02)
        self.jobs.pop(session["id"], None)

    async def _save(self, session, job):
        try:
            while job.pop("dirty", False):
                try:
                    await self._write(session, job, self.settings())
                    error = None
                except Exception as exc:
                    error = str(exc) or type(exc).__name__
                if error != session.get("autosave_error"):   # kept with the session: the queue's list shows it
                    session["autosave_error"] = error
                    self.persist(session["id"])
        finally:
            job.pop("writer", None)

    async def _write(self, session, job, settings):
        output = session.get("song_output", {})
        library_chart = session.get("library_chart")
        # A library song belongs in the folder it was opened from, which needn't be the app's songs folder.
        root = (library_chart and session.get("library_folder")) or settings["folder"]
        if not root and not output.get("directory"):
            return
        stem = output.get("stem") or (Path(library_chart).stem if library_chart else self.song_name(session))
        directory = output_folder(root, stem, session["id"], output.get("directory"),
                                  library_chart)
        if library_chart and "library_files" not in session:
            remember_library_media(session, directory, {})
        asked = job.pop("asked", False)
        if library_chart and not asked and session.get("library_state") == library_state(session, settings):
            return
        if not output:
            output = session["song_output"] = {"directory": str(directory), "stem": stem}
            self.persist(session["id"])
        previous = output.get("media", {})
        media = await asyncio.to_thread(sync_media, directory, stem, dict(session), previous,
                                        settings["audio_format"], self.ffmpeg())
        spec = video_spec(session, settings)
        video = output.get("video", {})
        if spec is not None and video.get("spec") == spec and (directory / video["name"]).is_file():
            media["VIDEO"] = video
            job["video_status"] = "Video saved"
        original = library_original(directory, session, "video_file") if spec and spec[1] == "local" else None
        if original:
            media["VIDEO"] = {"name": original}
            job["video_status"] = "Video saved"
        content = session["result"]["ultrastar_content"]
        if library_chart:
            output["path"] = await asyncio.to_thread(write_library_chart, session, library_chart, content, media,
                                                     spec is not None, self.originals())
        else:
            # Video timing comes from the current song options, including changes made between chart edits.
            content = "\n".join(line for line in content.splitlines() if not line.upper().startswith("#VIDEOGAP:"))
            if "VIDEO" in media and session.get("video_gap"):
                content = f"#VIDEOGAP:{session['video_gap']}\n" + content
            output["path"] = await asyncio.to_thread(write_chart, directory, stem, content, media, spec is not None)
        output["media"] = {tag: value for tag, value in media.items() if tag != "VIDEO"}
        self.persist(session["id"])
        # Remove obsolete app-owned files only after publishing the new chart.
        names = {asset["name"] for asset in media.values()}
        for entry in previous.values():
            if entry["name"] not in names and not is_library_file(session, entry["name"]):
                (directory / entry["name"]).unlink(missing_ok=True)
        obsolete = output.pop("obsolete_video", None)
        if obsolete and obsolete not in names:
            (directory / obsolete).unlink(missing_ok=True)
        if spec is None:
            job["video_status"] = "Video excluded"
            if video:
                (directory / video["name"]).unlink(missing_ok=True)
                output.pop("video", None)
                self.persist(session["id"])
        active = job.get("video_job")
        if active and active[0] != spec:
            active[1].set()
        # The folder of a library song gets a video only when the user asked for one, here or in an earlier run
        wanted = (not library_chart or job.get("video_wanted") or session.get("song_video_url") or video
                  or (spec and spec[1] == "local"))
        if wanted and spec is not None and "VIDEO" not in media and not active and job.get("failed_video") != spec:
            cancelled = Event()
            job["video_status"] = "Preparing video…"
            job["video_job"] = (spec, cancelled)
            asyncio.create_task(self._video(session, job, directory, stem, settings, spec, cancelled))
        if library_chart:   # with a video on its way there is more to save
            session["library_state"] = None if job.get("video_job") else library_state(session, settings)
            self.persist(session["id"])

    async def _video(self, session, job, directory, stem, settings, spec, cancelled):
        try:
            with tempfile.TemporaryDirectory(prefix="ust-video-") as work:
                source = await asyncio.to_thread(prepare_video, self.youtube, self.ffmpeg(), settings,
                                                 dict(session), work, cancelled)
                if cancelled.is_set() or spec != video_spec(session, self.settings()):
                    return
                name = free_name(session, stem, Path(source).suffix.lower())
                output = session["song_output"]
                previous = output.get("video", {})
                # Publish a file of the new quality before switching the chart's reference.
                await asyncio.to_thread(export_file, str(directory / name), source)
                output["video"] = {"spec": spec, "name": name}
                if previous.get("name") and previous["name"] != name:
                    output["obsolete_video"] = previous["name"]
                self.persist(session["id"])
        except Exception as error:
            if not cancelled.is_set():
                job["failed_video"] = spec
                job["video_status"] = str(error)
        finally:
            job.pop("video_job", None)
            self.schedule(session)
