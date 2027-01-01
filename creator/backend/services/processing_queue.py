"""One background worker for song projects added from the launcher.

A song goes through the steps of services/pipeline_steps.py. Without anything special about it, it is separated with
Demucs and takes its chart from USDB when one fits (services/chart_fit.py); otherwise it gets its lyrics from LRCLIB and
its chart with the default settings; a step whose output is there is skipped, so a
restart goes on where it stopped. A retry names steps that run again ("rerun" in the song's queue entry) and may give the
song settings of its own ("step_settings" in the session). The old output stays until the new one is there.
"""

import asyncio
import time

from services.chart_lyrics import chart_lyrics
from services.failure_reason import reason_of
from services.hyphenation import hyphenate_lyrics
from services.lyrics_sources import merge
from services.pipeline_steps import (GENERATION_STEPS, STEPS, InvalidRetry, check_settings, check_step, effective_settings, merge_settings,
                                     to_rerun)
from services.song_tags import song_tags
from services.step_records import StepRecords, digest, file_stamp, has_output, is_open, lyrics_are_the_users, lyrics_match, summary
from services.youtube import video_id, watch_url


ACTIVE = {'waiting', 'downloading', 'separating', 'lyrics', 'generating'}
PROCESSING = ACTIVE - {'waiting'}


class QueuePaused(Exception):
    """The worker stops here, between two steps; what is finished is kept."""


class SongBusy(RuntimeError):
    """The song is being processed right now, or waits for it."""


class ChartIsDone(RuntimeError):
    """The chart is marked done (no draft): replacing it needs an explicit yes."""


def queue_active(session):
    return session.get('processing_queue', {}).get('state') in ACTIVE


class ProcessingQueue:
    def __init__(self, sessions, save, separate, find_lyrics, submit, generate, download=None, publish=None, *,
                 separate_with=None, lyrics_from=None, before_step=None, usdb_chart=None):
        self.sessions = sessions
        self.save = save
        self.separate = separate
        self.find_lyrics = find_lyrics
        self.submit = submit
        self.generate = generate
        self.download = download
        # Called with each song whose chart is ready: the songs-folder autosave, which writes it game-ready (as a draft)
        # when a songs folder is set, instead of waiting until the song is opened.
        self.publish = publish
        self.separate_with = separate_with   # (session id, engine): separation with another engine than Demucs
        self.lyrics_from = lyrics_from       # (session, source, settings) → text: lyrics not from LRCLIB
        self.before_step = before_step       # (session, step, settings): refuses a step that can't run, by raising
        self.usdb_chart = usdb_chart         # (session) → {"id", "shift_ms"} once USDB's chart is the song's, else None
        self.on_stop = None   # called when the worker stops, paused or with nothing left to do
        self.worker = None
        self.paused = False
        # YouTube's refusals (below): off unless the app asks for it.
        self.hold_on_refusal = False
        self.held = False        # downloads wait, except the one that is allowed
        self.allowed = None
        self.refused = set()     # refused since the downloads are held

    def enqueue(self, session, filename, language):
        session['language'] = language
        session['processing_queue'] = {'filename': filename, 'added': time.time(), 'state': 'waiting'}
        self.save(session['id'])
        self.start()

    def start(self):
        """Called on enqueue and after persisted sessions have been restored at startup."""
        if not self.paused and (self.worker is None or self.worker.done()):
            self.worker = asyncio.create_task(self._work())

    @property
    def working(self):
        return self.worker is not None and not self.worker.done()

    # ── pause ──
    def pause(self):
        """Stop after the step that is running now. Until `resume` or a restart of the app."""
        self.paused = True

    def resume(self):
        self.paused = False
        self.start()

    def check_pause(self):
        """Called between steps, from the worker or from the thread that generates."""
        if self.paused:
            raise QueuePaused()

    # ── YouTube's refusals ──
    # YouTube refuses the computer, not the song: each further download would only be refused too. With `hold_on_refusal`
    # the first refusal holds all downloads, and whoever asked for that allows them one at a time and ends it. Songs that
    # need no download go on.
    @staticmethod
    def needs_download(session):
        return bool((session.get('youtube_download_id') and not session.get('original_audio'))
                    or 'download' in (session['processing_queue'].get('rerun') or []))

    def _is_held(self, session):
        return self.held and session['id'] != self.allowed and self.needs_download(session)

    def downloads(self):
        """The songs whose download is held, in their order; `refused`: YouTube's answer to the one that asked."""
        songs = []
        for session in self.sessions.values():
            item = session.get('processing_queue')
            if not item or not self.held:
                continue
            was_refused = item['state'] == 'failed' and session['id'] in self.refused
            if was_refused or (item['state'] == 'waiting' and self._is_held(session)):
                songs.append((item.get('queued', item['added']),
                              {'id': session['id'], 'title': session.get('title') or '',
                               'refused': item.get('error') if was_refused else None}))
        return {'hold_on_refusal': self.hold_on_refusal, 'held': self.held,
                'songs': [song for _, song in sorted(songs, key=lambda song: song[0])]}

    def hold_downloads(self, refused=()):
        self.held = True
        self.refused.update(refused)

    def allow_download(self, sid):
        self.allowed = sid
        self.start()

    def release_downloads(self):
        self.held, self.allowed = False, None
        self.refused.clear()
        self.start()

    def fail_downloads(self, message):
        """All that are held fail with this, and nothing is held any more."""
        for session in self.sessions.values():
            if session.get('processing_queue', {}).get('state') == 'waiting' and self._is_held(session):
                self._set_state(session, 'failed', message)
        self.release_downloads()

    # ── retry ──
    def plan_retry(self, session, from_step=None, settings=None):
        """What a retry would do: {"rerun": [...], "reused": [...], "settings": {...}}; nothing is changed. Without
        `from_step` it starts at the step that failed. Raises InvalidRetry."""
        left = (session.get('processing_queue') or {}).get('rerun') or []   # an earlier retry didn't get to these
        if from_step is None:
            from_step = next((step for step in STEPS if is_open(session, step)), None)
            if from_step is None:
                raise InvalidRetry('Choose the step to start from.')
        changes = check_settings(settings or {})
        own = session.get('step_settings')
        again = {*to_rerun(from_step, own, changes), *left}
        # Lyrics the user typed or corrected are only replaced when that is what was asked for.
        if check_step(from_step) != 'lyrics' and 'lyrics' not in changes and lyrics_are_the_users(session):
            again.discard('lyrics')
        again |= {step for step in STEPS if not has_output(session, step)}
        if ('lyrics' in again and effective_settings('lyrics', merge_settings(own, changes))['source'] == 'chart'
                and not (session.get('result') or {}).get('ultrastar_content')):
            raise InvalidRetry('This song has no chart to take the lyrics from.')
        if 'download' in again:
            if not self._video(session, changes):
                raise InvalidRetry("This song wasn't downloaded. Give a YouTube link, or upload another file for it first.")
        elif 'separate' in again and not session.get('original_audio'):
            raise InvalidRetry('This song has only vocals. Upload the full mix to separate it again.')
        return {'rerun': [step for step in STEPS if step in again],
                'reused': [step for step in STEPS if step not in again],
                'settings': merge_settings(own, changes)}

    @staticmethod
    def _video(session, changes):
        """The YouTube video a download would fetch: the link of the request, else the song's own."""
        link = (changes.get('download') or {}).get('url')
        if link is None:
            return session.get('youtube_download_id') or video_id(session.get('youtube_url') or '')
        if not video_id(link):
            raise InvalidRetry('Enter a YouTube video link.')
        return video_id(link)

    def retry(self, session, from_step=None, settings=None, *, replace_done=False, filename=None):
        """Put a song back in the queue to run `from_step` and what depends on it again. Returns the plan."""
        if queue_active(session) or session.get('status') == 'generating':
            raise SongBusy('This song is in the processing queue')
        plan = self.plan_retry(session, from_step, settings)
        result = session.get('result') or {}
        if result and not song_tags(result.get('ultrastar_content') or '')['draft'] and not replace_done:
            raise ChartIsDone('This chart is marked done. Confirm that it may be replaced; the chart it has now is kept '
                              'as a backup.')
        lyrics = (settings or {}).get('lyrics') or {}
        if lyrics.get('language'):
            session['language'] = lyrics['language']
        if 'language2' in lyrics:
            session['language2'] = lyrics['language2'] if lyrics['language2'] != session.get('language') else None
        if 'download' in plan['rerun']:
            session['youtube_download_id'] = self._video(session, settings or {})
            session['youtube_url'] = watch_url(session['youtube_download_id'])
        session['step_settings'] = plan['settings']
        now = time.time()
        old = session.get('processing_queue') or {}
        session['processing_queue'] = {
            'filename': old.get('filename') or filename or session.get('filename') or session['id'],
            'added': old.get('added', now), 'queued': now, 'state': 'waiting', 'rerun': plan['rerun'],
            # While this is still the song's chart, a failed retry is shown as failed.
            **({'replaces': result.get('txt_file')} if result else {}),
            **({'lyrics_before': digest(session.get('lyrics') or '')} if 'lyrics' in plan['rerun'] else {})}
        self.save(session['id'])
        self.start()
        return plan

    def remove(self, session):
        """Take a song out of the queue unless it is being processed; the song and its chart stay."""
        if 'processing_queue' not in session:
            raise KeyError(session['id'])
        if session['processing_queue']['state'] in PROCESSING:
            raise SongBusy('This song is being processed. Pause the queue to stop after the current step.')
        del session['processing_queue']
        self.save(session['id'])

    # ── worker ──
    def _set_state(self, session, state, error=None, downloads=None):
        item = session['processing_queue']
        item['state'] = state
        if error:
            item['error'] = error
        if downloads:   # a yes to these and a retry is what it takes (services/downloads.py)
            item['downloads'] = downloads
        self.save(session['id'])

    async def _work(self):
        await self._drain()
        if self.on_stop:
            self.on_stop()

    async def _drain(self):
        while not self.paused:
            # Stage transitions and new submissions all happen on the server's event loop.
            active = (s for s in self.sessions.values() if queue_active(s) and not self._is_held(s))
            session = min(active, key=lambda s: s['processing_queue'].get('queued', s['processing_queue']['added']),
                          default=None)
            if session is None:
                return
            try:
                # A restart resumes from the last saved stage. A finished chart is never regenerated unless asked for.
                if not session.get('result') or session['processing_queue'].get('rerun'):
                    await self._process(session)
                self._set_state(session, 'ready')
            except QueuePaused:
                self._set_state(session, 'waiting')
            except Exception as exc:
                message = getattr(exc, 'detail', '') or str(exc) or type(exc).__name__
                downloading = session['processing_queue']['state'] == 'downloading'
                if self.hold_on_refusal and downloading and reason_of(str(message)) == 'bot':
                    self.hold_downloads([session['id']])
                self._set_state(session, 'failed', str(message), getattr(exc, 'downloads', None))
            else:
                if self.publish:
                    self.publish(session)
            if self.allowed == session['id'] and not (queue_active(session) and self.needs_download(session)):
                self.allowed = None

    async def _process(self, session):
        sid = session['id']
        rerun = session['processing_queue'].get('rerun') or []
        settings = {step: effective_settings(step, session.get('step_settings')) for step in ('download', 'separate', 'lyrics')}
        records = StepRecords(session, None, lambda: self.save(sid), rerun, self.before_step)

        if self.needs_download(session):
            self.check_pause()
            self._set_state(session, 'downloading')
            with records.step('download', settings['download'], {'video': session.get('youtube_download_id')}):
                await self.download(session)
            self.save(sid)
        if not session.get('vocal_audio') or 'separate' in rerun:
            self.check_pause()
            self._set_state(session, 'separating')
            engine = settings['separate']['engine']
            with records.step('separate', settings['separate'], {'mix': file_stamp(session.get('original_audio'))}):
                await (self.separate(sid) if engine == 'demucs' else self.separate_with(sid, engine))
                for key in ('whisper_words', 'whisper_chars', 'whisper_method'):   # heard in the old vocals
                    session.pop(key, None)
        if not session.get('lyrics') or 'lyrics' in rerun:
            self.check_pause()
            self._set_state(session, 'lyrics')
            with records.step('lyrics', settings['lyrics'], {}) as record:
                found = await self.usdb_chart(session) if self._wants_usdb(session, settings['lyrics']) else None
                if found:
                    record['usdb'] = found
                else:
                    match = await self._find_lyrics(session, settings['lyrics'])
                    if match:
                        record['match'] = match
                record['output_hash'] = digest(session.get('lyrics') or '')
            if found:
                records.skip(*GENERATION_STEPS)
                self.save(sid)
                return
        self.check_pause()
        self._set_state(session, 'generating')
        await asyncio.to_thread(self.generate, sid)

    def _wants_usdb(self, session, settings):
        """By default only for a song without a chart: making one again is for notes of one's own. Nor when something was
        chosen for how they are made."""
        if settings['source'] != 'usdb' or not self.usdb_chart or not (session.get('artist') and session.get('title')):
            return False
        own = session.get('step_settings') or {}
        return bool((own.get('lyrics') or {}).get('source')
                    or not session.get('result') and not any(own.get(step) for step in GENERATION_STEPS))

    async def _find_lyrics(self, session, settings):
        """Returns which song LRCLIB's lyrics are of (lyrics_search.match_of), None for another source."""
        sid, source, found_as = session['id'], settings['source'], None
        artist, title = session.get('artist'), session.get('title')
        if not artist or not title:
            raise ValueError('Artist and title are needed to find lyrics. Open this song to enter them.')
        if source in ('usdb', 'lrclib'):
            match = await self.find_lyrics(sid, artist, title)
            if not match['found'] or not (match.get('text') or '').strip():
                raise ValueError('No matching lyrics on LRCLIB. Open this song to choose or enter lyrics.')
            text, found_as = match['text'], match.get('match')
            self._show_lyrics(session, 'lrclib', text, f'{artist} – {title} on LRCLIB')
        elif source == 'text':
            text = settings['text']
        elif source == 'chart':
            text = chart_lyrics(session['result']['ultrastar_content'])
            if not text:
                raise ValueError('The chart has no words. Enter the lyrics yourself.')
        else:
            text = await self.lyrics_from(session, source, settings)
            if not (text or '').strip():
                raise ValueError('Whisper heard no words in the vocals. Enter the lyrics yourself.' if source == 'whisper'
                                 else 'This video has no subtitles. Enter the lyrics yourself.')
            name, where = ('vocals', 'Whisper on the vocals') if source == 'whisper' else ('youtube', "the video's subtitles")
            self._show_lyrics(session, name, text, f'{len(text.splitlines())} lines from {where}')
        language = session.get('language') or 'en'
        if not settings.get('hyphenated') and source != 'chart':
            text = (await asyncio.to_thread(hyphenate_lyrics, text, language, session.get('language2')))['hyphenated']
        await self.submit(sid, text, artist, title, language)
        return found_as

    def _show_lyrics(self, session, source, text, message):
        """Keep the text as one of Step 2's lyric sources, for when the song is opened."""
        session['lyrics_sources'] = merge(session.get('lyrics_sources') or {}, {
            'sides': {'left': {source: {'text': text, 'info': {'message': message}}}},
            'tabs': {'left': source},
        })

    def items(self):
        items = []
        for session in self.sessions.values():
            item = session.get('processing_queue')
            if item:
                result = session.get('result')
                row = {**item, 'id': session['id'], 'artist': session.get('artist'), 'title': session.get('title'),
                       'alignment': (result or {}).get('alignment_method'), 'progress': session.get('generation_progress'),
                       **song_tags((result or {}).get('ultrastar_content') or ''),   # tags, draft
                       'song_path': (session.get('song_output') or {}).get('path'),   # the autosaved chart
                       'autosave_error': session.get('autosave_error'),
                       'library_chart': session.get('library_chart'),   # the chart of the library song this is
                       'lyrics_match': lyrics_match(session),
                       'steps': summary(session)}
                kept_chart = 'replaces' in row and row.pop('replaces') == (result or {}).get('txt_file')
                row.pop('lyrics_before', None)
                # The worker may have failed before the user completed the chart manually.
                if row['state'] == 'failed' and result is not None and not kept_chart:
                    row['state'] = 'ready'
                    row.pop('error', None)
                    row.pop('downloads', None)
                row['reason'] = reason_of(row.get('error') or row['autosave_error'])   # a code for the sentence, or None
                items.append(row)
        return sorted(items, key=lambda item: item['added'])
