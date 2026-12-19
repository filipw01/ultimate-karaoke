/** The keys of what has a name on screen. Written out, so that each key is found in the code. */
import type { Difficulty } from '@uk/dj-panels/src/audio-host.ts';
import type { MicColor, MicGone, MicMark, OutputBack, OutputGone, PhoneVolumesLast, SettingsPage, StartWhen, VolumeKey } from './settings-host.ts';
import type { TextKey } from './texts.ts';

export const PAGE_NAMES = {
  microphones: 'settings.page.microphones', sound: 'settings.page.sound', game: 'settings.page.game', video: 'settings.page.video',
  songs: 'settings.page.songs', online: 'settings.page.online', phones: 'settings.page.phones', making: 'settings.page.making',
  language: 'settings.page.language', shortcuts: 'settings.page.shortcuts', log: 'settings.page.log',
} as const satisfies Record<SettingsPage, TextKey>;

export const COLOR_NAMES = {
  blue: 'color.blue', red: 'color.red', yellow: 'color.yellow', green: 'color.green', violet: 'color.violet', orange: 'color.orange', white: 'color.white', pink: 'color.pink',
} as const satisfies Record<MicColor, TextKey>;

export const MARK_NAMES = { plain: 'mark.plain', striped: 'mark.striped', dotted: 'mark.dotted', ring: 'mark.ring' } as const satisfies Record<MicMark, TextKey>;

export const SIDE_NAMES = { Left: 'side.left', Right: 'side.right', Mono: 'side.mono' } as const satisfies Record<'Left' | 'Right' | 'Mono', TextKey>;

export const DIFFICULTY_NAMES = { Easy: 'difficulty.easy', Medium: 'difficulty.medium', Hard: 'difficulty.hard' } as const satisfies Record<Difficulty, TextKey>;

export const START_NAMES = { AllHeard: 'mics.start.all_heard', StartPressed: 'mics.start.start_pressed' } as const satisfies Record<StartWhen, TextKey>;
export const MIC_GONE_NAMES = { GoOn: 'mics.gone.go_on', Pause: 'mics.gone.pause' } as const satisfies Record<MicGone, TextKey>;
export const OUTPUT_GONE_NAMES = { StandIn: 'sound.gone.stand_in', Pause: 'sound.gone.pause' } as const satisfies Record<OutputGone, TextKey>;
export const OUTPUT_BACK_NAMES = { BetweenSongs: 'sound.back.between_songs', Ask: 'sound.back.ask' } as const satisfies Record<OutputBack, TextKey>;
export const LAST_NAMES = { Song: 'sound.phones.song', Changed: 'sound.phones.changed' } as const satisfies Record<PhoneVolumesLast, TextKey>;

/** Each volume's name and the line under it. */
export const VOLUME_NAMES = {
  master: ['volume.master', 'volume.master_note'],
  music: ['volume.music', 'volume.music_note'],
  vocals: ['volume.vocals', 'volume.vocals_note'],
  voices: ['volume.voices', 'volume.voices_note'],
  between: ['volume.between', 'volume.between_note'],
  oneTrack: ['volume.one_track', 'volume.one_track_note'],
} as const satisfies Record<VolumeKey, readonly [TextKey, TextKey]>;
