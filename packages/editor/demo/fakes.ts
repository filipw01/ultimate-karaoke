/** An engine, a sound and an app that only pretend: for the tests and the demo page. */
import { isNote, notesToUltrastar, tagsHeader } from '@uk/chart';
import { openChart } from '@uk/editor-model';
import type { Peaks, PitchTrack } from '@uk/editor-view';
import { EngineError } from '@uk/engine-client';
import type {
  Backup, CleanupSegment, DownloadEvent, EditorData, EditorNote, EngineDownload, HeaderEntry, Quality, Queue, QueueItem, SegmentGenerateRequest, SegmentPreviewRequest, SongAssets, SongOutput, SongOutputOptions, StopStream,
  TagsAndDraft, UsdbChart, VibratoRequest, VocalEdit,
} from '@uk/engine-client';
import type { Addresses, AudioPlan, EditorSound, Microphone, MicrophoneMessage, Mix, MixSource, PlaybackMessage, SongRange, Source } from '../src/audio.ts';
import type { EditorEngine } from '../src/engine.ts';
import type { SettingsStore, VideoPreview, VideoPreviewHost, VideoPreviewView } from '../src/host.ts';

// ──── The engine ────

/** Notes of a draft the engine is sure of, with something else in it. */
export const qualityOf = (changes: Partial<Quality> = {}): Quality => ({
  syllables: 200, notes: 210, game_notes: 190, methods: { ctc: 1 }, low_confidence: { syllables: 0, share: 0, lines: [] },
  lines: { count: 30, median: 7, longest: 12, long: [] },
  voice: { sung_sec: 90, without_note_sec: 0, notes_without_voice: 0, longest_gap: null },
  tempo: { song_bpm: 75, chart_bpm: 300, chart_factor: 1, refined: false, heard: [75, 75], halved: 0, doubled: 0 }, ...changes,
});

/** A song's row in the queue with these. */
export const draftWith = (changes: Partial<Quality>, lyrics_match: QueueItem['lyrics_match'] = null): Partial<QueueItem> => ({
  steps: [{ step: 'write', state: 'done', settings: {}, reused: false, seconds: 1, error: null, quality: qualityOf(changes) }], lyrics_match,
});

export const WORD_MODEL: EngineDownload = {
  id: 'words-pl', name: 'Word model (Polish)', used_for: 'when each word is sung', source: 'huggingface.co', bytes: 1_262_097_815, licence: 'Apache-2.0',
  non_commercial: false, in_setup: false, installed: false,
};
export const WHISPER: EngineDownload = {
  ...WORD_MODEL, id: 'whisper-medium', name: 'Whisper (medium)', bytes: 1_527_906_378, licence: 'CC-BY-NC-4.0', non_commercial: true,
};

export interface FakeSong {
  title: string;
  artist: string;
  language: string;
  tags: string[];
  draft: boolean;
  text: string;
  bpm: number;
  gapMs: number;
  seconds: number;
  cleanup: CleanupSegment[];
  /** The edited vocals as the engine would have them: what was done to them. null: there are none. */
  edited: string[] | null;
  backups: (Backup & { text: string })[];
  video: { include_video: boolean; video_url: string; video_gap: number };
  pictures: { cover?: string; background?: string };
}

const header = (text: string, key: string): string => new RegExp(`^\\uFEFF?#${key}:(.*)`, 'mi').exec(text)?.[1]?.trim() ?? '';
const number = (text: string, key: string): number => parseFloat(header(text, key).replace(',', '.'));

export function songOf(text: string, seconds = 240): FakeSong {
  const { song } = openChart({ ultrastar_content: text, bpm: 300, gap_ms: 0, audio_duration: seconds });
  return {
    ...song, tags: [...song.tags], text, seconds, cleanup: [], edited: null, backups: [], pictures: {},
    video: { include_video: true, video_url: '', video_gap: 0 },
    bpm: number(text, 'BPM') || 300, gapMs: Math.trunc(number(text, 'GAP')) || 0,
  };
}

/** What the engine writes into the song's file. */
const fileOf = (song: FakeSong, notes: readonly EditorNote[], headers: readonly HeaderEntry[]): string => [
  `#TITLE:${song.title}`, `#ARTIST:${song.artist}`, `#LANGUAGE:${song.language}`, `#BPM:${song.bpm}`, `#GAP:${song.gapMs}`,
  ...headers.map(h => `#${h.key}:${h.value}`), `#TAGS:${tagsHeader(song.tags, song.draft)}`, notesToUltrastar(notes), 'E',
].join('\n');

type Answer<K extends keyof EditorEngine> = EditorEngine[K] extends (...args: never[]) => Promise<infer T> ? T : never;

export class FakeEngine implements EditorEngine {
  readonly songs: Record<string, FakeSong>;
  readonly calls: string[] = [];
  /** Each call fails with this. */
  failure: string | null = null;
  onlyWritingFails = false;
  /** Each call waits for this. */
  wait: () => Promise<void> = () => Promise.resolve();
  sources: Partial<EditorData> = {};
  /** What USDB has; asked once for each song. */
  usdb: UsdbChart[] = [];
  /** The words the engine hears, and how it divides them. */
  heard = ['hello world'];
  divided: Record<string, string> = { 'hello world': 'hel-lo world' };
  folderError: string | null = null;

  readonly #lookedUp = new Set<string>();

  constructor(songs: Record<string, FakeSong>) {
    this.songs = songs;
  }

  async #answer(call: string, id: string, { reads = false } = {}): Promise<FakeSong> {
    this.calls.push(call);
    await this.wait();
    if (this.failure && !(reads && this.onlyWritingFails)) throw Object.assign(new Error(this.failure), { detail: this.failure });
    if (/^words/.test(call) && this.missing.length) {
      throw new EngineError(409, `To go on, this has to be downloaded first: ${this.missing.map(d => d.name).join(', ')}.`, this.missing);
    }
    const song = this.songs[id];
    if (!song) throw new Error(`no song ${id}`);
    return song;
  }

  /** Every song's row in the engine's queue; null: they aren't there. */
  queued: Partial<QueueItem> | null = null;

  readonly getProcessingQueue = async (): Promise<Queue> => ({
    items: this.queued ? Object.keys(this.songs).map(id => ({ id, steps: [], lyrics_match: null, ...this.queued }) as unknown as QueueItem) : [],
    paused: false,
  });

  /** What has to be downloaded before the engine can listen. */
  missing: EngineDownload[] = [];
  /** The next download breaks off with this. */
  downloadFailure: string | null = null;
  /** A download goes on with each call of this, in percent. */
  stepDownload: (percent: number) => void = () => {};

  readonly streamDownload = (id: string, onEvent: (event: DownloadEvent) => void): StopStream => {
    this.calls.push(`download ${id}`);
    let on = true;
    this.stepDownload = percent => {
      const part = this.missing.find(d => d.id === id);
      if (!on || !part) return;
      if (this.downloadFailure) {
        const message = this.downloadFailure;
        [on, this.downloadFailure] = [false, null];
        return onEvent({ phase: 'error', message });
      }
      if (percent < 100) return onEvent({ phase: 'download', percent, done: part.bytes * percent / 100, total: part.bytes });
      on = false;
      this.missing = this.missing.filter(d => d !== part);
      onEvent({ phase: 'done', download: { ...part, installed: true } });
    };
    return () => {
      on = false;
      this.calls.push(`download ${id} stopped`);
    };
  };

  readonly getEditorData = async (id: string): Promise<EditorData> => {
    const song = await this.#answer('load', id, { reads: true });
    return {
      status: 'ok', session_id: id, bpm: song.bpm, gap_ms: song.gapMs, beat_phase_ms: 0, audio_duration: song.seconds, syllable_timings: [],
      ultrastar_content: song.text, vocal_url: '', has_edits: false, edit_count: 0, last_saved: null, cleanup_segments: song.cleanup,
      cleaned_audio_available: false, has_vocal_splice: false, has_original_demucs: false, pitch_line_blue: null, pitch_line_green: null,
      has_vocals: true, has_original: true, has_edited_vocal: song.edited !== null, ...this.sources,
    } as EditorData;
  };

  readonly saveEditorState = async (
    id: string, notes: readonly EditorNote[], bpm: number, gapMs: number, headers: readonly HeaderEntry[] = [],
    cleanup: readonly CleanupSegment[] = [],
  ): Promise<Answer<'saveEditorState'>> => {
    const song = await this.#answer('save', id);
    Object.assign(song, { bpm, gapMs, cleanup: [...cleanup] });
    song.text = fileOf(song, notes, headers);
    return { status: 'ok', session_id: id } as Answer<'saveEditorState'>;
  };

  readonly updateMetadata = async (
    id: string, artist: string, title: string, language?: string, second?: string | null,
  ): Promise<Answer<'updateMetadata'>> => {
    const song = await this.#answer(`metadata ${artist} - ${title} ${language} ${second}`, id);
    Object.assign(song, { artist, title });
    return {} as Answer<'updateMetadata'>;
  };

  readonly setSongTags = async (id: string, changes: Partial<TagsAndDraft>): Promise<TagsAndDraft> => {
    const song = await this.#answer(`tags ${changes.tags?.join()} ${changes.draft}`, id);
    Object.assign(song, changes);
    return { tags: song.tags, draft: song.draft };
  };

  // ──── The edited vocals ────

  readonly editVocal = async (id: string, edit: VocalEdit): Promise<Answer<'editVocal'>> => {
    const rate = 'playback_rate' in edit && edit.playback_rate !== 1 ? ` at ${edit.playback_rate}` : '';
    const what = 'start_ms' in edit ? `${edit.op} ${Math.round(edit.start_ms)}-${Math.round(edit.end_ms)}${rate}` : edit.op;
    const song = await this.#answer(`vocal ${what}`, id);
    if (edit.op === 'create') song.edited = [];
    else if (edit.op === 'delete') song.edited = null;
    else if (!song.edited) throw new Error('edited_vocal does not exist');
    else song.edited.push(what);
    return { status: 'ok', op: edit.op };
  };

  readonly restoreSegment = async (id: string, startMs: number, endMs: number): Promise<Answer<'restoreSegment'>> => {
    await this.#answer(`vocals restore ${startMs}-${endMs}`, id);
    return { status: 'ok' };
  };

  // ──── Listening ────

  readonly previewSegment = async (id: string, { start_ms, end_ms, language, audio_source = 'vocals' }: SegmentPreviewRequest): Promise<Answer<'previewSegment'>> => {
    await this.#answer(`words ${Math.round(start_ms)}-${Math.round(end_ms)} ${language} ${audio_source}`, id);
    return { status: 'ok', lyrics_lines: this.heard, confidence: 0.87, engine: 'fake', source_type: '', audio_source };
  };

  readonly previewRecording = async (id: string, _recording: Blob, language = 'auto'): Promise<Answer<'previewRecording'>> => {
    await this.#answer(`words of the recording ${language}`, id);
    return { lyrics_lines: this.heard } as Answer<'previewRecording'>;
  };

  readonly hyphenateLyrics = async (lyrics: string, language = 'en'): Promise<Answer<'hyphenateLyrics'>> => {
    this.calls.push(`hyphenate ${language}`);
    const lines = lyrics.split('\n').map(original => ({ original, hyphenated: this.divided[original] ?? original, syllable_count: 0 }));
    return { status: 'ok', lines, hyphenated: lines.map(l => l.hyphenated).join('\n') } as Answer<'hyphenateLyrics'>;
  };

  /** One note for each syllable, evenly. */
  readonly generateSegment = async (
    id: string, { start_ms, end_ms, lyrics, language, audio_source = 'vocals' }: SegmentGenerateRequest,
  ): Promise<Answer<'generateSegment'>> => {
    const song = await this.#answer(`notes ${Math.round(start_ms)}-${Math.round(end_ms)} ${language} ${audio_source}`, id);
    const syllables = lyrics.split(/\s+/).flatMap(word => word.split('-').map((text, i, all) => (i === all.length - 1 ? `${text} ` : text)));
    const each = (end_ms - start_ms) / 1000 / syllables.length;
    const timings = syllables.map((syllable, i) => ({ syllable, start: start_ms / 1000 + i * each, end: start_ms / 1000 + (i + 0.8) * each }));
    const beat = (seconds: number) => Math.round((seconds * 1000 - song.gapMs) * song.bpm / 15000);
    return {
      status: 'ok', start_ms, end_ms, audio_source, syllable_timings: timings, notes: timings.map(({ syllable, start, end }, i) => {
        const [startBeat, duration, pitch] = [beat(start), Math.max(1, beat(end) - beat(start)), 60 + i % 5];
        return { id: i, startBeat, duration, pitch, syllable, isRap: false, confidence: 1, original: { startBeat, duration, pitch } };
      }),
    } as unknown as Answer<'generateSegment'>;
  };

  readonly suggestVibrato = async (
    id: string, { start_ms, end_ms, audio_source = 'vocals', max_segments = 8 }: VibratoRequest,
  ): Promise<Answer<'suggestVibrato'>> => {
    await this.#answer(`vibrato ${Math.round(start_ms)}-${Math.round(end_ms)} ${audio_source} ${max_segments}`, id);
    const each = (end_ms - start_ms) / 4000;
    return {
      status: 'ok', start_ms, end_ms, audio_source,
      segments: [60, 62, 60, 61].map((pitch, i) => ({ start_sec: start_ms / 1000 + i * each, end_sec: start_ms / 1000 + (i + 1) * each, pitch })),
    };
  };

  // ──── Backups, USDB ────

  readonly listBackups = async (id: string): Promise<Answer<'listBackups'>> =>
    ({ status: 'ok', backups: [...(await this.#answer('backups', id, { reads: true })).backups] });

  readonly createBackup = async (id: string, { auto = false } = {}): Promise<Answer<'createBackup'>> => {
    const song = await this.#answer(`backup${auto ? ' auto' : ''}`, id);
    const ts = Math.max(Date.now(), (song.backups[0]?.ts ?? 0) + 1);
    const backup = { ts, filename: `backup_${ts}.txt`, size_bytes: song.text.length, is_auto: auto, text: song.text };
    song.backups.unshift(backup);
    return { status: 'ok', backup };
  };

  readonly restoreBackup = async (id: string, ts: number): Promise<Answer<'restoreBackup'>> => {
    const song = await this.#answer('restore', id);
    const { text } = song.backups.find(backup => backup.ts === ts)!;
    this.#replace(song, text);
    return { status: 'ok', bpm: song.bpm, gap_ms: song.gapMs, ultrastar_content: text };
  };

  #replace(song: FakeSong, text: string): void {
    Object.assign(song, { text, bpm: number(text, 'BPM'), gapMs: Math.trunc(number(text, 'GAP')) || 0 });
  }

  readonly deleteBackup = async (id: string, ts: number): Promise<Answer<'deleteBackup'>> => {
    const song = await this.#answer('delete backup', id);
    song.backups = song.backups.filter(backup => backup.ts !== ts);
    return { status: 'ok' };
  };

  readonly findUsdbCharts = async (id: string): Promise<Answer<'findUsdbCharts'>> => {
    if (this.#lookedUp.has(id)) return { status: 'skipped', matches: [] };
    this.#lookedUp.add(id);
    return { status: 'ok', matches: this.usdb };
  };

  readonly useUsdbChart = async (id: string, songId: number): Promise<Answer<'useUsdbChart'>> => {
    const song = await this.#answer(`usdb ${songId}`, id);
    this.#replace(song, `#TITLE:${song.title}\n#ARTIST:${song.artist}\n#BPM:${song.bpm}\n#GAP:${song.gapMs}\n* 0 8 72 USDB\nE`);
    return { status: 'ok', song_id: songId, note_count: 1 };
  };

  // ──── Folder, video, pictures ────

  trail: object | null = null;

  readonly saveMicTrail = async (id: string, trail: object): Promise<Answer<'saveMicTrail'>> => {
    await this.#answer('trail', id);
    this.trail = trail;
    return { status: 'ok', filename: `mic_trail_${id}_1.json` };
  };

  readonly getSongOutput = async (id: string): Promise<SongOutput> =>
    ({ path: `/songs/${this.songs[id]!.artist} - ${this.songs[id]!.title}`, saving: false, error: this.folderError, video_status: null, ...this.songs[id]!.video });

  readonly syncSongOutput = async (id: string, { include_video = true, video_url = '', video_gap = 0 }: SongOutputOptions = {}): Promise<SongOutput> => {
    (await this.#answer(`output ${include_video} ${video_url} ${video_gap}`, id)).video = { include_video, video_url, video_gap };
    return this.getSongOutput(id);
  };

  readonly searchYouTube = async (query: string): Promise<Answer<'searchYouTube'>> => ({
    results: [1, 2, 3].map(n => ({
      url: `https://www.youtube.com/watch?v=made-up-id${n}`, title: `${query} (video ${n})`, channel: 'A channel', duration: 180 + n, thumbnail: '', song: { artist: '', title: '' },
    })),
  });

  readonly getAssetsMeta = async (id: string): Promise<SongAssets> => {
    const { cover, background } = this.songs[id]!.pictures;
    return { cover_ext: cover ? '.jpg' : '', background_ext: background ? '.jpg' : '' } as SongAssets;
  };

  async #picture(call: string, id: string, which: 'cover' | 'background', image: Blob | null): Promise<{ status: 'ok' }> {
    const { pictures } = await this.#answer(call, id);
    if (image) pictures[which] = URL.createObjectURL(image);
    else delete pictures[which];
    return { status: 'ok' };
  }

  readonly uploadCover = (id: string, image: Blob) => this.#picture('cover', id, 'cover', image);
  readonly deleteCover = (id: string) => this.#picture('delete cover', id, 'cover', null);
  readonly uploadBgImage = (id: string, image: Blob) => this.#picture('background', id, 'background', image);
  readonly deleteBgImage = (id: string) => this.#picture('delete background', id, 'background', null);
  /** With a #: what is put behind it to get past the browser's memory is nothing to a made-up address. */
  readonly getCoverUrl = (id: string): string => `${this.songs[id]!.pictures.cover ?? ''}#`;
  readonly getBgImageUrl = (id: string): string => `${this.songs[id]!.pictures.background ?? ''}#`;

  readonly getAudioUrl: EditorEngine['getAudioUrl'] = (id, type) => `fake://${id}/${type}`;
}

// ──── The sound ────

export interface FakeAudioOptions {
  readonly now: () => number;
  readonly durationMs: number;
  /** How far ahead its messages are, as with a real sound buffer. */
  readonly latencyMs?: number;
  readonly peaks?: (source: MixSource) => Peaks;
  /** What somebody sings into the microphone while the song plays. */
  readonly voice?: readonly VoiceSample[];
  /** The vocals' pitch, raw and in whole notes. */
  readonly pitches?: (source: Source, whole: boolean) => PitchTrack;
}

/** Ms of the song; the pitch as the game scores it and as it was sung, null: none; the level. */
export type VoiceSample = readonly [ms: number, note: number | null, pitch: number | null, level: number];

interface Recording {
  readonly passage: SongRange;
  /** What is set again afterwards. */
  readonly loop: SongRange | null;
  readonly speed: number;
  readonly end: (take: Blob | null) => void;
  readonly fail: (error: Error) => void;
}

const NO_PITCH: PitchTrack = { timesMs: [], pitches: [], stepMs: 25 };

/** Plays nothing, but says what a core would say. `tick` has to be called about 20 times a second. */
export class FakeAudio implements EditorSound {
  readonly calls: string[] = [];
  mix: Mix | null = null;
  plan: AudioPlan | null = null;
  addresses: Addresses | null = null;
  /** What the engine gives no sound for. */
  missing: MixSource[] = [];
  failure: string | null = null;
  /** What is plugged in. */
  mics: Microphone[] = [{ id: 'left|USB mic', name: 'USB mic', isDefault: true }];
  openMic: string | null = null;
  gain = 1;
  /** The next recording drops something. */
  gaps = false;

  readonly #options: FakeAudioOptions;
  readonly #listeners = new Set<(message: PlaybackMessage) => void>();
  #playing = false;
  #position = 0;
  #since = 0;
  #speed = 1;
  #loop: SongRange | null = null;
  #jump = 0;
  #jumpAt = 0;
  readonly #micListeners = new Set<(message: MicrophoneMessage) => void>();
  #sungUntil = 0;
  #recording: Recording | null = null;
  #take: Blob | null = null;
  #listening: { readonly endsAt: number; readonly end: () => void } | null = null;

  constructor(options: FakeAudioOptions) {
    this.#options = options;
  }

  async #call(text: string): Promise<void> {
    this.calls.push(text);
    if (this.failure) throw new Error(this.failure);
    if (this.#recording && /^(play|pause|seek|loop|speed|scrub|tone|take|mic)/.test(text)) throw new Error('Not while a passage is being recorded');
  }

  #now(): number {
    const loop = this.#loop;
    const songMs = this.#position + (this.#options.now() - this.#since) * this.#speed;
    if (!this.#playing) return this.#position;
    if (!loop || this.#position >= loop.endMs || songMs < loop.endMs) return songMs;
    return loop.startMs + (songMs - loop.endMs) % (loop.endMs - loop.startMs);
  }

  #say(): void {
    const message: PlaybackMessage = {
      playing: this.#playing, atMs: this.#options.now() + (this.#options.latencyMs ?? 60), positionMs: this.#now(), speed: this.#speed,
      loop: this.#loop, jump: this.#jump, jumpAtMs: this.#jumpAt,
    };
    for (const listener of this.#listeners) listener(message);
  }

  #change(change: () => void): void {
    this.#position = this.#now();
    this.#since = this.#options.now();
    change();
    this.#jump++;
    this.#jumpAt = this.#options.now() + (this.#options.latencyMs ?? 60);
    this.#say();
  }

  tick(): void {
    this.#sing();
    if (this.#listening && this.#options.now() >= this.#listening.endsAt) this.#listening.end();
    if (this.#recording && this.#now() >= this.#recording.passage.endMs) return this.#finish(true);
    if (!this.#playing) return;
    if (this.#now() < this.#options.durationMs) return this.#say();
    this.#change(() => {
      this.#playing = false;
      this.#position = this.#options.durationMs;
    });
  }

  async open({ addresses }: { addresses: Addresses }): Promise<{ durationMs: number }> {
    await this.#call('open');
    this.addresses = addresses;
    return { durationMs: this.#options.durationMs };
  }

  async close(): Promise<void> {
    await this.#call('close');
    this.#finish(false);
    this.#playing = false;
    this.openMic = null;
  }

  onMessage(listener: (message: PlaybackMessage) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  async play(): Promise<void> {
    await this.#call('play');
    this.#listening?.end();
    this.#change(() => {
      this.#playing = true;
      if (this.#position >= this.#options.durationMs) this.#position = 0;
    });
  }

  async pause(): Promise<void> {
    await this.#call('pause');
    this.#change(() => (this.#playing = false));
  }

  async seek(ms: number): Promise<void> {
    await this.#call(`seek ${Math.round(ms)}`);
    this.#change(() => (this.#position = ms));
  }

  async setLoop(loop: SongRange | null): Promise<void> {
    await this.#call(loop ? `loop ${Math.round(loop.startMs)}-${Math.round(loop.endMs)}` : 'loop off');
    this.#change(() => {
      this.#loop = loop;
      if (loop && this.#playing && this.#position >= loop.endMs) this.#position = loop.startMs;
    });
  }

  async setSpeed(speed: number): Promise<void> {
    await this.#call(`speed ${speed}`);
    this.#change(() => (this.#speed = speed));
  }

  async setMix(mix: Mix): Promise<void> {
    this.mix = mix;
    await this.#call(`mix ${mix.source} ${mix.song}`);
  }

  async setPlan(plan: AudioPlan): Promise<void> {
    this.plan = plan;
    await this.#call(`plan ${plan.tones.length} ${plan.clicks.length}`);
  }

  async scrub(ms: number | null): Promise<void> {
    await this.#call(ms === null ? 'scrub end' : `scrub ${Math.round(ms)}`);
    if (ms !== null) this.#position = ms;
    this.#since = this.#options.now();
    if (ms === null) this.#change(() => {});
  }

  async tone(pitch: number | null, lengthMs?: number): Promise<void> {
    await this.#call(pitch === null ? 'tone off' : `tone ${pitch}${lengthMs ? ` ${Math.round(lengthMs)}` : ''}`);
  }

  async peaks(source: MixSource): Promise<Peaks> {
    await this.#call(`peaks ${source}`);
    if (this.missing.includes(source)) throw new Error('404');
    return this.#options.peaks?.(source) ?? { values: new Float32Array(16), perSecond: 1 };
  }

  async reload(source: MixSource): Promise<void> {
    await this.#call(`reload ${source}`);
  }

  // ──── What is sung ────

  async pitchLine(source: Source): Promise<PitchTrack> {
    await this.#call(`line of ${source}`);
    return this.#options.pitches?.(source, false) ?? NO_PITCH;
  }

  async vocalTrace(source: Source): Promise<PitchTrack> {
    await this.#call(`trace of ${source}`);
    return this.#options.pitches?.(source, true) ?? NO_PITCH;
  }

  async microphones(): Promise<readonly Microphone[]> {
    return this.mics;
  }

  async openMicrophone(id: string, gain: number): Promise<void> {
    await this.#call(`mic ${id} ${gain}`);
    if (!this.mics.some(mic => mic.id === id)) throw new Error('The microphone is not there');
    this.openMic = id;
    this.gain = gain;
    this.#sungUntil = this.#now();
  }

  async setGain(gain: number): Promise<void> {
    this.gain = gain;
    this.calls.push(`gain ${gain}`);
  }

  async closeMicrophone(): Promise<void> {
    await this.#call('mic off');
    this.openMic = null;
  }

  onMicrophone(listener: (message: MicrophoneMessage) => void): () => void {
    this.#micListeners.add(listener);
    return () => this.#micListeners.delete(listener);
  }

  #tell(message: Partial<MicrophoneMessage>): void {
    const { level = 0 } = message;
    const all = { note: null, pitch: null, songMs: null, lost: false, ...message, level: Math.min(1, level * this.gain), overloaded: level * this.gain >= 1 };
    for (const listener of this.#micListeners) listener(all);
  }

  /** What was sung since the last time. */
  #sing(): void {
    const from = this.#sungUntil;
    const to = this.#sungUntil = this.#now();
    if (!this.openMic) return;
    if (!this.#playing) return this.#tell({ level: 0.02 });
    const parts = to >= from ? [[from, to]] : [[from, this.#loop?.endMs ?? from], [this.#loop?.startMs ?? to, to]];
    for (const [start, end] of parts as [number, number][]) {
      for (const [songMs, note, pitch, level] of this.#options.voice ?? []) {
        if (songMs >= start && songMs < end) this.#tell(this.#recording ? { level, songMs } : { level, songMs, note, pitch });
      }
    }
  }

  unplug(id: string): void {
    this.mics = this.mics.filter(mic => mic.id !== id);
    if (this.openMic !== id) return;
    this.openMic = null;
    this.#finish(new Error('The microphone was unplugged'));
    this.#tell({ lost: true });
  }

  async record(passage: SongRange, leadInMs: number, speed: number): Promise<Blob | null> {
    await this.#call(`record ${Math.round(passage.startMs)}-${Math.round(passage.endMs)} after ${leadInMs} at ${speed}`);
    if (this.#recording || !this.openMic) throw new Error(this.openMic ? 'Already recording' : 'No microphone is open');
    this.#listening?.end();
    const take = new Promise<Blob | null>((end, fail) => {
      this.#recording = { passage, loop: this.#loop, speed: this.#speed, end, fail };
    });
    this.#change(() => {
      [this.#playing, this.#loop, this.#speed, this.#position] = [true, null, speed, passage.startMs - leadInMs];
    });
    this.#sungUntil = this.#position;
    return take;
  }

  #finish(how: boolean | Error): void {
    const recording = this.#recording;
    if (!recording) return;
    const { passage, loop, speed } = recording;
    const sungMs = Math.min(this.#now(), passage.endMs) - passage.startMs;
    this.#recording = null;
    this.#change(() => {
      [this.#playing, this.#loop, this.#speed, this.#position] = [false, loop, speed, passage.endMs];
    });
    if (how instanceof Error) return recording.fail(how);
    if (how && this.gaps) return recording.fail(new Error('The recording has gaps'));
    if (how && sungMs > 0) this.#take = new Blob([`${Math.round(passage.startMs)}+${Math.round(sungMs)}`], { type: 'audio/wav' });
    recording.end(how && sungMs > 0 ? this.#take : null);
  }

  async stopRecording({ keep }: { keep: boolean }): Promise<void> {
    this.calls.push(`stop recording ${keep}`);
    this.#finish(keep);
  }

  async playTake(play: boolean): Promise<void> {
    await this.#call(`take ${play}`);
    this.#listening?.end();
    if (!play || !this.#take) return;
    await new Promise<void>(done => {
      this.#listening = { endsAt: this.#options.now() + 2000, end: () => (this.#listening = null, done()) };
    });
  }
}

const PEAKS_PER_SECOND = 750;

/** A waveform that is loud where the chart has notes. */
export function madeUpPeaks({ text, bpm, gapMs, seconds }: FakeSong, quiet = 0): Peaks {
  const values = new Float32Array(Math.ceil(seconds * PEAKS_PER_SECOND)).fill(quiet);
  const { chart } = openChart({ ultrastar_content: text, bpm, gap_ms: gapMs, audio_duration: seconds });
  const at = (beat: number) => Math.round((gapMs / 1000 + beat * 15 / bpm) * PEAKS_PER_SECOND);
  for (const note of chart.notes.filter(isNote)) {
    const [from, to] = [at(note.startBeat), at(note.startBeat + note.duration)];
    for (let i = Math.max(0, from); i < Math.min(to, values.length); i++) {
      const place = (i - from) / (to - from);
      values[i] = Math.max(quiet, Math.min(1, place * 8, (1 - place) * 3) * (0.55 + 0.3 * Math.abs(Math.sin(i * 0.9)) + 0.1 * Math.sin(i / 40)));
    }
  }
  return { values, perSecond: PEAKS_PER_SECOND };
}

const FRAME_MS = 1000 / 30;

/** The vocals' pitch where the chart has notes, with a little life; whole, or as it was sung. */
export function madeUpPitches({ text, bpm, gapMs, seconds }: FakeSong, whole: boolean, stepMs = 25): PitchTrack {
  const { chart } = openChart({ ultrastar_content: text, bpm, gap_ms: gapMs, audio_duration: seconds });
  const track = { timesMs: [] as number[], pitches: [] as number[], stepMs };
  for (const note of chart.notes.filter(isNote).sort((a, b) => a.startBeat - b.startBeat)) {
    const [from, to] = [note.startBeat, note.startBeat + note.duration * 0.92].map(beat => gapMs + beat * 15000 / bpm) as [number, number];
    for (let ms = Math.max(from, (track.timesMs.at(-1) ?? -1) + 1); ms < to; ms += stepMs) {
      track.timesMs.push(ms);
      track.pitches.push(note.pitch + (whole ? 0 : Math.sin(ms / 28) * 0.25 - Math.exp((from - ms) / 60)));
    }
  }
  return track;
}

/** Somebody who sings along: mostly right, every third note too high, every fifth one far off. */
export function madeUpVoice(song: FakeSong): VoiceSample[] {
  const { timesMs, pitches } = madeUpPitches(song, true, FRAME_MS);
  const samples: VoiceSample[] = [];
  let [note, last] = [0, -1];
  let at = 0;
  for (let ms = 0; ms < song.seconds * 1000; ms += FRAME_MS) {
    while (at < timesMs.length && timesMs[at]! < ms) at++;
    if (at >= timesMs.length || timesMs[at]! - ms > FRAME_MS) {
      samples.push([ms, null, null, 0.03]);
      last = -1;
      continue;
    }
    if (pitches[at] !== last) note++;
    last = pitches[at]!;
    const sung = last + (note % 5 === 0 ? 5 : note % 3 === 0 ? 2 : 0);
    samples.push([ms, sung, sung + Math.sin(ms / 40) * 0.3, 0.35 + 0.25 * Math.sin(ms / 170)]);
  }
  return samples;
}

// ──── The app ────

export function memorySettings(values = new Map<string, string>()): SettingsStore & { readonly values: Map<string, string> } {
  return {
    values,
    read: async key => values.get(key) ?? null,
    write: async (key, value) => void values.set(key, value),
  };
}

/** Plays nothing, but with the states and the time of one that plays. Loading ends with `loaded` or `fail`. */
export class FakeVideoPreview implements VideoPreviewHost {
  readonly calls: string[] = [];
  box: HTMLElement | null = null;
  readonly #now: () => number;
  #changed: ((view: VideoPreviewView) => void) | null = null;
  #view: VideoPreviewView = { state: 'loading', error: null, lengthSec: 0 };
  #sec = 0;
  #sinceMs = 0;

  constructor(now: () => number) {
    this.#now = now;
  }

  start(videoId: string, box: HTMLElement, changed: (view: VideoPreviewView) => void): VideoPreview {
    this.calls.push(`start ${videoId}`);
    this.box = box;
    this.#changed = changed;
    this.#sec = 0;
    this.#view = { state: 'loading', error: null, lengthSec: 0 };
    return {
      positionSec: () => this.#position(),
      toggle: () => {
        this.calls.push('toggle');
        if (this.#view.state === 'ended') this.#sec = 0;
        this.#go(this.#view.state === 'playing' ? 'paused' : 'playing');
      },
      seek: sec => {
        this.calls.push(`seek ${sec}`);
        this.#sec = sec;
        this.#sinceMs = this.#now();
      },
      stop: () => {
        this.calls.push(`stop ${videoId}`);
        this.box = null;
      },
    };
  }

  loaded(lengthSec = 183): void {
    this.#view = { ...this.#view, lengthSec };
    this.#go('playing');
  }

  fail(error: string | null): void {
    this.#go('failed', error);
  }

  end(): void {
    this.#go('ended');
  }

  #position(): number {
    return this.#sec + (this.#view.state === 'playing' ? (this.#now() - this.#sinceMs) / 1000 : 0);
  }

  #go(state: VideoPreviewView['state'], error: string | null = null): void {
    this.#sec = this.#position();
    this.#sinceMs = this.#now();
    this.#view = { ...this.#view, state, error };
    this.#changed?.(this.#view);
  }
}
