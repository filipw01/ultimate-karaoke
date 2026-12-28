/** The keys of what has a name on screen. Written out, so that each key is found in the code. */
import type { Difficulty } from './audio-host.ts';
import type { MicColor, MicMark, SettingsPage, StartWhen, VolumeKey } from './settings-host.ts';
import type { TextKey } from './texts.ts';

export const PAGE_NAMES = {
  microphones: 'settings.page.microphones', sound: 'settings.page.sound', game: 'settings.page.game', video: 'settings.page.video',
  songs: 'settings.page.songs', online: 'settings.page.online', phones: 'settings.page.phones', making: 'settings.page.making',
  language: 'settings.page.language', shortcuts: 'settings.page.shortcuts', log: 'settings.page.log',
} as const satisfies Record<SettingsPage, TextKey>;

export const COLOR_NAMES = {
  blue: 'color.blue', red: 'color.red', yellow: 'color.yellow', green: 'color.green', violet: 'color.violet', orange: 'color.orange', white: 'color.white', pink: 'color.pink',
  purple: 'color.purple', teal: 'color.teal',
} as const satisfies Record<MicColor, TextKey>;

export const MARK_NAMES = { plain: 'mark.plain', striped: 'mark.striped', dotted: 'mark.dotted', ring: 'mark.ring' } as const satisfies Record<MicMark, TextKey>;

export const SIDE_NAMES = { Left: 'side.left', Right: 'side.right', Mono: 'side.mono' } as const satisfies Record<'Left' | 'Right' | 'Mono', TextKey>;

export const DIFFICULTY_NAMES = { Easy: 'difficulty.easy', Medium: 'difficulty.medium', Hard: 'difficulty.hard' } as const satisfies Record<Difficulty, TextKey>;

export const START_NAMES = { AllHeard: 'mics.start.all_heard', StartPressed: 'mics.start.start_pressed' } as const satisfies Record<StartWhen, TextKey>;

/** Each volume's name and the line under it. */
export const VOLUME_NAMES = {
  master: ['volume.master', 'volume.master_note'],
  music: ['volume.music', 'volume.music_note'],
  vocals: ['volume.vocals', 'volume.vocals_note'],
  voices: ['volume.voices', 'volume.voices_note'],
  between: ['volume.between', 'volume.between_note'],
} as const satisfies Record<VolumeKey, readonly [TextKey, TextKey]>;
