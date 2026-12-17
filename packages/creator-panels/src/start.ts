/** Starting a song from the user's own files: a chart with its audio, vocals that are separated already, or audio to write notes for by hand. */
import type { EngineDownload } from '@uk/engine-client';
import type { Ask } from './host.ts';

/** The whole song: a file, or what was downloaded from YouTube into a project of its own. */
export type Mix = { readonly kind: 'file'; readonly file: File } | { readonly kind: 'youtube'; readonly session: string; readonly name: string };

export interface Audio {
  readonly mix: Mix | null;
  /** Only the voice. */
  readonly vocals: File | null;
}

export interface Song {
  readonly artist: string;
  readonly title: string;
  /** Codes, as the engine's; `language2` "" without one. */
  readonly language: string;
  readonly language2: string;
}

export type Doing = 'uploading' | 'downloading' | 'separating' | 'writing';

export interface Watch {
  readonly signal: AbortSignal;
  /** `percent` null: it can't be said. */
  readonly progress: (doing: Doing, percent: number | null) => void;
}

/** Opens a chart with its audio and gives its project. It is saved as a new song in the songs folder; the files it came from stay as they are. */
export async function openChart(ask: Ask, chart: File, { mix, vocals }: Audio, { signal, progress }: Watch): Promise<string> {
  progress('uploading', null);
  const { session_id: session } = await ask(engine =>
    engine.importUltrastar(chart, mix?.kind === 'file' ? mix.file : null, vocals, mix?.kind === 'youtube' ? mix.session : ''));
  // The engine doesn't stop in the middle: what it made is taken away again
  if (signal.aborted && mix?.kind !== 'youtube') await remove(ask, session);
  signal.throwIfAborted();
  await save(ask, session);
  return session;
}

/** Puts the song into the engine's queue, which does what is left: without separating, if the vocals are there. Gives its project. */
export const makeSong = (ask: Ask, audio: Audio, song: Song, watch: Watch): Promise<string> => withProject(ask, audio, watch, async session => {
  const { artist, title, language, language2 } = song;
  await ask(engine => engine.retryQueuedSong(session, {
    from_step: audio.vocals ? 'lyrics' : 'separate', settings: { lyrics: { language, ...(language2 && { language2 }) } }, artist, title,
  }));
});

/** A chart with no notes, to write them by hand. `separate`: the vocals first, so that the editor can show their pitch. */
export const startEmpty = (ask: Ask, audio: Audio, song: Song, separate: boolean, watch: Watch): Promise<string> =>
  withProject(ask, audio, watch, async session => {
    if (separate && !audio.vocals) await separateVocals(ask, session, watch);
    watch.progress('writing', null);
    await writeEmpty(ask, session, song);
  });

/** Gives a project an empty chart, for example one whose lyrics can't be found. The chart it has is lost. */
export async function writeEmpty(ask: Ask, session: string, { artist, title, language, language2 }: Song): Promise<void> {
  await ask(engine => engine.updateMetadata(session, artist, title, language, language2));
  const { bpm, gap_ms } = await ask(engine => engine.generateEmptyUltrastar(session));
  // It is written without the song's names. The editor's save puts them in, and the song into the songs folder
  await ask(engine => engine.saveEditorState(session, [], bpm, gap_ms));
}

/** Into the songs folder. Without one, or when that fails, the song is open all the same: the editor shows what is wrong. */
const save = (ask: Ask, session: string) => ask(engine => engine.syncSongOutput(session)).catch(() => {});

const remove = (ask: Ask, session: string) => ask(engine => engine.deleteSession(session)).catch(() => {});

/** A project with the audio in it. One that was made here goes away again when something fails or the user stops it. */
async function withProject(ask: Ask, { mix, vocals }: Audio, watch: Watch, work: (session: string) => Promise<void>): Promise<string> {
  const { signal, progress } = watch;
  progress('uploading', null);
  const session = mix?.kind === 'youtube' ? mix.session
    : (await ask(engine => (mix ? engine.uploadAudio(mix.file, signal) : engine.newSession()))).session_id;
  try {
    signal.throwIfAborted();
    if (vocals) await ask(engine => engine.uploadCorrectedVocals(session, vocals, signal));
    signal.throwIfAborted();
    await work(session);
    return session;
  } catch (error) {
    if (mix?.kind !== 'youtube') await remove(ask, session);
    throw error;
  }
}

const separateVocals = (ask: Ask, session: string, { signal, progress }: Watch) => ask(engine => new Promise<void>((resolve, reject) => {
  signal.throwIfAborted();
  progress('separating', null);
  const stopped = () => {
    stop();
    void engine.cancelExtractVocals(session);
    reject(signal.reason);
  };
  const stop = engine.streamExtractVocals(session, ({ phase, message, percent, downloads }) => {
    if (phase === 'downloading') return progress('downloading', percent ?? null);
    if (phase !== 'done' && phase !== 'error' && phase !== 'cancelled') return progress('separating', percent ?? null);
    signal.removeEventListener('abort', stopped);
    if (phase === 'done') resolve();
    else reject(withDownloads(message, downloads));
  });
  signal.addEventListener('abort', stopped, { once: true });
}));

/** As the client's own errors: `ask` sees by `downloads` what is missing. */
const withDownloads = (message: string, downloads: readonly EngineDownload[] | undefined) =>
  Object.assign(new Error(message), downloads?.length && { downloads });
