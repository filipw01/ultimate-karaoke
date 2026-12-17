import down from '@material-symbols/svg-400/outlined/keyboard_arrow_down.svg?raw';
import game from '@material-symbols/svg-400/outlined/music_note.svg?raw';
import djMic from '@material-symbols/svg-400/outlined/campaign.svg?raw';
import mic from '@material-symbols/svg-400/outlined/mic.svg?raw';
import preview from '@material-symbols/svg-400/outlined/headphones.svg?raw';
import refresh from '@material-symbols/svg-400/outlined/refresh.svg?raw';
import right from '@material-symbols/svg-400/outlined/chevron_right.svg?raw';
import stop from '@material-symbols/svg-400/outlined/stop.svg?raw';
import sync from '@material-symbols/svg-400/outlined/graphic_eq.svg?raw';
import timer from '@material-symbols/svg-400/outlined/timer.svg?raw';

/** Google's Material Symbols, only the ones in use. */
const ICONS = { djMic, down, game, mic, preview, refresh, right, stop, sync, timer };

export type IconName = keyof typeof ICONS;

const paths = Object.fromEntries(
  Object.entries(ICONS).map(([name, svg]) => [name, / d="([^"]+)"/.exec(svg)?.[1] ?? '']),
) as Record<IconName, string>;

export function Icon(props: { name: IconName; class?: string }) {
  return (
    <svg class={['icon', props.class]} viewBox="0 -960 960 960" aria-hidden="true">
      <path d={paths[props.name]} />
    </svg>
  );
}
