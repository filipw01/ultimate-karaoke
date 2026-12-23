import bin from '@material-symbols/svg-400/outlined/delete.svg?raw';
import chart from '@material-symbols/svg-400/outlined/show_chart.svg?raw';
import check from '@material-symbols/svg-400/outlined/check.svg?raw';
import close from '@material-symbols/svg-400/outlined/close.svg?raw';
import dice from '@material-symbols/svg-400/outlined/casino.svg?raw';
import down from '@material-symbols/svg-400/outlined/keyboard_arrow_down.svg?raw';
import play from '@material-symbols/svg-400/outlined/play_arrow.svg?raw';
import sessions from '@material-symbols/svg-400/outlined/leaderboard.svg?raw';
import stop from '@material-symbols/svg-400/outlined/stop.svg?raw';
import trophy from '@material-symbols/svg-400/outlined/trophy.svg?raw';
import back from '@material-symbols/svg-400/outlined/arrow_back.svg?raw';
import block from '@material-symbols/svg-400/outlined/block.svg?raw';
import edit from '@material-symbols/svg-400/outlined/edit.svg?raw';
import heart from '@material-symbols/svg-400/outlined/favorite-fill.svg?raw';
import pause from '@material-symbols/svg-400/outlined/pause.svg?raw';
import plus from '@material-symbols/svg-400/outlined/add.svg?raw';
import search from '@material-symbols/svg-400/outlined/search.svg?raw';
import swap from '@material-symbols/svg-400/outlined/swap_horiz.svg?raw';
import tune from '@material-symbols/svg-400/outlined/tune.svg?raw';
import up from '@material-symbols/svg-400/outlined/keyboard_arrow_up.svg?raw';
import warning from '@material-symbols/svg-400/outlined/warning.svg?raw';

const ICONS = { bin, chart, check, close, dice, down, play, sessions, stop, trophy, back, block, edit, heart, pause, plus, search, swap, tune, up, warning };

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
