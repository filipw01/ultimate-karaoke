/** An engine, a sound and an app that only pretend: for the tests and the demo page. */
import { isNote, notesToUltrastar, tagsHeader } from '@uk/chart';
import { openChart } from '@uk/editor-model';
import type { Peaks } from '@uk/editor-view';
import type {
  Backup, CleanupSegment, EditorData, EditorNote, HeaderEntry, SegmentGenerateRequest, SegmentPreviewRequest, SongAssets, SongOutput, SongOutputOptions,
  TagsAndDraft, UsdbChart, VibratoRequest, VocalEdit,
} from '@uk/engine-client';
import type { Addresses, AudioPlan, EditorAudio, Mix, PlaybackMessage, SongRange, Source } from '../src/audio.ts';
import type { EditorEngine } from '../src/engine.ts';
import type { SettingsStore } from '../src/host.ts';

// ──── The engine ────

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
    const song = this.songs[id];
    if (!song) throw new Error(`no song ${id}`);
    return song;
  }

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
    const what = 'start_ms' in edit ? `${edit.op} ${Math.round(edit.start_ms)}-${Math.round(edit.end_ms)}` : edit.op;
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

  readonly getSongOutput = async (id: string): Promise<SongOutput> =>
    ({ path: `/songs/${this.songs[id]!.artist} - ${this.songs[id]!.title}`, saving: false, error: this.folderError, video_status: null, ...this.songs[id]!.video });

  readonly syncSongOutput = async (id: string, { include_video = true, video_url = '', video_gap = 0 }: SongOutputOptions = {}): Promise<SongOutput> => {
    (await this.#answer(`output ${include_video} ${video_url} ${video_gap}`, id)).video = { include_video, video_url, video_gap };
    return this.getSongOutput(id);
  };

  readonly searchYouTube = async (query: string): Promise<Answer<'searchYouTube'>> => ({
    results: [1, 2, 3].map(n => ({
      url: `https://www.youtube.com/watch?v=fake${n}`, title: `${query} (video ${n})`, channel: 'A channel', duration: 180 + n, thumbnail: '', song: { artist: '', title: '' },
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
  readonly peaks?: (source: Source) => Peaks;
}

/** Plays nothing, but says what a core would say. `tick` has to be called about 20 times a second. */
export class FakeAudio implements EditorAudio {
  readonly calls: string[] = [];
  mix: Mix | null = null;
  plan: AudioPlan | null = null;
  addresses: Addresses | null = null;
  failure: string | null = null;

  readonly #options: FakeAudioOptions;
  readonly #listeners = new Set<(message: PlaybackMessage) => void>();
  #playing = false;
  #position = 0;
  #since = 0;
  #speed = 1;
  #loop: SongRange | null = null;
  #jump = 0;
  #jumpAt = 0;

  constructor(options: FakeAudioOptions) {
    this.#options = options;
  }

  async #call(text: string): Promise<void> {
    this.calls.push(text);
    if (this.failure) throw new Error(this.failure);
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
    this.#playing = false;
  }

  onMessage(listener: (message: PlaybackMessage) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  async play(): Promise<void> {
    await this.#call('play');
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

  async peaks(source: Source): Promise<Peaks> {
    await this.#call(`peaks ${source}`);
    return this.#options.peaks?.(source) ?? { values: new Float32Array(16), perSecond: 1 };
  }

  async reload(source: Source): Promise<void> {
    await this.#call(`reload ${source}`);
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

// ──── The app ────

export function memorySettings(values = new Map<string, string>()): SettingsStore & { readonly values: Map<string, string> } {
  return {
    values,
    read: async key => values.get(key) ?? null,
    write: async (key, value) => void values.set(key, value),
  };
}
