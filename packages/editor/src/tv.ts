/** The chart as the game gets it from the core, for the preview. */
import { isNote, isDuetChart, sungBy } from '@uk/chart';
import type { ChartElement, ChartNote, Singer } from '@uk/chart';
import type { EditorState } from '@uk/editor-model';
import { noteTypeOf } from '@uk/editor-model';
import type { LyricLine, NoteTrack, NoteType, SongMessage } from '@uk/game-view';

const TYPES: Readonly<Record<ReturnType<typeof noteTypeOf>, NoteType>> = {
  normal: 'Normal', golden: 'Golden', rap: 'Rap', goldenRap: 'RapGolden', freestyle: 'Freestyle',
};

function linesOf(elements: readonly ChartElement[]): LyricLine[] {
  const lines: { startBeat: number; notes: ChartNote[] }[] = [{ startBeat: 0, notes: [] }];
  for (const element of elements) {
    if (isNote(element)) lines.at(-1)!.notes.push(element);
    else lines.push({ startBeat: element.startBeat, notes: [] });
  }
  return lines.filter(line => line.notes.length).map(line => ({
    ...line,
    notes: line.notes.map(note => ({
      type: TYPES[noteTypeOf(note)], startBeat: note.startBeat, lengthBeats: note.duration, usPitch: note.pitch, syllable: note.syllable,
    })),
  }));
}

/** One singer for each voice. `names`: what stands over their notes. */
export function songForTv({ chart, song, songDurationSec }: EditorState, names: readonly [string, string]): SongMessage {
  const singers: readonly (Singer | null)[] = isDuetChart(chart.notes) ? [1, 2] : [null];
  const voices = singers.map((singer, player): NoteTrack => ({
    player, lines: linesOf(singer === null ? chart.notes : chart.notes.filter(one => one.singer == null || sungBy(one, singer))),
  }));
  return {
    type: 'song', title: song.title, artist: song.artist, bpm: chart.bpm, gapMs: chart.gapMs, voices,
    timeline: { startSec: chart.startSec ?? 0, endSec: chart.endMs ? chart.endMs / 1000 : songDurationSec },
    lanes: voices.map((_, voice) => ({
      playerId: voice + 1, name: names[voice]!, micName: names[voice]!, color: voice ? 'red' : 'blue', mark: 'plain', voice, voiceName: null, micDelayMs: 0,
    })),
    hideNotes: false, hidePoints: true, nextTitle: null,
  };
}
