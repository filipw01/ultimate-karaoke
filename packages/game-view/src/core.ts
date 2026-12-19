/** Types of `crates/uk-core`, as serde writes them. Change both together. */

export type NoteType = 'Normal' | 'Golden' | 'Freestyle' | 'Rap' | 'RapGolden';

/** One syllable. Beats may be negative. */
export interface Note {
  readonly type: NoteType;
  readonly startBeat: number;
  readonly lengthBeats: number;
  /** C4 = 0. */
  readonly usPitch: number;
  /** With its spaces: they mark the words. */
  readonly syllable: string;
}

export interface LyricLine {
  readonly startBeat: number;
  readonly notes: readonly Note[];
}

/** All phrases of one voice. */
export interface NoteTrack {
  readonly player: number;
  readonly lines: readonly LyricLine[];
}

/** The part of the song that plays, in seconds of the song. */
export interface SongTimeline {
  readonly startSec: number;
  readonly endSec: number;
}

export type PlaybackState = 'Idle' | 'Loaded' | 'Preview' | 'Countdown' | 'Playing' | 'Paused' | 'Score';
/** How much of the lyrics the singers see. Each step hides at least as many words as the one before. */
export type LyricsHiding = 'None' | 'LastWord' | 'EveryThirdWord' | 'EveryOtherWord' | 'AllButFirstWord' | 'All';
/** What a speed round falls back to. */
export const START_SPEED = 0.75;

export const DIFFICULTIES = ['Easy', 'Medium', 'Hard'] as const;
export type Difficulty = (typeof DIFFICULTIES)[number];

export type StageLayer = 'None' | 'BlurredPicture' | 'Picture' | 'Backdrop' | 'Video';

/** `PlayerConfig::COLORS`: the eight a microphone may have. */
export const PLAYER_COLORS = ['blue', 'red', 'green', 'yellow', 'violet', 'orange', 'white', 'pink'] as const;
export type PlayerColor = (typeof PLAYER_COLORS)[number];

/** Tells microphones of one colour apart, also for the colour-blind. */
export const MIC_MARKS = ['plain', 'striped', 'dotted', 'ring'] as const;
export type MicMark = (typeof MIC_MARKS)[number];

/** In `crates/uk-core`, `screens`. */
export type NoteBarStyle = 'White' | 'Black';

export const endBeatOf = (note: Note): number => note.startBeat + note.lengthBeats;
export const isRap = (note: Note): boolean => note.type === 'Rap' || note.type === 'RapGolden';
export const isScorable = (note: Note): boolean => note.type !== 'Freestyle';

/** Not `startBeat`: that is 0 for the first line, whatever its notes. */
export const firstNoteBeat = (line: LyricLine): number => line.notes[0]?.startBeat ?? line.startBeat;

export function endBeat(line: LyricLine): number {
  const last = line.notes.at(-1);
  return last ? endBeatOf(last) : line.startBeat;
}

/** What fills the background (`StageLayer::on_beamer`). */
export function stageLayer(state: PlaybackState, hasVideo: boolean): StageLayer {
  switch (state) {
    case 'Idle': case 'Loaded': return 'None';
    case 'Preview': case 'Score': return 'BlurredPicture';
    case 'Countdown': return 'Picture';
    case 'Playing': case 'Paused': return hasVideo ? 'Video' : 'Backdrop';
  }
}
