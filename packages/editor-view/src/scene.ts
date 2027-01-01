/** Everything one frame is drawn from. */
import { BOTH, chartProblems, isDuetChart, isNote, sungBy } from '@uk/chart';
import type { ChartElement, ChartNote } from '@uk/chart';
import { isEditable, noteTypeOf, openDoubts, startPastFirstNote } from '@uk/editor-model';
import type { DoubtPlace, EditorState, NoteType } from '@uk/editor-model';
import type { Playback, Stage } from './stage.ts';
import type { Theme } from './theme.ts';
import type { Peaks, PitchTrack } from './tracks.ts';

export interface Scene extends Stage, Playback {
  readonly theme: Theme;
  /** `arrange(editor)`, made anew when `arrangedFor` says so. */
  readonly arranged: Arranged;

  /** The waveform of the sound that plays; `edited`: of the edited vocals, in their own colour. */
  readonly peaks?: Peaks | null;
  readonly edited?: boolean;
  /** The track of the music, at the bottom; `peaks` is null while it is folded or not there yet. Left out: the song has none. */
  readonly music?: { readonly height: number; readonly peaks: Peaks | null } | null;
  /** The cleanup range that is being recorded or will be. */
  readonly recording?: { readonly id: number; readonly running: boolean } | null;

  /** The pitch of the whole song's vocals, and of the parts the user recorded. Left out: not shown. */
  readonly pitchLine?: PitchTrack | null;
  readonly recordedPitchLine?: PitchTrack | null;
  /** The vocal trace: the song's vocals compared with the notes. */
  readonly voice?: PitchTrack | null;
  /** What the user sings, compared with the notes. */
  readonly mic?: PitchTrack | null;
  /** Semitones beside a note that count as a hit for the microphone. */
  readonly tolerance?: 1 | 2 | 3;
  /** Every pitch the microphone heard, as dots. */
  readonly micDots?: PitchTrack | null;
  /** Notes are hardly filled, so what is sung shows: while the vocal trace or the microphone is on. */
  readonly hollow?: boolean;

  /** What "find" found. */
  readonly found?: { readonly ids: ReadonlySet<number>; readonly current: number | null } | null;
}

/** What drawing needs from the chart and would be slow to work out for every frame. */
export interface Arranged {
  readonly chart: EditorState['chart'];
  readonly activeSinger: EditorState['activeSinger'];
  readonly duet: boolean;
  /** In the order they are drawn: in a duet the other singer's first, so they lie below. */
  readonly items: readonly ArrangedItem[];
  /** What the active singer sings, in song order. */
  readonly sung: readonly ChartNote[];
  readonly startWrong: boolean;
  /** What the engine wasn't sure about. */
  readonly doubts: readonly DoubtPlace[];
  readonly from: Pick<EditorState, 'doubts' | 'song'>;
}

export interface ArrangedItem {
  readonly element: ChartElement;
  readonly type: NoteType;
  /** The syllable as it is written on the note: "⚠ " for a problem, "·" for a space at the end. */
  readonly label: string;
  readonly problem: boolean;
  /** Only the other singer's. */
  readonly other: boolean;
}

export function arrange(editor: EditorState): Arranged {
  const { chart, activeSinger } = editor;
  const duet = isDuetChart(chart.notes);
  const problems = chartProblems(chart.notes).ids;
  const items = chart.notes.map((element): ArrangedItem => {
    const problem = problems.has(element.id);
    const other = duet && !sungBy(element, activeSinger);
    if (!isNote(element)) return { element, type: 'normal', label: '', problem, other };
    const { syllable } = element;
    const label = `${problem ? '⚠ ' : ''}${syllable.trim()}${syllable.endsWith(' ') ? '·' : ''}`;
    return { element, type: noteTypeOf(element), label, problem, other };
  });
  return {
    chart, activeSinger, duet,
    items: duet ? [...items.filter(i => i.other), ...items.filter(i => !i.other)] : items,
    sung: chart.notes.filter(isNote).filter(n => isEditable(editor, n)),
    startWrong: startPastFirstNote(editor),
    doubts: openDoubts(editor), from: { doubts: editor.doubts, song: editor.song },
  };
}

/** Whether an `Arranged` still fits the state. */
export const arrangedFor = (arranged: Arranged, { chart, activeSinger, doubts, song }: EditorState): boolean =>
  arranged.chart === chart && arranged.activeSinger === activeSinger && arranged.from.doubts === doubts && arranged.from.song === song;

export const isLinked = (element: ChartElement): boolean => element.singer === BOTH;
