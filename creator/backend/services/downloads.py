"""Everything the engine fetches from the network to keep: what it is for, how large, under which licence, when.

The setup (`/api/setup/download`) covers what every song needs. The rest is fetched without asking when a choice first
needs it: another separation, another Whisper model, the word model of a song's language, the YouTube tools. An app can
show those before they happen with `needed` (`GET /api/setup/downloads`). Nothing here downloads or loads anything.

Sizes and licences as published on 2026-12-17; "not stated" where the publisher names none. The YouTube tools and the
word models aren't pinned to a version, so their sizes can change.
"""

import os
from typing import List, Optional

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

# Whisper model → bytes for WhisperX (Systran/faster-whisper-…), and of the original Whisper that steps in when
# WhisperX fails
WHISPER = {"small": (483_546_902, 483_617_219), "medium": (1_527_906_378, 1_528_008_539),
           "large-v3": (3_087_284_237, 3_087_371_615)}
WHISPER_OF_PRESET = {"fast": "small", "balanced": "medium", "large-v3": "large-v3"}   # main._resolve_transcribe_model_name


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
    model = WHISPER_OF_PRESET[preset]
    repo, size = f"Systran/faster-whisper-{model}", WHISPER[model][0]
    return _entry(f"whisper-{model}", repo, "Lyrics from the vocals (Whisper)", f"https://huggingface.co/{repo}", size, "MIT",
                  _in_hf_cache(repo, size), setup=model == "medium")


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


def setup(models_dir: str) -> List[dict]:
    """What the setup downloads: every song with the default settings needs it."""
    from services import forced_alignment as fa, game_notes as game, pitch_detection as pitch
    from services.model_mirror import MODEL_REPO
    ours = f"https://huggingface.co/{MODEL_REPO}"
    demucs = "955717e8-8726e21a.th"
    return [
        _entry("demucs", "Demucs v4 (htdemucs)", "Separates voice and music",
               f"https://dl.fbaipublicfiles.com/demucs/hybrid_transformer/{demucs}", 84_141_911, "MIT",
               os.path.isfile(_torch_file(demucs)), setup=True),
        whisper("balanced"), word_model("en"),
        _entry("aligner", "Tune Studio aligner", "Times of the syllables", ours, fa.SUNG_MODEL["bytes"], "CC-BY-NC-4.0",
               fa.is_model_downloaded(), setup=True),
        _entry("fcpe", "FCPE", "Pitch of the voice", ours, pitch.FCPE_MODEL["bytes"], "MIT", pitch.fcpe_model_downloaded(), setup=True),
        _entry("game", f"GAME {game.MODEL_VERSION}", "The sung notes", game.MODEL_URL, 361_619_205, "CC-BY-NC-SA-4.0",
               game.is_downloaded(models_dir), setup=True),
    ]


def everything(models_dir: str, tools_dir: str) -> List[dict]:
    """The whole list, each thing once."""
    return (setup(models_dir) + [roformer(models_dir), whisper("fast"), whisper("large-v3"), sentence_data()]
            + youtube_tools(tools_dir) + [word_model(language) for language in WORD_MODELS if language != "en"])


def needed(models_dir: str, tools_dir: str, languages: List[str], settings: dict, youtube: bool = False) -> List[dict]:
    """What a song with these settings ({step: {setting: value}}, with the defaults filled in) uses: to show what isn't
    `installed` before it starts. `youtube`: its audio comes from a YouTube link."""
    out = setup(models_dir)
    if settings["separate"]["engine"] == "roformer":
        out.append(roformer(models_dir))
    from_whisper = settings["lyrics"]["source"] == "whisper"
    if from_whisper:
        out.append(whisper(settings["lyrics"].get("model") or "balanced"))
    if from_whisper or settings["align"]["engine"] == "legacy":   # both time words with WhisperX, legacy in one language
        out += [sentence_data()] + [model for model in map(word_model, languages if from_whisper else languages[:1]) if model]
    if youtube or settings["lyrics"]["source"] == "youtube":
        out += youtube_tools(tools_dir)
    return list({entry["id"]: entry for entry in out}.values())
