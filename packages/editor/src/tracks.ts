/**
 * The vocals and the music as two tracks, each with mute and solo. The sound host plays one source at a time, so what is heard of the
 * tracks says which: the vocals, the music without them, or for both the song as it is.
 */
import type { MixSource, Source } from './audio.ts';

export type TrackName = 'vocals' | 'music';
export interface TrackSwitches {
  readonly muted: boolean;
  readonly solo: boolean;
}
export type Tracks = { readonly [T in TrackName]: TrackSwitches };
/** The vocals as they are, or with the silenced parts. */
export type VocalSource = Exclude<Source, 'original'>;

/** What the song has. */
export interface Sounds {
  readonly has: ReadonlySet<Source>;
  /** The music without the voice. */
  readonly hasMusic: boolean;
  readonly vocalSource: VocalSource;
}

/** Heights on the canvas; the vocals' is the waveform's, which can be set. */
export const MUSIC_PX = 44;
export const FOLDED_PX = 20;

const OPEN: TrackSwitches = { muted: false, solo: false };
const SOLO: TrackSwitches = { muted: false, solo: true };

/** The switches with which a source is heard. */
export const tracksFor = (source: Source): Tracks => ({ vocals: source === 'original' ? OPEN : SOLO, music: OPEN });

export const isHeard = (tracks: Tracks, name: TrackName): boolean =>
  !tracks[name].muted && (tracks[name].solo || !(tracks.vocals.solo || tracks.music.solo));

/** Without two tracks there is nothing to choose. */
export const areSeparate = ({ has, hasMusic }: Sounds): boolean => has.has('vocals') && (hasMusic || has.has('original'));

/** Whose waveform is under the vocals. Where the music alone isn't there, it is the whole song, and is called so. */
export const musicSource = (sounds: Sounds): 'instrumental' | 'original' | null =>
  (!areSeparate(sounds) ? null : sounds.hasMusic ? 'instrumental' : 'original');

/** What the sound host plays. null: the song doesn't have that. */
export function playedFor(tracks: Tracks, sounds: Sounds): MixSource | 'silence' | null {
  const { has, hasMusic, vocalSource } = sounds;
  if (!areSeparate(sounds)) return has.has('vocals') ? vocalSource : 'original';
  const [vocals, music] = [isHeard(tracks, 'vocals'), isHeard(tracks, 'music')];
  if (vocals && music) return has.has('original') ? 'original' : null;
  if (vocals) return vocalSource;
  if (music) return hasMusic ? 'instrumental' : null;
  return 'silence';
}

/** Which buttons a track has: none that could never do anything. */
export function switchesOf(name: TrackName, sounds: Sounds): readonly (keyof TrackSwitches)[] {
  if (!areSeparate(sounds)) return [];
  if (sounds.hasMusic) return ['muted', 'solo'];
  // Music alone can't be played: the vocals can only be taken alone, and the whole song away from them
  return name === 'vocals' ? ['solo'] : ['muted'];
}

/** From the top of the vocals' waveform down: what is under it. */
export const belowVocals = (sounds: Sounds, { waveform, musicShown }: { readonly waveform: number; readonly musicShown: boolean }): number =>
  (waveform ? 0 : FOLDED_PX) + (areSeparate(sounds) ? musicHeight(musicShown) : 0);
export const musicHeight = (shown: boolean): number => (shown ? MUSIC_PX : FOLDED_PX);
