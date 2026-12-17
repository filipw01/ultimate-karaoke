"""Everything the engine fetches from the network to keep: what it is for, how large, under which licence, when.

The setup (`/api/setup/download`) covers what every song needs. The rest is fetched without asking when a choice first
needs it: another separation, another Whisper model, the word model of a song's language, the YouTube tools. An app can
show those before they happen with `needed` (`GET /api/setup/downloads`).

With `--ask-before-downloads` (`asking`) they don't happen: whatever would fetch something that isn't here raises
`DownloadNeeded` with its entries of this list, and `fetch` downloads exactly one (`GET /api/setup/downloads/{id}`).

Sizes and licences as published on 2026-12-17; "not stated" where the publisher names none. The YouTube tools and the
word models aren't pinned to a version, so their sizes can change.
"""

import hashlib
import os
import tempfile
import threading
import urllib.request
from typing import Callable, List, Optional

from utils.error_handler import ServiceError
from utils.logger import log_step

asking = False     # set by main.py from --ask-before-downloads
POLL_SEC = 1.0     # how often a download's progress is reported

# language → (Hugging Face repository, or file of PyTorch's own server; bytes; licence): WhisperX's defaults
# (whisperx/alignment.py), which tests/unit/test_downloads.py compares with the installed version.
WORD_MODELS = {
    "en": ("wav2vec2_fairseq_base_ls960_asr_ls960.pth", 377_664_473, "MIT"),
    "fr": ("wav2vec2_voxpopuli_base_10k_asr_fr.pt", 377_708_313, "CC-BY-NC-4.0"),
    "de": ("wav2vec2_voxpopuli_base_10k_asr_de.pt", 377_677_593, "CC-BY-NC-4.0"),
    "es": ("wav2vec2_voxpopuli_base_10k_asr_es.pt", 377_686_809, "CC-BY-NC-4.0"),
    "it": ("wav2vec2_voxpopuli_base_10k_asr_it.pt", 377_689_881, "CC-BY-NC-4.0"),
    "ar": ("jonatasgrosman/wav2vec2-large-xlsr-53-arabic", 1_262_142_936, "Apache-2.0"),
    "ca": ("softcatala/wav2vec2-large-xlsr-catala", 1_262_106_007, "Apache-2.0"),
    "cs": ("comodoro/wav2vec2-xls-r-300m-cs-250", 1_261_996_032, "Apache-2.0"),
    "da": ("saattrupdan/wav2vec2-xls-r-300m-ftspeech", 1_261_950_932, "other (see its page)"),
    "el": ("jonatasgrosman/wav2vec2-large-xlsr-53-greek", 1_262_101_912, "Apache-2.0"),
    "eu": ("stefan-it/wav2vec2-large-xlsr-53-basque", 1_261_934_532, "Apache-2.0"),
    "fa": ("jonatasgrosman/wav2vec2-large-xlsr-53-persian", 1_262_208_535, "Apache-2.0"),
    "fi": ("jonatasgrosman/wav2vec2-large-xlsr-53-finnish", 1_262_073_239, "Apache-2.0"),
    "gl": ("ifrz/wav2vec2-large-xlsr-galician", 1_262_071_281, "not stated"),
    "he": ("imvladikon/wav2vec2-xls-r-300m-hebrew", 1_261_938_632, "not stated"),
    "hi": ("theainerd/Wav2Vec2-large-xlsr-hindi", 1_262_069_832, "not stated"),
    "hr": ("classla/wav2vec2-xls-r-parlaspeech-hr", 1_262_012_432, "not stated"),
    "hu": ("jonatasgrosman/wav2vec2-large-xlsr-53-hungarian", 1_262_101_911, "Apache-2.0"),
    "ja": ("jonatasgrosman/wav2vec2-large-xlsr-53-japanese", 1_271_531_927, "Apache-2.0"),
    "ka": ("xsway/wav2vec2-large-xlsr-georgian", 1_262_089_623, "Apache-2.0"),
    "ko": ("kresnik/wav2vec2-large-xlsr-korean", 1_266_747_952, "Apache-2.0"),
    "lv": ("jimregan/wav2vec2-large-xlsr-latvian-cv", 1_261_963_232, "Apache-2.0"),
    "ml": ("gvs/wav2vec2-large-xlsr-malayalam", 1_262_245_399, "Apache-2.0"),
    "nl": ("jonatasgrosman/wav2vec2-large-xlsr-53-dutch", 1_262_093_720, "Apache-2.0"),
    "nn": ("NbAiLab/nb-wav2vec2-1b-nynorsk", 3_850_265_160, "Apache-2.0"),
    "no": ("NbAiLab/nb-wav2vec2-1b-bokmaal-v2", 3_850_301_028, "Apache-2.0"),
    "pl": ("jonatasgrosman/wav2vec2-large-xlsr-53-polish", 1_262_097_815, "Apache-2.0"),
    "pt": ("jonatasgrosman/wav2vec2-large-xlsr-53-portuguese", 1_262_122_456, "Apache-2.0"),
    "ro": ("gigant/romanian-wav2vec2", 1_261_955_032, "Apache-2.0"),
    "ru": ("jonatasgrosman/wav2vec2-large-xlsr-53-russian", 1_262_093_719, "Apache-2.0"),
    "sk": ("comodoro/wav2vec2-xls-r-300m-sk-cv8", 1_262_124_593, "Apache-2.0"),
    "sl": ("anton-l/wav2vec2-large-xlsr-53-slovenian", 1_262_060_951, "Apache-2.0"),
    "sv": ("KBLab/wav2vec2-large-voxrex-swedish", 1_261_996_032, "CC0-1.0"),
    "te": ("anuragshas/wav2vec2-large-xlsr-53-telugu", 1_262_204_439, "Apache-2.0"),
    "tl": ("Khalsuu/filipino-wav2vec2-l-xls-r-300m-official", 1_262_050_737, "Apache-2.0"),
    "tr": ("mpoyraz/wav2vec2-xls-r-300m-cv7-turkish", 1_262_079_473, "CC-BY-4.0"),
    "uk": ("Yehor/wav2vec2-xls-r-300m-uk-with-small-lm", 1_261_971_432, "Apache-2.0"),
    "ur": ("kingabzpro/wav2vec2-large-xls-r-300m-Urdu", 1_262_041_132, "Apache-2.0"),
    "vi": ("nguyenvulebinh/wav2vec2-base-vi-vlsp2020", 384_987_309, "CC-BY-NC-4.0"),
    "zh": ("jonatasgrosman/wav2vec2-large-xlsr-53-chinese-zh-cn", 1_276_296_151, "Apache-2.0"),
}

# The word models published as safetensors, which is what gets loaded then; the others as pytorch_model.bin
SAFETENSORS = {"cs", "da", "eu", "he", "hi", "hr", "ko", "lv", "nn", "no", "ro", "sv", "uk", "ur"}

# Whisper model → bytes for WhisperX (Systran/faster-whisper-…), and of the original Whisper that steps in when
# WhisperX fails
WHISPER = {"small": (483_546_902, 483_617_219), "medium": (1_527_906_378, 1_528_008_539),
           "large-v3": (3_087_284_237, 3_087_371_615)}
WHISPER_OF_PRESET = {"fast": "small", "balanced": "medium", "large-v3": "large-v3"}   # main._resolve_transcribe_model_name


class DownloadNeeded(ServiceError):
    """The engine was told to ask first, and this isn't here. `downloads`: the entries of the list."""

    def __init__(self, entries: List[dict]):
        names = ", ".join(f"{entry['name']} ({_size(entry['bytes'])})" for entry in entries)
        super().__init__("Something has to be downloaded first", f"To go on, this has to be downloaded first: {names}.", 409)
        self.downloads = entries


class Cancelled(Exception):
    pass


def _size(size: int) -> str:
    return f"{size / 1e9:.1f} GB" if size >= 1e9 else f"{max(1, round(size / 1e6))} MB"


def require(entries: Callable[[], List[Optional[dict]]]) -> None:
    """Called before something that would download these. Raises DownloadNeeded when the engine asks first and one isn't
    here; otherwise it doesn't even look."""
    missing = [entry for entry in entries() if entry and not entry["installed"]] if asking else []
    if missing:
        raise DownloadNeeded(missing)


def _hf_hub() -> str:
    try:
        from huggingface_hub.constants import HF_HUB_CACHE
        return HF_HUB_CACHE
    except ImportError:
        return os.path.expanduser("~/.cache/huggingface/hub")


def _torch_file(name: str) -> str:
    return os.path.join(os.environ.get("TORCH_HOME") or os.path.expanduser("~/.cache/torch"), "hub", "checkpoints", name)


def _in_hf_cache(repo: str, at_least: int) -> bool:
    """A finished download: the model file is in a snapshot (an unfinished one is only in blobs/)."""
    snapshots = os.path.join(_hf_hub(), "models--" + repo.replace("/", "--"), "snapshots")
    for folder, _, names in os.walk(snapshots):
        for name in names:
            path = os.path.join(folder, name)
            if os.path.isfile(path) and os.path.getsize(path) >= at_least:
                return True
    return False


def _entry(id: str, name: str, used_for: str, source: str, size: int, licence: str, installed: bool, setup: bool = False) -> dict:
    return {"id": id, "name": name, "used_for": used_for, "source": source, "bytes": size, "licence": licence,
            "non_commercial": "-NC" in licence, "in_setup": setup, "installed": installed}


def word_model(language: str) -> Optional[dict]:
    """The word model for lyrics from Whisper in a language, None when WhisperX has none (then there are no word times)."""
    known = WORD_MODELS.get(language)
    if not known:
        return None
    name, size, licence = known
    hugging_face = "/" in name
    return _entry(f"words-{language}", name, "Times of the words Whisper hears, per language (WhisperX)",
                  f"https://huggingface.co/{name}" if hugging_face else f"https://download.pytorch.org/torchaudio/models/{name}",
                  size, licence, _in_hf_cache(name, size // 2) if hugging_face else os.path.isfile(_torch_file(name)),
                  setup=language == "en")


def whisper(preset: str) -> dict:
    return whisper_model(WHISPER_OF_PRESET[preset])


def whisper_model(model: str) -> dict:
    repo, size = f"Systran/faster-whisper-{model}", WHISPER[model][0]
    return _entry(f"whisper-{model}", repo, "Lyrics from the vocals (Whisper)", f"https://huggingface.co/{repo}", size, "MIT",
                  _in_hf_cache(repo, size // 2), setup=model == "medium")


def sentence_data() -> dict:
    found = False
    try:
        import nltk
        nltk.data.find("tokenizers/punkt_tab/english/")
        found = True
    except (ImportError, LookupError, OSError):
        pass
    return _entry("punkt_tab", "NLTK punkt_tab", "Sentence ends in what Whisper hears; WhisperX fetches it with the first lyrics",
                  "https://raw.githubusercontent.com/nltk/nltk_data/gh-pages/packages/tokenizers/punkt_tab.zip",
                  4_319_076, "not stated", found)


def roformer(models_dir: str) -> dict:
    from services import roformer_separation as rs
    return _entry("roformer", "Mel-Band RoFormer vocals (Kimberley Jensen, ONNX by audiojs)", "The better, slower separation",
                  rs.MODEL_URL, rs.MODEL_BYTES, "MIT", rs.is_downloaded(models_dir))


def youtube_tools(tools_dir: str) -> List[dict]:
    from services.download_tools import Tools
    tools = Tools(tools_dir)
    used_for = "YouTube search, downloads and subtitles. Always the latest version, fetched again when a download fails"
    return [_entry("yt-dlp", "yt-dlp", used_for, "https://github.com/yt-dlp/yt-dlp/releases/latest", 41_508_826,
                   "GPL-3.0-or-later", bool(tools.installed("yt-dlp"))),
            _entry("quickjs", "QuickJS-ng", used_for, "https://github.com/quickjs-ng/quickjs/releases/latest", 2_534_024,
                   "MIT", bool(tools.installed("quickjs")))]


def demucs() -> dict:
    name = "955717e8-8726e21a.th"
    return _entry("demucs", "Demucs v4 (htdemucs)", "Separates voice and music",
                  f"https://dl.fbaipublicfiles.com/demucs/hybrid_transformer/{name}", 84_141_911, "MIT",
                  os.path.isfile(_torch_file(name)), setup=True)


def aligner() -> dict:
    from services import forced_alignment as fa
    from services.model_mirror import MODEL_REPO
    return _entry("aligner", "Tune Studio aligner", "Times of the syllables", f"https://huggingface.co/{MODEL_REPO}",
                  fa.SUNG_MODEL["bytes"], "CC-BY-NC-4.0", fa.is_model_downloaded(), setup=True)


def fcpe() -> dict:
    from services import pitch_detection as pitch
    from services.model_mirror import MODEL_REPO
    return _entry("fcpe", "FCPE", "Pitch of the voice", f"https://huggingface.co/{MODEL_REPO}", pitch.FCPE_MODEL["bytes"],
                  "MIT", pitch.fcpe_model_downloaded(), setup=True)


def require_mirrored(model: dict) -> None:
    """For services/model_mirror.py, which has only these two."""
    require(lambda: [fcpe() if "fcpe" in model["path"] else aligner()])


def game(models_dir: str) -> dict:
    from services import game_notes
    return _entry("game", f"GAME {game_notes.MODEL_VERSION}", "The sung notes", game_notes.MODEL_URL, 361_619_205,
                  "CC-BY-NC-SA-4.0", game_notes.is_downloaded(models_dir), setup=True)


def setup(models_dir: str) -> List[dict]:
    """What the setup downloads: every song with the default settings needs it."""
    return [demucs(), whisper("balanced"), word_model("en"), aligner(), fcpe(), game(models_dir)]


def everything(models_dir: str, tools_dir: str) -> List[dict]:
    """The whole list, each thing once."""
    return (setup(models_dir) + [roformer(models_dir), whisper("fast"), whisper("large-v3"), sentence_data()]
            + youtube_tools(tools_dir) + [word_model(language) for language in WORD_MODELS if language != "en"])


def for_step(step: str, settings: dict, languages: List[str], models_dir: str, tools_dir: str) -> List[dict]:
    """What a step uses with its settings (services/pipeline_steps.py, with the defaults filled in)."""
    def words(codes):
        return [sentence_data()] + [model for model in map(word_model, codes) if model]
    if step == "download":
        return youtube_tools(tools_dir)
    if step == "separate":
        return [roformer(models_dir) if settings["engine"] == "roformer" else demucs()]
    if step == "lyrics" and settings["source"] == "youtube":
        return youtube_tools(tools_dir)
    if step == "lyrics" and settings["source"] == "whisper":
        return [whisper(settings.get("model") or "balanced")] + (words(languages) if settings.get("word_times") is not False else [])
    if step == "pitch" and settings["engine"] != "pyin":
        return [fcpe()]
    if step == "align" and settings["engine"] == "ctc":
        return [aligner()]
    if step == "align" and settings["engine"] == "legacy":   # transcribes in the first language
        return [whisper("balanced")] + words(languages[:1])
    if step == "notes" and settings["engine"] == "game":
        return [game(models_dir)]
    return []


def needed(models_dir: str, tools_dir: str, languages: List[str], settings: dict, youtube: bool = False) -> List[dict]:
    """What a song with these settings ({step: {setting: value}}, with the defaults filled in) uses besides the setup,
    which comes first: to show what isn't `installed` before it starts. `youtube`: its audio comes from a YouTube link."""
    out = setup(models_dir)
    for step, own in settings.items():
        out += for_step(step, own, languages, models_dir, tools_dir)
    if youtube:
        out += youtube_tools(tools_dir)
    return list({entry["id"]: entry for entry in out}.values())


# ── downloading one of them ─────────────────────────────────
_running: dict = {}          # id → its Download: a second request for the same thing follows the first
_running_lock = threading.Lock()


class Download:
    """One entry being downloaded, in a thread of its own."""

    def __init__(self, entry: dict, how: Callable):
        self.id, self.total = entry["id"], entry["bytes"]
        self.done = 0
        self.error: Optional[Exception] = None
        self.followers = 0
        self._cancelled = threading.Event()
        self.finished = threading.Event()
        threading.Thread(target=self._run, args=(how,), name=f"download-{self.id}", daemon=True).start()

    def _run(self, how: Callable) -> None:
        log_step("DOWNLOAD", f"{self.id}: started")
        try:
            how(self._progress)
            log_step("DOWNLOAD", f"{self.id}: done")
        except Exception as error:
            self.error = error
            log_step("DOWNLOAD", f"{self.id}: {type(error).__name__}: {error}")
        finally:
            with _running_lock:
                _running.pop(self.id, None)
            self.finished.set()

    def _progress(self, done: int, total: int = 0) -> None:
        self.done, self.total = done, total or self.total
        if self._cancelled.is_set():
            raise Cancelled("It was stopped.")

    @property
    def percent(self) -> int:
        return min(99, int(self.done * 100 / max(1, self.total)))

    def follow(self) -> "Download":
        self.followers += 1
        self._cancelled.clear()
        return self

    def leave(self) -> None:
        """A follower goes. With the last one it is cancelled, where that can be done (not for Hugging Face: those go on,
        and the next request follows them)."""
        self.followers -= 1
        if self.followers <= 0:
            self._cancelled.set()


def start(id: str, models_dir: str, tools_dir: str) -> Optional[Download]:
    """Download this entry, or follow it when it is being downloaded. None when it is here already. KeyError when the list
    has no such entry."""
    how = _how(id, models_dir, tools_dir)
    with _running_lock:
        if id not in _running:
            entry = find(id, models_dir, tools_dir)
            if entry["installed"]:
                return None
            _running[id] = Download(entry, how)
        return _running[id].follow()


def find(id: str, models_dir: str, tools_dir: str) -> dict:
    return next((entry for entry in everything(models_dir, tools_dir) if entry["id"] == id), None) or _unknown(id)


def _unknown(id: str):
    raise KeyError(id)


def _how(id: str, models_dir: str, tools_dir: str) -> Callable:
    """The function that downloads an entry; it is given on_progress(done, total)."""
    from services import forced_alignment, game_notes, pitch_detection, roformer_separation
    from services.download_tools import Tools
    from services.model_mirror import MODEL_REPO
    if id.startswith("words-") and id[6:] in WORD_MODELS:
        language = id[6:]
        name, _, _ = WORD_MODELS[language]
        if "/" in name:
            return lambda on_progress: _watched(name, lambda: _fetch_word_model(language), on_progress)
        return lambda on_progress: _fetch_file(word_model(language)["source"], _torch_file(name), on_progress)
    if id.startswith("whisper-") and id[8:] in WHISPER:
        repo = f"Systran/faster-whisper-{id[8:]}"
        return lambda on_progress: _watched(repo, lambda: _fetch_whisper(repo), on_progress)
    return {
        "demucs": lambda on_progress: _fetch_file(demucs()["source"], _torch_file("955717e8-8726e21a.th"), on_progress, "8726e21a"),
        "aligner": lambda on_progress: _watched(MODEL_REPO, forced_alignment.download_model, on_progress),
        "fcpe": lambda on_progress: _watched(MODEL_REPO, pitch_detection.download_fcpe_model, on_progress),
        "game": lambda on_progress: game_notes.download(models_dir, on_progress),
        "roformer": lambda on_progress: roformer_separation.download(models_dir, on_progress),
        "punkt_tab": _fetch_sentence_data,
        "yt-dlp": lambda on_progress: Tools(tools_dir).ensure("yt-dlp", on_progress=on_progress),
        "quickjs": lambda on_progress: Tools(tools_dir).ensure("quickjs", on_progress=on_progress),
    }.get(id) or _unknown(id)


def _fetch_file(url: str, target: str, on_progress: Callable[[int, int], None], sha256: str = "") -> None:
    """`url` as `target`, which is only there when it is complete. `sha256`: how its checksum must begin."""
    os.makedirs(os.path.dirname(target), exist_ok=True)
    handle, pending = tempfile.mkstemp(dir=os.path.dirname(target), suffix=".partial")
    try:
        digest, done = hashlib.sha256(), 0
        with os.fdopen(handle, "wb") as out, urllib.request.urlopen(url, timeout=60) as answer:
            total = int(answer.headers.get("Content-Length") or 0)
            while block := answer.read(1 << 20):
                out.write(block)
                digest.update(block)
                done += len(block)
                on_progress(done, total)
        if total and done != total:
            raise RuntimeError("The download was cut off. Try again.")
        if not digest.hexdigest().startswith(sha256):
            raise RuntimeError("The download is damaged (checksum mismatch). Try again.")
        os.chmod(pending, 0o644)
        os.replace(pending, target)
    finally:
        if os.path.exists(pending):
            os.remove(pending)


def _watched(repo: str, work: Callable, on_progress: Callable[[int, int], None]) -> None:
    """Hugging Face's own download, followed by the size of what it has written."""
    blobs = os.path.join(_hf_hub(), "models--" + repo.replace("/", "--"), "blobs")

    def size():
        try:
            return sum(entry.stat().st_size for entry in os.scandir(blobs))
        except OSError:
            return 0
    before, over = size(), threading.Event()

    def watch():
        while not over.wait(POLL_SEC):
            try:
                on_progress(max(0, size() - before), 0)
            except Cancelled:   # can't be stopped; it goes on for the next one who asks
                pass
    threading.Thread(target=watch, daemon=True).start()
    try:
        work()
    finally:
        over.set()


def _fetch_whisper(repo: str) -> None:
    from huggingface_hub import snapshot_download
    snapshot_download(repo, allow_patterns=["config.json", "preprocessor_config.json", "model.bin", "tokenizer.json",
                                            "vocabulary.*"])   # what faster-whisper asks for


def _fetch_word_model(language: str) -> None:
    """What loading it would fetch: the weights and the small files, not its language model or training files."""
    from huggingface_hub import snapshot_download
    weights = "model.safetensors" if language in SAFETENSORS else "pytorch_model.bin"
    snapshot_download(WORD_MODELS[language][0], allow_patterns=["*.json", weights], ignore_patterns=["language_model/*"])


def _fetch_sentence_data(on_progress: Callable[[int, int], None]) -> None:
    """Put where NLTK itself would. Not with its downloader, which refuses to work behind a proxy and has no progress."""
    import zipfile
    from nltk.downloader import Downloader
    folder = os.path.join(Downloader().default_download_dir(), "tokenizers")
    archive = os.path.join(folder, "punkt_tab.zip")
    _fetch_file(sentence_data()["source"], archive, on_progress)
    with zipfile.ZipFile(archive) as z:
        z.extractall(folder)
