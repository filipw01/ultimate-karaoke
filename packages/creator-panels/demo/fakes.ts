/** An engine that only pretends: it keeps what it is told and says what was asked of it. */
import { EngineError } from '@uk/engine-client';
import type {
  EngineDownload, ExtractionEvent, LyricsSearch, SongSettings, StorageInfo, StopStream, UsdbAccount, YouTubeVideo,
} from '@uk/engine-client';
import type { Ask, CreatorEngine, CreatorHost } from '../src/host.ts';

type Answer<K extends keyof CreatorEngine> = CreatorEngine[K] extends (...args: never[]) => Promise<infer T> ? T : never;

export interface Project {
  artist?: string;
  title?: string;
  mix?: string;
  vocals?: string;
  chart?: 'imported' | 'empty' | 'saved';
  queued?: object;
  /** Its folder in the library. */
  folder?: string | null;
  /** It was opened from the library. */
  isOfLibrary?: boolean;
}

const PICTURES = ['#7a3b2e', '#1d6b5c', '#41508c'].map(colour =>
  `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 9"><rect width="16" height="9" fill="${colour}"/></svg>`)}`);

export class FakeEngine implements CreatorEngine {
  readonly calls: string[] = [];
  readonly projects = new Map<string, Project>();
  /** The next call with this name fails with this. */
  failures: Partial<Record<keyof CreatorEngine, string>> = {};
  /** The next separation, or download from YouTube, needs these first. */
  missing: EngineDownload[] = [];
  videos: readonly YouTubeVideo[] = [];
  lyrics: (artist: string, title: string) => LyricsSearch = () => ({ found: false, match: null, candidates: [], song_duration: null });
  account: UsdbAccount = { username: '', configured: false };
  settings: SongSettings = { folder: '/songs', video_height: 720, audio_format: 'mp3' };
  storage: Omit<StorageInfo, 'status' | 'sessions'> & { sizes: Record<string, Partial<StorageInfo['sessions'][number]>> } = {
    data_dir: '/data', sessions_dir: '/data/sessions', downloads_dir: '/data/downloads', uploads_dir: '/data/uploads', sizes: {},
    orphan_files: [], orphan_size_bytes: 0, debug_files: [], debug_size_bytes: 0, models: [],
  };
  /** A separation or a download that is on its way; the test says how it goes on. */
  separation: ((event: ExtractionEvent) => void) | null = null;
  download: { progress: (percent: number) => void; done: (names?: { artist: string; title: string }) => void } | null = null;
  #last = 0;

  async #call(name: keyof CreatorEngine, ...about: unknown[]): Promise<void> {
    this.calls.push([name, ...about].join(' '));
    await Promise.resolve();
    const failure = this.failures[name];
    if (failure === undefined) return;
    delete this.failures[name];
    throw new EngineError(400, failure);
  }

  #make(project: Project): string {
    const id = `p${++this.#last}`;
    this.projects.set(id, project);
    return id;
  }

  #of(id: string): Project {
    const project = this.projects.get(id);
    if (!project) throw new EngineError(404, 'Session not found');
    return project;
  }

  readonly importUltrastar = async (chart: File, mix?: File | null, vocals?: File | null, into = ''): Promise<Answer<'importUltrastar'>> => {
    await this.#call('importUltrastar', chart.name, mix?.name ?? '-', vocals?.name ?? '-', into || '-');
    const id = into || this.#make({});
    Object.assign(this.#of(id), { chart: 'imported', ...(mix && { mix: mix.name }), ...(vocals && { vocals: vocals.name }) });
    return { status: 'ok', session_id: id } as Answer<'importUltrastar'>;
  };

  readonly newSession = async (): Promise<Answer<'newSession'>> => {
    await this.#call('newSession');
    return { status: 'ok', session_id: this.#make({}) };
  };

  readonly uploadAudio = async (file: File): Promise<Answer<'uploadAudio'>> => {
    await this.#call('uploadAudio', file.name);
    return { status: 'ok', session_id: this.#make({ mix: file.name }), filename: file.name } as Answer<'uploadAudio'>;
  };

  readonly uploadCorrectedVocals = async (id: string, file: File): Promise<Answer<'uploadCorrectedVocals'>> => {
    await this.#call('uploadCorrectedVocals', id, file.name);
    this.#of(id).vocals = file.name;
    return { status: 'ok', session_id: id } as Answer<'uploadCorrectedVocals'>;
  };

  readonly deleteSession = async (id: string): Promise<Answer<'deleteSession'>> => {
    await this.#call('deleteSession', id);
    this.#of(id);
    this.projects.delete(id);
    return { status: 'ok' };
  };

  readonly updateMetadata = async (id: string, artist: string, title: string, language = '', language2?: string | null): Promise<Answer<'updateMetadata'>> => {
    await this.#call('updateMetadata', id, artist, '/', title, language, language2 || '-');
    Object.assign(this.#of(id), { artist, title });
    return { status: 'ok', artist, title, language, language2: language2 || null, filename: '' };
  };

  readonly generateEmptyUltrastar = async (id: string): Promise<Answer<'generateEmptyUltrastar'>> => {
    await this.#call('generateEmptyUltrastar', id);
    this.#of(id).chart = 'empty';
    return { status: 'ok', session_id: id, bpm: 240, gap_ms: 0, audio_duration: 60, ultrastar_preview: '#TITLE:Unknown' };
  };

  readonly saveEditorState = async (id: string, notes: readonly unknown[], bpm: number, gapMs: number): Promise<Answer<'saveEditorState'>> => {
    await this.#call('saveEditorState', id, notes.length, bpm, gapMs);
    this.#of(id).chart = 'saved';
    return { status: 'ok' } as Answer<'saveEditorState'>;
  };

  readonly syncSongOutput = async (id: string): Promise<Answer<'syncSongOutput'>> => {
    await this.#call('syncSongOutput', id);
    return this.#output(id);
  };

  readonly getSongOutput = async (id: string): Promise<Answer<'getSongOutput'>> => {
    await this.#call('getSongOutput', id);
    return this.#output(id);
  };

  #output(id: string): Answer<'getSongOutput'> {
    const { folder } = this.#of(id);
    return { path: folder ? `${folder}/${folder.split('/').pop()}.txt` : null, saving: false, error: null, video_status: null, include_video: true, video_url: '', video_gap: 0 };
  }

  readonly getAssetsMeta = async (id: string): Promise<Answer<'getAssetsMeta'>> => {
    await this.#call('getAssetsMeta', id);
    return { library_song: this.#of(id).isOfLibrary === true } as Answer<'getAssetsMeta'>;
  };

  readonly retryQueuedSong = async (id: string, retry: Parameters<CreatorEngine['retryQueuedSong']>[1]): Promise<Answer<'retryQueuedSong'>> => {
    await this.#call('retryQueuedSong', id, JSON.stringify(retry));
    this.#of(id).queued = retry;
    return { rerun: [], reused: [], settings: {} };
  };

  readonly downloadYouTubeAudio: CreatorEngine['downloadYouTubeAudio'] = async (url, _into, signal, progress) => {
    await this.#call('downloadYouTubeAudio', url);
    if (this.missing.length) throw new EngineError(409, 'Download first', this.missing);
    return new Promise((resolve, reject) => {
      signal.addEventListener('abort', () => reject(signal.reason), { once: true });
      this.download = {
        progress: percent => progress('Downloading', percent),
        done: ({ artist, title } = { artist: 'Band', title: 'Video' }) => resolve({
          phase: 'done', message: '', session_id: this.#make({ mix: url }), filename: `${artist} - ${title}.wav`, url, thumbnail: null, artist, title,
          song_confirmed: false, language: null, language2: null,
        }),
      };
    });
  };

  readonly searchYouTube = async (words: string): Promise<Answer<'searchYouTube'>> => {
    await this.#call('searchYouTube', words);
    return { results: [...this.videos] };
  };

  readonly streamExtractVocals = (id: string, onEvent: (event: ExtractionEvent) => void): StopStream => {
    this.calls.push(`streamExtractVocals ${id}`);
    this.separation = event => {
      if (event.phase === 'done') this.#of(id).vocals = 'separated';
      onEvent(event);
    };
    if (this.missing.length) queueMicrotask(() => onEvent({ phase: 'error', message: 'Download first', downloads: this.missing }));
    return () => {
      this.calls.push('stopped listening');
      this.separation = null;
    };
  };

  readonly cancelExtractVocals = (id: string): Promise<void> => this.#call('cancelExtractVocals', id);

  readonly searchLyricsOnline = async (id: string | null, artist: string, title: string): Promise<LyricsSearch> => {
    await this.#call('searchLyricsOnline', id ?? '-', artist, '/', title);
    return this.lyrics(artist, title);
  };

  readonly getUsdbAccount = async (): Promise<UsdbAccount> => {
    await this.#call('getUsdbAccount');
    return this.account;
  };

  readonly setUsdbAccount = async (username: string, password: string): Promise<UsdbAccount> => {
    // Never the password
    await this.#call('setUsdbAccount', username || '-', password ? '(with a password)' : '-');
    return this.account = { username, configured: username !== '' };
  };

  readonly getSongSettings = async (): Promise<SongSettings> => {
    await this.#call('getSongSettings');
    return this.settings;
  };

  readonly saveSongSettings = async (settings: SongSettings): Promise<SongSettings> => {
    await this.#call('saveSongSettings', JSON.stringify(settings));
    return this.settings = settings;
  };

  readonly getStorageInfo = async (): Promise<StorageInfo> => {
    await this.#call('getStorageInfo');
    const { sizes, ...rest } = this.storage;
    return {
      status: 'ok', ...rest,
      sessions: [...this.projects].map(([id, { artist = '', title = '', chart }]) => ({
        id, artist, title, status: chart ? 'generated' : 'uploaded', queue_active: false, created_at: 1_797_000_000, total_size_bytes: 0, files: [], backup_files: [], ...sizes[id],
      })),
    };
  };

  readonly cleanupOrphans = async (): Promise<Answer<'cleanupOrphans'>> => {
    await this.#call('cleanupOrphans');
    const deleted = this.storage.orphan_files.map(file => file.name);
    Object.assign(this.storage, { orphan_files: [], orphan_size_bytes: 0 });
    return { status: 'ok', deleted, errors: [] };
  };

  readonly cleanupDebugData = async (): Promise<Answer<'cleanupDebugData'>> => {
    await this.#call('cleanupDebugData');
    const deleted = this.storage.debug_files.map(file => file.name);
    Object.assign(this.storage, { debug_files: [], debug_size_bytes: 0 });
    return { status: 'ok', deleted, errors: [] };
  };

  readonly deleteModelCache = async (path: string): Promise<Answer<'deleteModelCache'>> => {
    await this.#call('deleteModelCache', path);
    this.storage.models = this.storage.models.filter(model => model.path !== path);
    return { status: 'ok', deleted: path };
  };
}

/** As the app: it asks before a download, here with a yes or a no, and makes the call again. */
export const askOf = (engine: FakeEngine, agrees: () => boolean = () => true): Ask => async call => {
  try {
    return await call(engine);
  } catch (error) {
    if (!(error instanceof Error && 'downloads' in error && Array.isArray(error.downloads) && error.downloads.length)) throw error;
    if (!agrees()) throw new Declined();
    engine.missing = [];
    engine.calls.push('downloaded');
    return call(engine);
  }
};

export class Declined extends Error {}

export const hostOf = (engine: FakeEngine, more: Partial<CreatorHost> = {}, agrees?: () => boolean): CreatorHost => ({
  ask: askOf(engine, agrees),
  reason: error => (error instanceof Declined ? null : error instanceof EngineError ? error.detail : String(error instanceof Error ? error.message : error)),
  ...more,
});

export const DOWNLOAD: EngineDownload = {
  id: 'demucs', name: 'Demucs', used_for: 'Separating the voice', source: 'https://example.com', bytes: 84_000_000, licence: 'MIT', non_commercial: false, in_setup: true,
  installed: false,
};

export const VIDEOS: readonly YouTubeVideo[] = ['Official video', 'Live in Opole', 'Karaoke'].map((title, i) => ({
  url: `https://www.youtube.com/watch?v=made-up-id${i + 1}`, title: `Band – Song (${title})`, channel: 'The Band', duration: 183 + i * 20,
  song: { artist: 'Band', title: 'Song' }, thumbnail: PICTURES[i]!,
}));
