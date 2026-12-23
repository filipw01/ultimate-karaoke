"""YouTube refuses the computer: with `hold_on_refusal` the other downloads wait, one is allowed at a time."""

import asyncio

import pytest

from services.processing_queue import ProcessingQueue

BOT = "YouTube asked to confirm this isn't a bot. Wait a while, then try again."


class Studio:
    def __init__(self, refusals=0, error=BOT):
        self.sessions, self.asked, self.made, self.refusals, self.error = {}, [], [], refusals, error

        async def download(session):
            self.asked.append(session['id'])
            if self.refusals:
                self.refusals -= 1
                raise RuntimeError(self.error)
            session['original_audio'] = 'mix.wav'

        async def separate(sid):
            self.sessions[sid]['vocal_audio'] = 'vocals.wav'

        async def find(sid, artist, title):
            return {'found': True, 'text': 'La la'}

        async def submit(sid, text, *rest):
            self.sessions[sid]['lyrics'] = text

        def generate(sid):
            self.made.append(sid)
            self.sessions[sid]['result'] = {'alignment_method': 'x'}

        self.queue = ProcessingQueue(self.sessions, lambda sid: None, separate, find, submit, generate, download)

    def add(self, sid, local=False):
        self.sessions[sid] = {'id': sid, 'artist': 'A', 'title': sid.upper(), 'vocal_audio': None, 'lyrics': None,
                              'original_audio': 'mix.wav' if local else None, 'youtube_download_id': None if local else 'v'}
        self.queue.enqueue(self.sessions[sid], sid, 'en')

    def states(self):
        return {sid: s['processing_queue']['state'] for sid, s in self.sessions.items()}

    def held(self):
        return [(song['id'], bool(song['refused'])) for song in self.queue.downloads()['songs']]


def run(studio, scenario):
    asyncio.run(asyncio.wait_for(scenario(studio), 20))


def test_unless_asked_a_refusal_holds_nothing():
    async def scenario(studio):
        for sid in 'abc':
            studio.add(sid)
        await studio.queue.worker
        assert studio.asked == ['a', 'b', 'c'] and studio.states() == {'a': 'failed', 'b': 'ready', 'c': 'ready'}
        assert studio.queue.downloads() == {'hold_on_refusal': False, 'held': False, 'songs': []}
    run(Studio(refusals=1), scenario)


def test_it_is_off_unless_the_engine_is_started_with_it():
    from utils import app_paths
    assert app_paths.parse_options([]).hold_on_refusal is False
    assert app_paths.parse_options(["--hold-on-refusal"]).hold_on_refusal is True


def test_a_refusal_holds_the_other_downloads_and_no_local_file():
    async def scenario(studio):
        queue = studio.queue
        queue.hold_on_refusal = True
        studio.add('a')
        studio.add('b')
        studio.add('file', local=True)
        await queue.worker
        assert studio.asked == ['a'] and studio.made == ['file']
        assert studio.held() == [('a', True), ('b', False)] and queue.downloads()['songs'][0]['refused'] == BOT
        # One is allowed, and refused again: the other still waits
        studio.refusals = 1
        queue.retry(studio.sessions['a'])
        await queue.worker
        assert studio.asked == ['a'] and studio.held() == [('b', False), ('a', False)]
        queue.allow_download('a')
        await queue.worker
        assert studio.asked == ['a', 'a'] and studio.held() == [('b', False), ('a', True)] and queue.allowed is None
        # It works: that alone lets nobody else ask
        queue.retry(studio.sessions['a'])
        queue.allow_download('a')
        await queue.worker
        assert studio.asked == ['a'] * 3 and studio.states()['a'] == 'ready' and studio.held() == [('b', False)]
        queue.release_downloads()
        await queue.worker
        assert studio.asked[-1] == 'b' and studio.states()['b'] == 'ready' and not queue.held
    run(Studio(refusals=1), scenario)


def test_the_held_ones_can_fail_together_and_each_may_be_tried_again():
    async def scenario(studio):
        queue = studio.queue
        queue.hold_on_refusal = True
        studio.add('a')
        studio.add('b')
        await queue.worker
        queue.fail_downloads(BOT)
        assert studio.states() == {'a': 'failed', 'b': 'failed'} and not queue.held
        assert [row['reason'] for row in queue.items()] == ['bot', 'bot'] and studio.asked == ['a']
        queue.retry(studio.sessions['b'])
        await queue.worker
        assert studio.states()['b'] == 'ready'
    run(Studio(refusals=1), scenario)


@pytest.mark.parametrize('error', ["This video is private, so it can't be downloaded."])
def test_another_failure_holds_nothing(error):
    async def scenario(studio):
        studio.queue.hold_on_refusal = True
        studio.add('a')
        studio.add('b')
        await studio.queue.worker
        assert studio.states() == {'a': 'failed', 'b': 'ready'} and not studio.queue.held
    run(Studio(refusals=1, error=error), scenario)


def test_the_app_holds_and_allows_with_requests(monkeypatch):
    import json

    from fastapi import HTTPException, Request
    import main

    async def scenario(studio):
        monkeypatch.setattr(main, 'processing_queue', studio.queue)
        monkeypatch.setattr(studio.queue, 'start', lambda: None)
        studio.add('a')
        studio.add('b')

        async def post(origin=None, **body):
            async def receive():
                return {'type': 'http.request', 'body': json.dumps(body).encode()}
            headers = [(b'content-type', b'application/json')] + ([(b'origin', origin)] if origin else [])
            return await main.hold_downloads(Request({'type': 'http', 'method': 'POST', 'headers': headers}, receive))

        assert await main.get_held_downloads() == {'hold_on_refusal': False, 'held': False, 'songs': []}
        said = await post(hold_on_refusal=True, hold=['a'])
        assert said['hold_on_refusal'] and said['held'] and [song['id'] for song in said['songs']] == ['a', 'b']
        assert [song['id'] for song in (await post(allow='a'))['songs']] == ['b']
        assert await post(fail=BOT) == {'hold_on_refusal': True, 'held': False, 'songs': []}
        assert studio.states() == {'a': 'waiting', 'b': 'failed'}
        with pytest.raises(HTTPException) as refused:
            await post(origin=b'http://a.example', release=True)
        assert refused.value.status_code == 403
    run(Studio(), scenario)
