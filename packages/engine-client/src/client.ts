import { abortError, createRequest, EngineError, form, wait } from './http.ts';
import type { EngineOptions } from './http.ts';
import { openStream } from './streams.ts';
import type { StopStream } from './streams.ts';
import type * as T from './types.ts';

export interface ClientOptions extends EngineOptions {
  /** How often `pollGenerate` asks. Default 1000. */
  pollIntervalMs?: number;
}

/** `pollGenerate` gives up after this many questions without an answer. */
const MAX_LOST_POLLS = 5;

/** What a stream's error event says, as the error a request with the same reason throws. */
const streamError = (message: string, { downloads }: T.NeedsDownloads): Error =>
  (downloads?.length ? new EngineError(409, message, downloads) : new Error(message));

/** What the engine knows of a finished generation, as `pollGenerate` gives it. */
export type GenerationDone = T.FinishedGeneration & { type: 'done' };

export type EngineClient = ReturnType<typeof createEngineClient>;

/**
 * The engine's HTTP API. The methods have the names and the arguments of the Creator Tool's `services/api.js`; those
 * after "The editor's own calls" were direct `fetch` calls in its components.
 *
 * Session ids are the engine's own (short hex strings), so they go into paths as they are.
 */
export function createEngineClient({ baseUrl, mediaBaseUrl = baseUrl, log = console, pollIntervalMs = 1000 }: ClientOptions) {
  const request = createRequest(baseUrl, log);

  const lostConnection: T.YouTubeErrorEvent = { phase: 'error', message: 'Connection to server lost' };

  function startGenerate(sessionId: string, useCleaned = false) {
    return request<{ status: 'started' | 'already_running' }>(
      'POST', `/generate/start/${sessionId}${useCleaned ? '?use_cleaned=true' : ''}`);
  }

  function inspectYouTube(url: string, signal?: AbortSignal | null) {
    return request<T.YouTubeDetails>('POST', '/youtube/inspect', { body: { url }, signal: signal ?? null });
  }

  function youTubeStream<Done extends { phase: 'done' }>(path: string, onEvent: (event: T.YouTubeEvent<Done>) => void) {
    return openStream<T.YouTubeEvent<Done>>(`${baseUrl}${path}`, {
      onEvent,
      isLast: (event) => event.phase === 'done' || event.phase === 'error',
      lost: lostConnection,
    });
  }

  /** Downloads a YouTube video's audio as the full mix (into `sessionId`, or a new session). Stopping the stream makes
   * the engine stop yt-dlp and remove what it downloaded. */
  function streamYouTubeImport(
    videoId: string, sessionId: string | null, onEvent: (event: T.YouTubeEvent<T.YouTubeAudioDone>) => void,
  ): StopStream {
    const params = new URLSearchParams({ video_id: videoId, session_id: sessionId || '' });
    return youTubeStream(`/youtube/import-stream?${params}`, onEvent);
  }

  return {
    // ─── Health and setup ──────────────────────────
    checkHealth: () => request<T.Health>('GET', '/health'),

    checkSetupStatus: () => request<T.SetupStatus>('GET', '/setup/status', { silent: true }),

    /** Downloads what is missing, one step after another. */
    streamSetupDownload: (onEvent: (event: T.SetupEvent) => void): StopStream =>
      openStream(`${baseUrl}/setup/download`, {
        onEvent,
        isLast: ({ type }) => type === 'complete',
        lost: { type: 'error', step: '', message: 'Connection lost' },
      }),

    /** All the engine may download, or only what a song with these choices needs. Downloads nothing. */
    getDownloads: (song?: T.SongChoices) => {
      const query = new URLSearchParams(Object.entries(song ?? {}).filter(([name, value]) => value || (name === 'word_times' && value === false)).map(([name, value]) => [name, String(value)]));
      return request<{ downloads: T.EngineDownload[] }>('GET', `/setup/downloads${query.size ? `?${query}` : ''}`, { silent: true });
    },

    /** Downloads exactly this one, after somebody said yes to it. A second stream for the same follows the first. Stopping it stops the
     * download, except Whisper and most word models: that goes on, and a later stream follows it. */
    streamDownload: (id: string, onEvent: (event: T.DownloadEvent) => void): StopStream =>
      openStream<T.DownloadEvent>(`${baseUrl}/setup/downloads/${encodeURIComponent(id)}`, {
        onEvent,
        isLast: ({ phase }) => phase !== 'download',
        lost: lostConnection,
      }),

    // ─── Sessions ──────────────────────────────────
    listSessions: () => request<T.Ok & { sessions: T.SessionRow[] }>('GET', '/sessions'),

    deleteSession: (sessionId: string) => request<T.Ok>('DELETE', `/sessions/${sessionId}`),

    resumeSession: (sessionId: string, { silent = false } = {}) =>
      request<T.ResumedSession>('POST', `/resume/${sessionId}`, { silent }),

    newSession: () => request<T.Ok & { session_id: string }>('POST', '/new-session'),

    /** `language2`: a second sung language ("" removes it, undefined keeps it). */
    updateMetadata: (sessionId: string, artist: string, title: string, language?: string, language2?: string | null) =>
      request<T.SessionMetadata>('PATCH', `/session/${sessionId}/metadata`, {
        body: form({ artist, title, language, language2: language2 === undefined ? undefined : language2 || '' }),
      }),

    loadTestSession: () => request<T.TestSession>('POST', '/load-test-session'),

    resumeLastSession: () => request<T.ResumedLastSession>('POST', '/resume-last'),

    // ─── Song library, output and tags ─────────────
    listLibraryCharts: (folder: string) =>
      request<{ charts: T.LibraryChart[] }>('POST', '/song-library', { body: { folder }, silent: true }),

    /** Opens a chart of the songs folder: the session it came from, or a new one with the chart imported. */
    openLibraryChart: (folder: string, chart: string) =>
      request<T.ResumedSession | T.ImportedSession>('POST', '/song-library/open', { body: { folder, chart } }),

    /** The kept versions of a library chart. Also for one without a project. */
    listLibraryOriginals: (folder: string, chart: string) =>
      request<T.LibraryOriginals>('GET', `/song-library/originals?${new URLSearchParams({ folder, chart })}`),

    /**
     * Puts a version back; the file as it is now is kept as another one first. With a `session_id` in the answer the project was read again:
     * an open editor has to load its chart again, so ask before about unsaved edits. Refused while the song is in the queue or processed.
     */
    restoreLibraryOriginal: (folder: string, chart: string, copy: string) =>
      request<T.Ok & T.LibraryOriginals>('POST', '/song-library/originals/restore', { body: { folder, chart, copy } }),

    /** Imports a chart with its audio. `sessionId`: a session whose full mix was just downloaded from YouTube. */
    importUltrastar: (txtFile: File, audioFile?: File | null, vocalFile?: File | null, sessionId = '') =>
      request<T.ImportedSession>('POST', '/import', {
        body: form({
          txt_file: txtFile, audio_file: audioFile ?? undefined, vocal_file: vocalFile ?? undefined,
          session_id: sessionId || undefined,
        }),
      }),

    getSongSettings: () => request<T.SongSettings>('GET', '/song-settings', { silent: true }),

    saveSongSettings: (settings: T.SongSettings) => request<T.SongSettings>('POST', '/song-settings', { body: settings }),

    getSongOutput: (sessionId: string) => request<T.SongOutput>('GET', `/song-output/${sessionId}`, { silent: true }),

    /** Writes the song's folder again, with the given video settings. */
    syncSongOutput: (sessionId: string, options: T.SongOutputOptions = {}) =>
      request<T.SongOutput>('POST', `/song-output/${sessionId}`, { body: options, silent: true }),

    /** Sets the song's tags, its draft status or both (what is left out stays), in the chart and the song folder. */
    setSongTags: (sessionId: string, changes: Partial<T.TagsAndDraft>) =>
      request<T.TagsAndDraft>('POST', `/song-tags/${sessionId}`, { body: changes }),

    // ─── USDB (usdb.animux.de) ─────────────────────
    getUsdbAccount: () => request<T.UsdbAccount>('GET', '/usdb/account', { silent: true }),

    /** Stores the USDB login after USDB accepted it; an empty username signs out. */
    setUsdbAccount: (username: string, password: string) =>
      request<T.UsdbAccount>('POST', '/usdb/account', { body: { username, password }, silent: true }),

    /** USDB's charts of the session's song, best first. Once per song unless `force`. */
    findUsdbCharts: (sessionId: string, force = false) =>
      request<T.UsdbMatches>('POST', `/usdb/match/${sessionId}`, { body: { force }, silent: true }),

    /** Replaces the session's chart with USDB's chart `songId` (the replaced chart is kept as a backup). */
    useUsdbChart: (sessionId: string, songId: number) =>
      request<T.UsdbApplied>('POST', `/usdb/apply/${sessionId}`, { body: { song_id: songId } }),

    // ─── Upload ────────────────────────────────────
    uploadAudio: (file: File, signal: AbortSignal | null = null) =>
      request<T.UploadedAudio>('POST', '/upload', { body: form({ audio: file }), signal }),

    uploadCorrectedVocals: (sessionId: string, file: File, signal: AbortSignal | null = null) =>
      request<T.UploadedVocals>('POST', `/upload-vocals/${sessionId}`, { body: form({ vocals: file }), signal }),

    /** Replaces the full mix. The song is named after the file, to be confirmed; with `keepNames` it stays as it is named. */
    uploadMixAudio: (sessionId: string, file: File, signal: AbortSignal | null = null, keepNames = false) =>
      request<T.UploadedMix>('POST', `/upload-mix/${sessionId}`, {
        body: form({ audio: file, keep_names: keepNames ? 'true' : undefined }), signal,
      }),

    deleteAudio: (sessionId: string, type: 'original' | 'vocals' | 'instrumental') =>
      request<T.RemainingAudio>('DELETE', `/delete-audio/${sessionId}/${type}`),

    // ─── Memory ────────────────────────────────────
    getMemory: () => request<T.EngineMemory>('GET', '/memory', { silent: true }),

    /** Drops the loaded models; the next step that needs one loads it again. Status 403 from a page that isn't the app's. */
    releaseMemory: () => request<T.ReleasedMemory>('POST', '/memory/release'),

    // ─── Processing queue ──────────────────────────
    getProcessingQueue: () => request<T.Queue>('GET', '/processing-queue', { silent: true }),

    /** Stops the queue after the step that is running now, or lets it go on. */
    pauseQueue: (paused: boolean) =>
      request<{ paused: boolean }>('POST', `/processing-queue/${paused ? 'pause' : 'resume'}`),

    /** Takes a song out of the queue; the song stays. Status 409 while it is being processed. */
    removeQueuedSong: (sessionId: string) => request<T.Ok>('DELETE', `/processing-queue/${sessionId}`),

    /** What a retry would run again and what it would keep. Changes nothing. */
    planQueueRetry: (sessionId: string, retry: T.RetryRequest) =>
      request<T.RetryPlan>('POST', `/processing-queue/${sessionId}/retry`, { body: { ...retry, dry_run: true }, silent: true }),

    /** Queues a song again. The chart it has is kept as a backup. `artist` and `title` for a song that had none. Status 409
     * if it is in work or its chart is marked done, 400 if it can't be done like this. */
    retryQueuedSong: (sessionId: string, retry: T.RetryRequest & { artist?: string; title?: string }) =>
      request<T.RetryPlan>('POST', `/processing-queue/${sessionId}/retry`, { body: retry }),

    /** Queues several songs again in the same way. One that can't be retried doesn't stop the others. */
    retryQueuedSongs: (sessionIds: readonly string[], retry: T.RetryRequest) =>
      request<T.RetriedSongs>('POST', '/processing-queue/retry', { body: { ...retry, ids: sessionIds } }),

    /** Generates the chart of a song in the songs folder again, with a backup of the one it has. Starts at the lyrics unless
     * told otherwise and uses the folder's separated vocals. Status 409 if the chart is marked done. */
    queueLibraryChart: (folder: string, chart: string, retry: T.RetryRequest = {}) =>
      request<{ session_id: string } & T.RetryPlan>('POST', '/processing-queue/library', { body: { ...retry, folder, chart } }),

    /** Uploads a song and queues it. */
    queueSong: (file: File, language: string) =>
      request<T.UploadedAudio>('POST', '/upload', { body: form({ audio: file, queue_language: language }) }),

    queueYouTubeSong: (url: string, artist: string, title: string, language: string, language2 = '') =>
      request<{ session_id: string }>('POST', '/processing-queue/youtube', {
        body: form({ url, artist, title, language, language2 }),
      }),

    // ─── Vocals ────────────────────────────────────
    extractVocals: (sessionId: string, signal: AbortSignal | null = null) =>
      request<T.ExtractedVocals>('POST', `/extract-vocals/${sessionId}`, { signal }),

    /** "roformer" is better where voices overlap, slow, and downloads its model once. */
    streamExtractVocals: (
      sessionId: string, onEvent: (event: T.ExtractionEvent) => void, engine: T.SeparationEngine = 'demucs',
    ): StopStream =>
      openStream<T.ExtractionEvent>(`${baseUrl}/extract-vocals-stream/${sessionId}?engine=${encodeURIComponent(engine)}`, {
        onEvent,
        isLast: ({ phase }) => phase === 'done' || phase === 'error' || phase === 'cancelled',
        lost: lostConnection,
      }),

    /** Asks for the end of the separation; doesn't fail. */
    cancelExtractVocals: (sessionId: string) => cancel(`/cancel-extract/${sessionId}`),

    // ─── YouTube ───────────────────────────────────
    searchYouTube: (query: string, signal: AbortSignal | null = null) =>
      request<{ results: T.YouTubeVideo[] }>('POST', '/youtube/search', { body: { query }, signal }),

    inspectYouTube,

    /** Gets a video ready to play before it is chosen and returns its address: the engine relays a small version with
     * sound. The new app plays previews with its own player instead (plan, Phase 3). */
    previewYouTube: async (url: string, signal: AbortSignal | null = null) => {
      const { src } = await request<{ src: string }>('POST', '/youtube/preview', { body: { url }, signal });
      return `${mediaBaseUrl}${src}`;
    },

    streamYouTubeImport,

    /** `streamYouTubeImport` as a promise; aborting `signal` cancels the download and rejects with its reason. */
    downloadYouTubeAudio: async (
      url: string, sessionId: string | null, signal: AbortSignal,
      progress: (message: string, percent: number | null) => void,
    ) => {
      const video = await inspectYouTube(url, signal);
      signal.throwIfAborted();
      return new Promise<T.YouTubeAudioDone>((resolve, reject) => {
        const stop = streamYouTubeImport(video.video_id, sessionId, (event) => {
          if (event.phase === 'done' || event.phase === 'error') {
            signal.removeEventListener('abort', cancelDownload);
            if (event.phase === 'error') reject(streamError(event.message, event));
            else resolve(event);
          } else {
            progress(event.message, event.percent ?? null);
          }
        });
        function cancelDownload() {
          stop();
          reject(signal.reason);
        }
        signal.addEventListener('abort', cancelDownload, { once: true });
      });
    },

    /** Downloads the video of the session's YouTube link, for the export. */
    streamYouTubeVideo: (sessionId: string, onEvent: (event: T.YouTubeEvent<T.YouTubeVideoDone>) => void): StopStream =>
      youTubeStream(`/youtube/video-stream/${sessionId}`, onEvent),

    deleteYouTubeVideo: (sessionId: string) => request<T.Ok>('DELETE', `/youtube/video/${sessionId}`),

    /** The song's YouTube subtitles as lyrics. Without `lang`: the best track in the song's languages. `listOnly`: the
     * tracks only (`track` is the best one), nothing is downloaded. */
    getYouTubeSubtitles: (sessionId: string, lang = '', auto = false, listOnly = false) =>
      request<T.YouTubeSubtitles>('GET', `/youtube-subtitles/${sessionId}?${new URLSearchParams({
        lang, auto: String(auto), list_only: String(listOnly),
      })}`),

    // ─── Lyrics ────────────────────────────────────
    /** The lyrics heard in the vocals. Rejects with an AbortError when `signal` aborts or the engine was told to cancel;
     * aborting doesn't stop the engine: call `cancelTranscribe` too. */
    transcribeAudio: (
      sessionId: string, language = 'en', signal: AbortSignal | null = null, useCleaned = false, modelPreset = 'balanced',
    ) => new Promise<T.TranscriptionDone>((resolve, reject) => {
      if (signal?.aborted) throw abortError();
      let url = `${baseUrl}/transcribe-stream/${sessionId}?language=${encodeURIComponent(language)}`;
      if (useCleaned) url += '&use_cleaned=true';
      url += `&model_preset=${encodeURIComponent(modelPreset)}`;
      log?.log(`[API] SSE ${url}`);
      const source = new EventSource(url);

      const fail = (error: unknown) => {
        end();
        reject(error);
      };
      const abort = () => fail(abortError());
      const end = () => {
        source.close();
        signal?.removeEventListener('abort', abort);
      };
      signal?.addEventListener('abort', abort);

      // Not `openStream`: an unreadable message ends this one
      source.onmessage = (message: MessageEvent<string>) => {
        try {
          const event = JSON.parse(message.data) as T.TranscriptionEvent;
          if (event.phase === 'done') {
            end();
            resolve(event);
          } else if (event.phase === 'error') {
            fail(streamError(event.message || 'Transcription failed', event));
          } else if (event.phase === 'cancelled') {
            abort();
          }
        } catch (error) {
          fail(error);
        }
      };
      source.onerror = () => fail(new Error('Connection to server lost during transcription'));
    }),

    /** Asks for the end of the transcription; doesn't fail. */
    cancelTranscribe: (sessionId: string) => cancel(`/cancel-transcribe/${sessionId}`),

    submitLyrics: (sessionId: string, lyrics: string, artist: string, title: string, language: string) =>
      request<T.SubmittedLyrics>('POST', `/lyrics/${sessionId}`, { body: form({ lyrics, artist, title, language }) }),

    /** "Which song is this?": a proposal and matching songs online, from the song's names (or `query`). */
    identifySong: (sessionId: string, query = '') =>
      request<T.IdentifiedSong>('POST', `/song-identify/${sessionId}`, { body: query ? { query } : {} }),

    getLyricsSources: (sessionId: string) =>
      request<T.LyricsSources>('GET', `/lyrics-sources/${sessionId}`, { silent: true }),

    saveLyricsSources: (sessionId: string, changes: T.LyricsSourcesUpdate) =>
      request<T.Ok>('PUT', `/lyrics-sources/${sessionId}`, { body: changes, silent: true }),

    /** Lyrics on LRCLIB. With a session, matches of its song's length come first. */
    searchLyricsOnline: (sessionId: string | null, artist: string, title: string) =>
      request<T.LyricsSearch>('GET', `/lyrics-search/${sessionId || 'none'}?${new URLSearchParams({ artist, title })}`),

    /** `language2`: a song's second language; each line is then split with the rules of the language it is in. */
    hyphenateLyrics: (lyrics: string, language = 'en', language2 = '') =>
      request<T.HyphenatedLyrics>('POST', '/hyphenate', {
        body: form({ lyrics, language, language2: language2 || undefined }),
      }),

    getTestLyrics: () => request<{ lyrics: string }>('GET', '/test-lyrics'),

    // ─── Generation ────────────────────────────────
    /** Generates and answers when the chart is finished (minutes). `pollGenerate` doesn't depend on one connection. */
    generateUltrastar: (sessionId: string, signal: AbortSignal | null = null) =>
      request<T.GeneratedChart>('POST', `/generate/${sessionId}`, { signal }),

    /** Without pitch and alignment: the syllables spread evenly. */
    generateLyricsOnly: (sessionId: string, signal: AbortSignal | null = null) =>
      request<T.GeneratedChart>('POST', `/generate-lyrics-only/${sessionId}`, { signal }),

    /** A chart without notes. */
    generateEmptyUltrastar: (sessionId: string) => request<T.EmptyChart>('POST', `/generate/empty/${sessionId}`),

    /** Follows a generation that was started. */
    streamGenerate: (sessionId: string, onEvent: (event: T.GenerationEvent) => void): StopStream =>
      openStream(`${baseUrl}/generate-stream/${sessionId}`, {
        onEvent,
        isLast: ({ type }) => type === 'done' || type === 'error',
        lost: { type: 'error', message: 'Connection lost' },
      }),

    startGenerate,

    /** Generates the chart and asks for the result until there is one. Rejects with an AbortError when `signal` aborts or
     * the generation was cancelled; aborting doesn't stop the engine: call `cancelGeneration` too. Rejects with the error of
     * the request when the session is gone, or when the engine didn't answer a few times in a row. */
    pollGenerate: async (
      sessionId: string,
      onStatus?: ((status: T.SessionStatus, progress: T.GenerationProgress | null) => void) | null,
      signal?: AbortSignal | null,
      useCleaned = false,
    ): Promise<GenerationDone> => {
      if (signal?.aborted) throw abortError();
      await startGenerate(sessionId, useCleaned);
      for (let lost = 0; ;) {
        await wait(pollIntervalMs, signal);
        if (signal?.aborted) throw abortError();
        let data: T.GenerationResult;
        try {
          data = await request<T.GenerationResult>('GET', `/generate/result/${sessionId}`, { silent: true });
        } catch (error) {
          const refused = error instanceof EngineError && error.status < 500;
          if (refused || ++lost === MAX_LOST_POLLS) throw error;
          continue;
        }
        lost = 0;
        onStatus?.(
          'current_status' in data ? data.current_status : data.status,
          data.status === 'pending' ? data.progress : null,
        );
        if (data.status === 'ok') return { ...data, type: 'done' };
        if (data.status === 'error') throw new Error(data.message || 'Generation failed');
        if (data.status === 'cancelled') throw abortError();
      }
    },

    getGenerationResult: (sessionId: string) => request<T.GenerationResult>('GET', `/generate/result/${sessionId}`),

    /** Asks for the end of the generation; doesn't fail. */
    cancelGeneration: (sessionId: string) => cancel(`/cancel/${sessionId}`),

    // ─── Editor ────────────────────────────────────
    getEditorData: (sessionId: string) => request<T.EditorData>('GET', `/editor-data/${sessionId}`),

    saveEditorState: (
      sessionId: string, notes: readonly T.EditorNote[], bpm: number, gapMs: number,
      extraHeaders: readonly T.HeaderEntry[] = [], cleanupSegments: readonly T.CleanupSegment[] = [],
    ) => request<T.SavedEditor>('POST', `/save-editor/${sessionId}`, {
      body: { notes, bpm, gap_ms: gapMs, extra_headers: extraHeaders, cleanup_segments: cleanupSegments },
    }),

    /** Keeps a correction as an example for later improvements; any fields. */
    saveCorrections: (sessionId: string, corrections: object) =>
      request<T.Ok & { saved: string }>('POST', `/corrections/${sessionId}`, { body: corrections }),

    /** The words heard between two times. */
    getLiveWordsWindow: (sessionId: string, startSec: number, endSec: number) =>
      request<T.LiveWords>('GET', `/live-words-window/${sessionId}?start_sec=${startSec}&end_sec=${endSec}`),

    /** Writes the vocals with the given ranges muted. */
    generateCleanedAudio: (sessionId: string, cleanupSegments: readonly T.CleanupSegment[]) =>
      request<T.CleanedAudio>('POST', `/generate-cleaned-audio/${sessionId}`, { body: { cleanup_segments: cleanupSegments } }),

    suggestVibrato: (sessionId: string, options: T.VibratoRequest) =>
      request<T.VibratoSuggestion>('POST', `/vibrato-suggest/${sessionId}`, { body: options }),

    // ─── The editor's own calls ────────────────────
    /** Changes the edited vocals ("create" copies the vocals into them, "delete" removes them). */
    editVocal: (sessionId: string, edit: T.VocalEdit) => request<T.EditedVocal>('POST', `/edit-vocal/${sessionId}`, {
      body: form({
        op: edit.op,
        ...('start_ms' in edit && { start_ms: String(edit.start_ms), end_ms: String(edit.end_ms) }),
        ...(edit.op === 'splice' && {
          playback_rate: edit.playback_rate === undefined ? undefined : String(edit.playback_rate),
          recording: recordingFile(edit.recording, 'recording'),
        }),
      }),
    }),

    /** Puts the vocals before any edit back in a range. A `note` in the answer says that nothing was done. */
    restoreSegment: (sessionId: string, startMs: number, endMs: number) =>
      request<T.RestoredSegment>('POST', `/restore-segment/${sessionId}`, { body: { start_ms: startMs, end_ms: endMs } }),

    /** Generates the notes of a range from its lyrics. Nothing is saved. */
    generateSegment: (sessionId: string, segment: T.SegmentGenerateRequest) =>
      request<T.GeneratedSegment>('POST', `/segment-generate/${sessionId}`, { body: segment }),

    /** The lyrics heard in a range. */
    previewSegment: (sessionId: string, segment: T.SegmentPreviewRequest) =>
      request<T.SegmentPreview>('POST', `/segment-preview/${sessionId}`, { body: segment }),

    /** The lyrics heard in a recording that isn't in the song yet. */
    previewRecording: (sessionId: string, recording: Blob, language: string) =>
      request<T.SegmentPreview>('POST', `/segment-preview-upload/${sessionId}`, {
        body: form({ recording: recordingFile(recording, 'segment_preview'), language }),
      }),

    /** Keeps a computed pitch line with the session; without frames it is removed. */
    savePitchLine: (sessionId: string, type: T.PitchLineKind, frames: readonly T.PitchFrame[], sourceUrl: string) =>
      request<T.Ok>('POST', `/sessions/${sessionId}/pitch-line`, { body: { type, frames, source_url: sourceUrl } }),

    /** Keeps what a microphone test heard, with its recording. */
    saveMicTrail: (sessionId: string, trail: object, audio?: Blob | null) =>
      request<T.SavedMicTrail>('POST', `/save-mic-trail/${sessionId}`, {
        body: form({
          trail: JSON.stringify(trail),
          audio: audio ? new File([audio], 'mic-recording.webm', { type: audio.type }) : undefined,
        }),
      }),

    /** The bytes of an audio address of this client, for drawing. */
    downloadAudio: async (url: string, signal: AbortSignal | null = null) => {
      const response = await fetch(url, { signal });
      return response.arrayBuffer();
    },

    listBackups: (sessionId: string) =>
      request<T.Ok & { backups: T.Backup[] }>('GET', `/sessions/${sessionId}/backups`),

    /** `auto`: one of the backups the editor makes by itself; only the newest of those are kept. */
    createBackup: (sessionId: string, { auto = false } = {}) =>
      request<T.Ok & { backup: T.Backup }>('POST', `/sessions/${sessionId}/backup${auto ? '?auto=true' : ''}`),

    restoreBackup: (sessionId: string, ts: number) =>
      request<T.RestoredBackup>('POST', `/sessions/${sessionId}/backup/${ts}/restore`),

    deleteBackup: (sessionId: string, ts: number) => request<T.Ok>('DELETE', `/sessions/${sessionId}/backup/${ts}`),

    // ─── Storage ───────────────────────────────────
    getStorageInfo: () => request<T.StorageInfo>('GET', '/storage-info'),

    cleanupOrphans: () => request<T.CleanupReport>('POST', '/cleanup-orphans'),

    cleanupDebugData: () => request<T.CleanupReport>('POST', '/cleanup-debug'),

    deleteModelCache: (path: string) => request<T.Ok & { deleted: string }>('DELETE', '/model-cache', { body: { path } }),

    // ─── Export ────────────────────────────────────
    /** The chart's files; `correctedContent` replaces the chart's text first. */
    exportFiles: (sessionId: string, correctedContent: string | null = null) =>
      request<T.ExportedFiles>('POST', `/export/${sessionId}`, {
        body: correctedContent ? form({ corrected_content: correctedContent }) : null,
      }),

    /** Writes the song as a folder "Artist - Title" inside `folder`. Status 409 if it exists and not `replace`. */
    exportToFolder: (
      sessionId: string, folder: string, include: T.ExportInclude, replace = false, audioFormat: T.AudioFormat = 'mp3',
    ) => request<T.Ok & { path: string }>('POST', `/export-folder/${sessionId}`, {
      body: { folder, include, replace, audio_format: audioFormat },
    }),

    /** Saves one file of the song at `path`. Audio files and the chart's audio names are in `audioFormat`. */
    exportToFile: (
      sessionId: string, kind: T.ExportKind, path: string, include: T.ExportInclude = {},
      audioFormat: T.AudioFormat = 'mp3',
    ) => request<T.Ok & { path: string }>('POST', `/export-file/${sessionId}`, {
      body: { kind, path, include, audio_format: audioFormat },
    }),

    // ─── Song assets: cover, background, video ─────
    getAssetsMeta: (sessionId: string) => request<T.SongAssets>('GET', `/assets/${sessionId}`, { silent: true }),

    /** Saves all of them: a field that is left out is removed from the song. */
    saveAssetsMeta: (sessionId: string, assets: T.SongAssetsUpdate) => request<T.Ok>('POST', `/assets/${sessionId}`, {
      body: {
        genre: '', year: '', edition: '', creator: '', vocals_header: '', instrumental_header: '', ...assets,
      },
    }),

    uploadCover: (sessionId: string, image: Blob) =>
      request<T.Ok>('POST', `/cover/${sessionId}`, { body: form({ image: new File([image], 'cover.jpg', { type: image.type }) }) }),

    deleteCover: (sessionId: string) => request<T.Ok>('DELETE', `/cover/${sessionId}`),

    uploadBgImage: (sessionId: string, image: Blob) =>
      request<T.Ok>('POST', `/bgimage/${sessionId}`, {
        body: form({ image: new File([image], 'background.jpg', { type: image.type }) }),
      }),

    deleteBgImage: (sessionId: string) => request<T.Ok>('DELETE', `/bgimage/${sessionId}`),

    // ─── Addresses ─────────────────────────────────
    getAudioUrl: (sessionId: string, type: T.AudioType) => {
      const url = `${mediaBaseUrl}/preview-audio/${sessionId}/${type}`;
      log?.log(`[API] Audio URL: ${url}`);
      return url;
    },

    /** One audio file of the song as a download in the export's format. */
    getExportAudioUrl: (
      sessionId: string, kind: 'original' | 'vocals' | 'edited' | 'instrumental', audioFormat: T.AudioFormat = 'mp3',
    ) => `${baseUrl}/export-audio/${sessionId}/${kind}?audio_format=${encodeURIComponent(audioFormat)}`,

    getDownloadUrl: (sessionId: string, fileType: 'txt' | 'usdb' | 'midi' | 'summary') =>
      `${baseUrl}/download/${sessionId}/${fileType}`,

    getDownloadZipUrl: (sessionId: string) => `${baseUrl}/download-zip/${sessionId}`,

    getDownloadVideoUrl: (sessionId: string) => `${baseUrl}/download-video/${sessionId}`,

    getCoverUrl: (sessionId: string) => `${baseUrl}/cover/${sessionId}`,

    getBgImageUrl: (sessionId: string) => `${baseUrl}/bgimage/${sessionId}`,
  };

  async function cancel(path: string): Promise<void> {
    await request('POST', path).catch(() => {});
  }
}

/** A recording as a file whose ending says its format; the engine decodes by it. */
function recordingFile(recording: Blob, name: string): File {
  const extension = recording.type.includes('wav') ? 'wav' : recording.type.includes('mp4') ? 'mp4' : recording.type.includes('ogg') ? 'ogg' : 'webm';
  return new File([recording], `${name}.${extension}`, { type: recording.type });
}
