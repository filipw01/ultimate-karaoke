import asyncio


class PreviewRequest:
    def __init__(self, range_header=None):
        self.headers = {"range": range_header} if range_header else {}


def test_preview_audio_responses_are_not_download_attachments(tmp_path, monkeypatch):
    import main

    audio = tmp_path / "preview.wav"
    audio.write_bytes(b"RIFF" + b"\0" * 200)
    monkeypatch.setitem(main.sessions, "preview-test", {
        "id": "preview-test", "original_audio": str(audio), "artist": "Artist", "title": "Song",
    })

    async def get_responses():
        whole = await main.preview_audio("preview-test", "original", PreviewRequest())
        ranged = await main.preview_audio("preview-test", "original", PreviewRequest("bytes=0-15"))
        return whole, ranged

    whole, ranged = asyncio.run(get_responses())

    assert whole.headers["content-type"] == "audio/wav"
    assert whole.headers.get("content-disposition") is None
    assert ranged.status_code == 206
    assert ranged.headers.get("content-disposition") is None
