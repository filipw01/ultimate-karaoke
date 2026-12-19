import type { Translate, TextKey } from './texts.ts';

/** Keep the app's fixed groups together. The host can omit groups as bindings retire. */
export function shortcuts(t: Translate) {
  const ctrl = (key: string) => t('keys.ctrl') + '+' + key;
  const shift = (key: string) => t('keys.shift') + '+' + key;
  const groups = {
    'shortcuts.group_tv': [
      ['Tab', 'shortcuts.tv_row'],
      [t('keys.enter'), 'shortcuts.tv_start'],
    ],
    'shortcuts.group_search': [
      [`/  ${ctrl('F')}`, 'shortcuts.search'],
      [`↓  ${t('keys.enter')}`, 'shortcuts.search_to_list'],
      ['Esc', 'shortcuts.search_clear'],
    ],
    'shortcuts.group_song': [
      ['↑  ↓', 'shortcuts.song_move'],
      [t('keys.enter'), 'shortcuts.song_preview'],
      ['L', 'shortcuts.song_game'],
      ['Q', 'shortcuts.song_queue'],
      ['I', 'shortcuts.song_details'],
      ['H', 'shortcuts.song_favourite'],
    ],
    'shortcuts.group_preview': [
      [t('keys.space'), 'shortcuts.preview_play'],
      [shift('Q'), 'shortcuts.preview_queue'],
      [shift('L'), 'shortcuts.preview_game'],
      [`${shift('↑')}  ↓`, 'shortcuts.preview_volume'],
    ],
    'shortcuts.group_game': [
      [ctrl('P'), 'shortcuts.game_play'],
      [ctrl('E'), 'shortcuts.game_stop'],
      [ctrl('S'), 'shortcuts.game_home'],
      [ctrl('G'), 'shortcuts.game_ready'],
      [ctrl('→'), 'game_player.skip_forward'],
      [ctrl(shift('→')), 'game_player.skip_to_lyrics'],
      [`${ctrl('↑')}  ↓`, 'shortcuts.game_volume'],
    ],
    'shortcuts.group_panels': [
      ['G', 'shortcuts.game_player'],
      ['1 – 4  6  7', 'shortcuts.panels'],
      ['Esc', 'shortcuts.close'],
      ['?', 'shortcuts.overview'],
    ],
    'shortcuts.group_single': [
      [t('keys.space'), 'shortcuts.single_pause'],
      ['Esc', 'shortcuts.single_esc'],
      ['↑  ↓', 'shortcuts.single_volume'],
      ['→', 'game_player.skip_forward'],
      [shift('→'), 'game_player.skip_to_lyrics'],
    ],
  } as const satisfies Record<string, readonly (readonly [string, TextKey])[]>;
  return groups;
}
export type ShortcutGroup = keyof ReturnType<typeof shortcuts>;
export const GROUPS = Object.keys(shortcuts(key => key)) as ShortcutGroup[];
