"""The song's descriptive headers (#GENRE, #YEAR, #EDITION, #CREATOR) as session fields.

The session is their source: `_update_txt_asset_headers` in main.py writes them into the chart from the session on
every save. So a chart that is imported, or saved from the editor, must put its values into the session first, or the
next rewrite removes them (or puts the old ones back).
"""

FIELDS = {"GENRE": "genre", "YEAR": "year", "EDITION": "edition", "CREATOR": "creator"}


def metadata_from_headers(headers: dict) -> dict:
    """{"genre", "year", "edition", "creator"} from a chart's headers ({"GENRE": "Pop", ...}, keys in any case)."""
    upper = {str(key).upper(): value for key, value in (headers or {}).items()}
    return {field: str(upper.get(key) or "").strip() for key, field in FIELDS.items()}


def apply_metadata(session: dict, metadata: dict) -> None:
    """Set the session's fields; an empty value removes the field (and so the header)."""
    for field in FIELDS.values():
        value = str(metadata.get(field) or "").strip()
        if value:
            session[field] = value
        else:
            session.pop(field, None)


def editor_metadata(extra_headers: list) -> dict:
    """The editor's extra headers ([{"key", "value"}], what it shows in the text editor) as the fields. A header the
    user removed in the editor is missing from the list, so its field becomes empty. The first one of a key wins."""
    headers = {}
    for header in extra_headers or []:
        key = str(header.get("key") or "").upper()
        if key in FIELDS and key not in headers:
            headers[key] = header.get("value") or ""
    return metadata_from_headers(headers)
