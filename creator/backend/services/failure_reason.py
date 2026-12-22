"""Why something failed, as a code the app words in the user's language (`reason` beside the engine's own sentence).

The sentences are the engine's: where one changes, its line here changes too (tests/unit/test_failure_reason.py makes
the sentences with the code that raises them). None: only the sentence says it.
"""

import re
from typing import Optional

_REASONS = [(re.compile(text, re.I), code) for text, code in (
    # YouTube holds this computer back: waiting helps, asking again at once makes it worse
    (r"confirm this isn't a bot|HTTP Error 429|Too Many Requests", "bot"),
    (r"^This video is private|only for channel members", "private"),
    (r"signed-in adults", "age"),
    (r"isn't available in your country", "country"),
    (r"^This video is live", "live"),
    (r"isn't available on YouTube|^That isn't a YouTube video", "removed"),
    (r"^LRCLIB \(lrclib\.net\)", "lyrics_service"),
    (r"^Couldn't reach YouTube|^YouTube took too long|Check your internet connection", "offline"),
    (r"^No matching lyrics|heard no words|has no words|has no subtitles", "no_words"),
    (r"^Artist and title are needed", "no_artist"),
    (r"has to be downloaded first", "tools"),
    (r"songs folder is unavailable|^Choose an existing folder|output folder (?:was moved|changed)", "folder"),
    (r"No space left|disk is full|not enough space|Permission denied|Read-only file system|Disk quota|Input/output error"
     r"|^Couldn't (?:write the song folder|save the file)", "disk"),
)]


def reason_of(message: Optional[str]) -> Optional[str]:
    return next((code for text, code in _REASONS if text.search(message or "")), None)
