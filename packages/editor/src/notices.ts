/** What the model has to say about the command just run, as a text. */
import { other } from '@uk/chart';
import type { ProblemKind, Singer, SingerNames } from '@uk/chart';
import type { Doubt } from '@uk/engine-client';
import type { Notice } from '@uk/editor-model';
import type { Message, TextKey } from './texts.ts';

export const PROBLEMS: Readonly<Record<ProblemKind, TextKey>> = {
  overlap: 'editor.problem_overlap', breakInside: 'editor.problem_break', empty: 'editor.problem_empty',
};

/** What the engine wasn't sure about in the draft. */
export function doubtText(doubt: Doubt): Message {
  switch (doubt.kind) {
    case 'unsure': return { key: 'editor.doubt_unsure' };
    case 'long': return { key: 'editor.doubt_long', args: [doubt.syllables] };
    case 'unsung': return { key: 'editor.doubt_unsung', args: [Math.round((doubt.endMs - doubt.startMs) / 1000)] };
    case 'tempo': return { key: 'editor.doubt_tempo' };
    case 'lyrics': return { key: 'editor.doubt_lyrics', args: [`${doubt.artist} – ${doubt.title}`] };
  }
}

/** A singer's name. Without one in the chart it is "Singer 1" in the interface's language. */
export function nameOf(names: SingerNames, singer: Singer): string | Message {
  const name = singer === 1 ? names.p1 : names.p2;
  return name === `Singer ${singer}` ? { key: 'editor.singer_n', args: [singer] } : name;
}

/** What was typed for the two; an empty field is the name a song has without one. */
export const typedNames = (first: string, second: string): SingerNames => ({ p1: first.trim() || 'Singer 1', p2: second.trim() || 'Singer 2' });

export function noticeText(notice: Notice, names: SingerNames): Message {
  switch (notice.code) {
    case 'singerBusy': return { key: 'editor.refused_singer_busy', args: [nameOf(names, notice.singer)] };
    case 'breakInsideNote': return { key: 'editor.refused_break_in_note' };
    case 'breakForOneSinger':
      return { key: 'editor.break_for_one', args: [nameOf(names, notice.singer), nameOf(names, other(notice.singer))] };
    case 'bpmTooLow': return { key: 'editor.refused_bpm', args: [notice.bpm] };
    case 'startAfterFirstNote': return { key: 'editor.refused_start' };
    case 'beforeSong': return { key: 'editor.refused_before_song' };
    case 'noteTooShort': return { key: 'editor.refused_note_short' };
    case 'cleanupOverlap': return { key: 'editor.refused_cleanup_overlap' };
    case 'cleanupEdge': return { key: 'editor.refused_cleanup_edge' };
    case 'cleanupTooFar': return { key: 'editor.refused_cleanup_far' };
    case 'cleanupMixed': return { key: 'editor.refused_cleanup_mixed' };
    case 'spacesFixed': return { key: notice.count ? 'editor.spaces_fixed' : 'editor.spaces_none', args: [notice.count] };
    case 'generated': return { key: 'editor.generated', args: [notice.count] };
    case 'noNotes': return { key: 'editor.refused_no_notes' };
    case 'songUnnamed': return { key: 'editor.refused_unnamed' };
    case 'problem': {
      const what: Message = 'doubt' in notice.problem ? doubtText(notice.problem.doubt) : { key: PROBLEMS[notice.problem.kind] };
      const shown: Message = notice.singer ? { key: 'editor.problem_of', args: [what, nameOf(names, notice.singer)] } : what;
      return { key: 'editor.problem_n', args: [notice.index, notice.total, shown] };
    }
  }
}
