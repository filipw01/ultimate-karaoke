/** What the pretending engine finds on LRCLIB and on its disk. */
import type { FakeEngine, Project } from './fakes.ts';

const WORDS = ['When the lights are low', 'and the band begins', 'we sing it all again', 'until the morning comes', '', 'Oh, the music', 'takes us home'].join('\n');

/** Three versions as LRCLIB has them: one that fits, one that is longer, one of another singer. `exact`: one of them is the song asked for. */
export const lyricsOf = (exact: boolean): FakeEngine['lyrics'] => (artist, title) => {
  const version = (id: number, more: object) => ({
    id, track: title, artist, album: 'First Album', duration: 183, lines: 6, synced: true, line_starts: [], text: WORDS, score: 1, length_match: true as boolean | null, ...more,
  });
  const candidates = [
    version(11, {}), version(12, { album: 'Live in Opole', duration: 241, length_match: false, synced: false, text: `${WORDS}\n\n(live)`, lines: 7 }),
    version(13, { artist: 'Somebody Else', album: '', duration: null, length_match: null, text: 'Other words' }),
  ];
  const names = { artist, title };
  if (!exact) return { found: false, match: null, candidates, song_duration: 183 };
  const match = { asked: names, found: { ...names, album: 'First Album', duration: 183, id: 11 }, same_artist: true, same_title: true };
  return { found: true, match, ...candidates[0]!, candidates, song_duration: 183 };
};

/** A disk with some of everything. */
export function fillDisk(engine: FakeEngine): void {
  const file = (label: string, name: string, size: number) => ({ label, path: `/data/uploads/${name}`, size });
  const put = (id: string, project: Project, bytes: number, more: FakeEngine['storage']['sizes'][string] = {}) => {
    engine.projects.set(id, project);
    engine.storage.sizes[id] = { total_size_bytes: bytes, ...more };
  };
  put('new', { artist: 'ABBA', title: 'Honey', chart: 'imported', folder: '/songs/ABBA - Honey' }, 96_000_000, {
    created_at: 1_797_400_000, files: [file('original_audio', 'honey.wav', 52_000_000), file('vocal_audio', 'honey_vocals.wav', 43_000_000)],
    backup_files: [file('backup', '1797400000000.json', 600_000), file('backup', '1797400100000.json', 400_000)],
  });
  put('library', { artist: 'Queen', title: 'Bohemian', chart: 'imported', isOfLibrary: true }, 310_000_000, { created_at: 1_797_300_000 });
  put('only', { artist: 'Band', title: 'Song', chart: 'empty' }, 61_000_000, { created_at: 1_797_200_000 });
  put('audio', {}, 40_000_000, { created_at: 1_797_100_000 });
  put('queued', { artist: 'Maanam', title: 'Kocham cię' }, 12_000_000, { created_at: 1_797_000_000, queue_active: true });
  const model = (name: string, path: string, size: number, in_use = true) => ({ name, path, size, present: true, in_use });
  Object.assign(engine.storage, {
    models: [
      model('Demucs (htdemucs vocal separation)', '/cache/torch/955717e8.th', 84_000_000), model('Note model (GAME)', '/data/models/game-1', 210_000_000),
      model('Stock MMS aligner', '/cache/hf/mms', 1_200_000_000, false), model('YouTube tool cache', '/data/tools/yt-dlp-cache', 900_000, false),
    ],
    orphan_files: [{ path: '/data/downloads/old.txt', name: 'old.txt', size: 12_000 }, { path: '/data/downloads/old.mid', name: 'old.mid', size: 8_000 }],
    orphan_size_bytes: 20_000,
    debug_files: [{ path: '/data/downloads/alignment_debug.txt', name: 'alignment_debug.txt', size: 3_000 }],
    debug_size_bytes: 3_000,
  } satisfies Partial<FakeEngine['storage']>);
}
