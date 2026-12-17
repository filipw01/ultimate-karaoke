/**
 * A voice against the notes, for drawing: which note it was sung on and whether it is close enough. UltraStar counts no octaves: the same
 * rule as `uk_core::game::pitch_matching::matches`. Points are counted by the core, never here.
 */
import type { ChartNote } from '@uk/chart';
import { beatAt, endOf } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { firstFrom, inOctaveOf } from './tracks.ts';
import type { PitchTrack } from './tracks.ts';

/** Moments one after the other that look the same. */
export interface SungBlock {
  readonly fromMs: number;
  readonly toMs: number;
  /** Where it is drawn: on the note for a hit, else what was sung, in the octave nearest to the note. */
  readonly pitch: number;
  readonly hit: 'normal' | 'golden' | 'rap' | null;
}

export interface SungOptions {
  /** Semitones beside a note that still count. */
  readonly tolerance: number;
  /** Also what is sung between the notes. */
  readonly between: boolean;
  readonly fromMs?: number;
  readonly toMs?: number;
}

/** `notes`: in song order, of the singer who is edited. */
export function* sungBlocks(
  editor: EditorState, notes: readonly ChartNote[], { timesMs, pitches, stepMs }: PitchTrack,
  { tolerance, between, fromMs = -Infinity, toMs = Infinity }: SungOptions,
): Generator<SungBlock> {
  let index = 0; // of the note sung at the moment, or the next one
  let block: SungBlock | null = null;
  for (let i = firstFrom(timesMs, fromMs - stepMs); i < timesMs.length && timesMs[i]! <= toMs; i++) {
    const ms = timesMs[i]!;
    const sung = pitches[i]!;
    if (Number.isNaN(sung)) continue;
    const beat = beatAt(editor, ms);
    while (index < notes.length && endOf(notes[index]!) <= beat) index++;
    const note = notes[index] ?? notes.at(-1);
    if (!note) return;
    const inside = beat >= note.startBeat && beat < endOf(note);
    if (!inside && !between) continue;
    const near = inOctaveOf(sung, note.pitch);
    const isHit = inside && Math.abs(near - note.pitch) <= tolerance;
    const hit = !isHit ? null : note.isGolden ? 'golden' : note.isRap ? 'rap' : 'normal';
    const pitch = isHit ? note.pitch : Math.round(near);
    const goesOn: boolean = block !== null && hit === block.hit && pitch === block.pitch && ms - block.toMs <= stepMs / 2;
    if (block && !goesOn) yield block;
    block = { fromMs: goesOn ? block!.fromMs : ms, toMs: ms + stepMs, pitch, hit };
  }
  if (block) yield block;
}

/** The same voice where it is drawn: in the octave of the note it is sung on, or of the next one. */
export function inOctaveOfNotes(editor: EditorState, notes: readonly ChartNote[], track: PitchTrack): PitchTrack {
  if (!notes.length) return track;
  let index = 0;
  const pitches = Float32Array.from(track.pitches, (sung, i) => {
    const beat = beatAt(editor, track.timesMs[i]!);
    while (index < notes.length && endOf(notes[index]!) <= beat) index++;
    return inOctaveOf(sung, (notes[index] ?? notes.at(-1)!).pitch);
  });
  return { ...track, pitches };
}
