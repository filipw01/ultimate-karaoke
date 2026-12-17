/** What was sung as a file, for looking at it outside of the editor: each note with how well it was met, and every pitch that was heard. */
import type { ChartNote } from '@uk/chart';
import { beatAt, endOf } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { inOctaveOf } from '@uk/editor-view';
import type { SungTrack, Tolerance } from './voices.ts';

const rounded = (value: number, digits: number): number => Number(value.toFixed(digits));
const hertz = (pitch: number): number => 440 * 2 ** ((pitch - 69) / 12);

/** The fields of the old editor's file. Its clarity is missing: the core judges that itself and only tells of what is clear enough. */
export function trailFile(editor: EditorState, notes: readonly ChartNote[], sung: SungTrack, tolerance: Tolerance, now = new Date()) {
  const samples = sung.timesMs.map((ms, i) => ({ beat: beatAt(editor, ms), sungPitch: sung.pitches[i]! }));
  const noteHits = Object.fromEntries(notes.flatMap(note => {
    const heard = samples.filter(s => s.beat >= note.startBeat && s.beat < endOf(note)).map(({ beat, sungPitch }) => ({
      beat: rounded(beat, 3), sungPitch, isHit: Math.abs(inOctaveOf(sungPitch, note.pitch) - note.pitch) <= tolerance,
    }));
    if (!heard.length) return [];
    const hits = heard.filter(s => s.isHit).length;
    return [[note.id, {
      target: { start: note.startBeat, dur: note.duration, pitch: note.pitch, text: note.syllable },
      totalSamples: heard.length, hitSamples: hits, hitRate: rounded(hits / heard.length * 100, 1), samples: heard,
    }]];
  }));
  return {
    exported: now.toISOString(),
    settings: { mode: 'usdx', tolerance },
    song: { bpm: editor.chart.bpm, gapMs: editor.chart.gapMs, noteCount: notes.length },
    noteHits,
    rawSamples: sung.timesMs.map((ms, i) => ({
      time: rounded(ms / 1000, 4), freq: rounded(hertz(sung.rawPitches[i]!), 1), rawMidi: sung.rawPitches[i]!, smoothed: sung.pitches[i]!,
    })),
  };
}
