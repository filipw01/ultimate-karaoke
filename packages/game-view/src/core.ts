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
export type PlaybackMode = 'Normal' | 'NoLyrics' | 'FirstWord' | 'WordBlackout' | 'SpeedRound';
export type StageLayer = 'None' | 'BlurredPicture' | 'Picture' | 'Backdrop' | 'Video';

/** `PlayerConfig::COLORS`. */
export type PlayerColor = 'blue' | 'red' | 'green' | 'yellow';

/** From the settings document of `crates/uk-store`. */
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
