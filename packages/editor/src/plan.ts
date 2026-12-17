/** The notes as tones and the metronome's clicks, at their moments in the song. */
import { isNote } from '@uk/chart';
import { downbeatBeat, endOf, isEditable, metronomeIntervals, msAt } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import type { AudioPlan, Click, NoteTone } from './audio.ts';

export interface PlanOptions {
  readonly tones: boolean;
  /** In a duet: only the notes of the singer who is edited. */
  readonly onlyActive: boolean;
  readonly metronome: boolean;
}

export const SILENT: AudioPlan = { tones: [], clicks: [] };

export const makePlan = (editor: EditorState, { tones, onlyActive, metronome }: PlanOptions): AudioPlan => ({
  tones: tones ? tonesOf(editor, onlyActive) : [],
  clicks: metronome ? clicksOf(editor) : [],
});

function tonesOf(editor: EditorState, onlyActive: boolean): NoteTone[] {
  return editor.chart.notes.filter(isNote)
    .filter(note => !onlyActive || isEditable(editor, note))
    .map(note => ({ startMs: msAt(editor, note.startBeat), endMs: msAt(editor, endOf(note)), pitch: note.pitch }))
    .filter(tone => tone.endMs > 0);
}

function clicksOf(editor: EditorState): Click[] {
  const { chart, songDurationSec } = editor;
  const { click, measure } = metronomeIntervals(chart);
  const perMeasure = Math.round(measure / click);
  const first = downbeatBeat(chart);
  const everyMs = msAt(editor, click) - msAt(editor, 0);
  const firstMs = msAt(editor, first);
  const endMs = songDurationSec > 0 ? songDurationSec * 1000 : msAt(editor, Math.max(0, ...chart.notes.filter(isNote).map(endOf)));
  const clicks: Click[] = [];
  for (let i = Math.ceil(-firstMs / everyMs); firstMs + i * everyMs < endMs; i++) {
    clicks.push({ atMs: firstMs + i * everyMs, accent: i % perMeasure === 0 });
  }
  return clicks;
}
