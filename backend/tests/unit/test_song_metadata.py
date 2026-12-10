"""#GENRE, #YEAR, #EDITION, #CREATOR kept through an import and set from the editor (services/song_metadata.py)."""

from services.song_metadata import apply_metadata, editor_metadata, metadata_from_headers


def test_an_imported_chart_keeps_its_creator_and_the_other_fields():
    headers = {"GENRE": " Pop ", "YEAR": "1984", "EDITION": "SingStar", "CREATOR": "someone", "TITLE": "x"}
    assert metadata_from_headers(headers) == {"genre": "Pop", "year": "1984", "edition": "SingStar",
                                              "creator": "someone"}


def test_missing_headers_are_empty():
    assert metadata_from_headers({}) == {"genre": "", "year": "", "edition": "", "creator": ""}


def test_the_editor_sets_changes_and_removes_fields():
    session = {"genre": "Pop", "year": "1984", "creator": "old"}
    extra = [{"key": "Genre", "value": "Pop, Christmas"}, {"key": "CREATOR", "value": "me"},
             {"key": "GENRE", "value": "ignored second"}, {"key": "COVER", "value": "x.jpg"}]
    apply_metadata(session, editor_metadata(extra))
    assert session == {"genre": "Pop, Christmas", "creator": "me"}   # YEAR removed in the editor: gone


def test_blank_values_remove_the_field():
    session = {"edition": "x"}
    apply_metadata(session, editor_metadata([{"key": "EDITION", "value": "  "}]))
    assert "edition" not in session
