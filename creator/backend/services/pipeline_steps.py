"""The processing steps of a song, what each one needs, its settings, and what runs again when something changes.

    download → separate → lyrics → tempo → pitch → align → notes → write

They run in this order, but they don't all depend on the one before: other lyrics leave the stems, the tempo and the
pitch track as they are. `to_rerun` answers what a retry has to do again; everything else is reused. Pure functions, no
I/O. What the steps keep is in services/step_records.py, how a retry is asked for in docs/architecture/pipeline.md.
"""

from typing import Dict, Iterable, List, Optional

STEPS = ("download", "separate", "lyrics", "tempo", "pitch", "align", "notes", "write")
GENERATION_STEPS = ("tempo", "pitch", "align", "notes", "write")

# step → the steps whose output it works on. "align" gets the pitch track too, but uses it only to snap words to the
# voice, which is off (services/forced_alignment.py `align_lyrics`): another pitch engine leaves the alignment alone.
NEEDS = {
    "download": (),
    "separate": ("download",),
    "lyrics": ("download",),            # LRCLIB is asked with the song's length
    "tempo": ("download", "separate"),
    "pitch": ("separate",),
    "align": ("separate", "lyrics", "tempo"),
    "notes": ("separate", "pitch", "align"),
    "write": ("tempo", "pitch", "align", "notes"),
}

# "usdb": a chart of the song from USDB in place of all that follows, when there is one that fits the recording (the
# queue's `_wants_usdb`, services/chart_fit.py); otherwise LRCLIB.
LYRICS_SOURCES = ("usdb", "lrclib", "whisper", "youtube", "text", "chart")
WHISPER_MODELS = ("fast", "balanced", "large-v3")

PASSAGE_SECONDS = range(2, 31)   # Whisper hears at most 30 s at once

# step → setting → the values it takes: a tuple of choices, a range of whole numbers, or a type. A setting that isn't given has its default:
# the environment variable where there is one, as before (see `default_settings`).
SETTINGS = {
    "download": {"url": str},
    "separate": {"engine": ("demucs", "roformer")},
    "lyrics": {"source": LYRICS_SOURCES, "model": WHISPER_MODELS, "text": str, "hyphenated": bool,
               "passage_seconds": PASSAGE_SECONDS, "word_times": bool, "language": str, "language2": str},
    "tempo": {},
    "pitch": {"engine": ("fcpe", "pyin")},
    "align": {"engine": ("ctc", "legacy", "energy")},
    "notes": {"engine": ("game", "fcpe"), "melisma": bool, "hold_notes": bool, "trim_consonants": bool},
    "write": {},
}


class InvalidRetry(ValueError):
    """A step or setting that doesn't exist, or that can't be used like this."""


def default_settings(step: str) -> dict:
    """What a step runs with when a song has no settings of its own."""
    if step == "separate":
        return {"engine": "demucs"}
    if step == "lyrics":
        return {"source": "usdb"}
    if step == "pitch":
        from services.pitch_detection import configured_engine
        return {"engine": configured_engine()}
    if step == "align":
        from services.syllable_alignment import configured_engine
        return {"engine": configured_engine()}
    if step == "notes":
        from services import consonant_trim, game_notes, melisma, note_holds
        return {"engine": "game" if game_notes.enabled() else "fcpe", "melisma": melisma.enabled(),
                "hold_notes": note_holds.enabled(), "trim_consonants": consonant_trim.enabled()}
    return {}


def effective_settings(step: str, own: Optional[dict]) -> dict:
    """A step's settings with the song's `own` ({step: {setting: value}}) over the defaults."""
    return {**default_settings(step), **((own or {}).get(step) or {})}


def check_step(step) -> str:
    if step not in STEPS:
        raise InvalidRetry(f"Unknown step {step!r}. The steps are: {', '.join(STEPS)}.")
    return step


def check_settings(changes) -> Dict[str, dict]:
    """The changes of a request, checked: {step: {setting: value}}, None as a value means back to the default."""
    if not isinstance(changes, dict):
        raise InvalidRetry("Settings are given per step: {\"align\": {\"engine\": \"legacy\"}}.")
    for step, settings in changes.items():
        check_step(step)
        if not isinstance(settings, dict):
            raise InvalidRetry(f"The settings of {step} must be an object.")
        for name, value in settings.items():
            allowed = SETTINGS[step].get(name)
            if allowed is None:
                raise InvalidRetry(f"The step {step} has no setting {name!r}.")
            if value is None:
                continue
            if isinstance(allowed, tuple):
                if value not in allowed:
                    raise InvalidRetry(f"{step}.{name} is one of: {', '.join(allowed)}.")
            elif isinstance(allowed, range):
                if type(value) is not int or value not in allowed:
                    raise InvalidRetry(f"{step}.{name} is a whole number from {allowed[0]} to {allowed[-1]}.")
            elif type(value) is not allowed:
                raise InvalidRetry(f"{step}.{name} must be {'true or false' if allowed is bool else 'text'}.")
    if (changes.get("lyrics") or {}).get("source") == "text" and not (changes["lyrics"].get("text") or "").strip():
        raise InvalidRetry("Enter the lyrics.")
    return changes


def merge_settings(own: Optional[dict], changes: dict) -> Dict[str, dict]:
    """The song's settings with the changes applied. None removes a setting, so its default counts again."""
    merged = {step: dict(settings) for step, settings in (own or {}).items()}
    for step, settings in changes.items():
        if step == "lyrics" and settings.get("source"):
            # Another source starts over: text typed for one source or a model of another doesn't stay behind it.
            merged["lyrics"] = {k: v for k, v in merged.get("lyrics", {}).items() if k.startswith("language")}
        target = merged.setdefault(step, {})
        for name, value in settings.items():
            target.pop(name, None) if value is None else target.update({name: value})
    return {step: settings for step, settings in merged.items() if settings}


def needs(step: str, own: Optional[dict] = None) -> tuple:
    """The steps whose output `step` works on, with the song's settings: Whisper hears the lyrics in the vocals."""
    if step == "lyrics" and effective_settings("lyrics", own)["source"] == "whisper":
        return (*NEEDS[step], "separate")
    return NEEDS[step]


def dependents(changed: Iterable[str], own: Optional[dict] = None) -> List[str]:
    """`changed` and every step that works on their output, directly or not, in the order they run."""
    dirty = set(changed)
    # Whisper makes `lyrics` depend on `separate`, which is before it; so one pass in order finds everything.
    for step in STEPS:
        if any(need in dirty for need in needs(step, own)):
            dirty.add(step)
    return [step for step in STEPS if step in dirty]


def to_rerun(from_step: str, own: Optional[dict] = None, changes: Optional[dict] = None) -> List[str]:
    """What a retry runs again: `from_step`, the steps whose settings change, and what depends on them. `own` are the
    song's settings so far."""
    check_step(from_step)
    after = merge_settings(own, changes or {})
    changed = {step for step in STEPS if effective_settings(step, own) != effective_settings(step, after)}
    return dependents({from_step, *changed}, after)
