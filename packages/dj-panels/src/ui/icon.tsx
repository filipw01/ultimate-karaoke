import back from '@material-symbols/svg-400/outlined/arrow_back.svg?raw';
import broken from '@material-symbols/svg-400/outlined/report.svg?raw';
import chart from '@material-symbols/svg-400/outlined/show_chart.svg?raw';
import close from '@material-symbols/svg-400/outlined/close.svg?raw';
import dice from '@material-symbols/svg-400/outlined/casino.svg?raw';
import djMic from '@material-symbols/svg-400/outlined/campaign.svg?raw';
import down from '@material-symbols/svg-400/outlined/keyboard_arrow_down.svg?raw';
import drag from '@material-symbols/svg-400/outlined/drag_indicator.svg?raw';
import duet from '@material-symbols/svg-400/outlined/group.svg?raw';
import exitFullscreen from '@material-symbols/svg-400/outlined/fullscreen_exit.svg?raw';
import favourite from '@material-symbols/svg-400/outlined/favorite.svg?raw';
import forward from '@material-symbols/svg-400/outlined/forward_10.svg?raw';
import fullscreen from '@material-symbols/svg-400/outlined/fullscreen.svg?raw';
import game from '@material-symbols/svg-400/outlined/music_note.svg?raw';
import home from '@material-symbols/svg-400/outlined/home.svg?raw';
import info from '@material-symbols/svg-400/outlined/info.svg?raw';
import lyrics from '@material-symbols/svg-400/outlined/lyrics.svg?raw';
import mic from '@material-symbols/svg-400/outlined/mic.svg?raw';
import micOff from '@material-symbols/svg-400/outlined/mic_off.svg?raw';
import openWindow from '@material-symbols/svg-400/outlined/open_in_new.svg?raw';
import pause from '@material-symbols/svg-400/outlined/pause.svg?raw';
import play from '@material-symbols/svg-400/outlined/play_arrow.svg?raw';
import player from '@material-symbols/svg-400/outlined/play_circle.svg?raw';
import preview from '@material-symbols/svg-400/outlined/headphones.svg?raw';
import queue from '@material-symbols/svg-400/outlined/queue_music.svg?raw';
import refresh from '@material-symbols/svg-400/outlined/refresh.svg?raw';
import right from '@material-symbols/svg-400/outlined/chevron_right.svg?raw';
import screen from '@material-symbols/svg-400/outlined/tv.svg?raw';
import sessions from '@material-symbols/svg-400/outlined/leaderboard.svg?raw';
import skipNext from '@material-symbols/svg-400/outlined/skip_next.svg?raw';
import speed from '@material-symbols/svg-400/outlined/speed.svg?raw';
import stop from '@material-symbols/svg-400/outlined/stop.svg?raw';
import sync from '@material-symbols/svg-400/outlined/graphic_eq.svg?raw';
import timer from '@material-symbols/svg-400/outlined/timer.svg?raw';
import trophy from '@material-symbols/svg-400/outlined/trophy.svg?raw';
import voices from '@material-symbols/svg-400/outlined/record_voice_over.svg?raw';
import volume from '@material-symbols/svg-400/outlined/volume_up.svg?raw';
import warning from '@material-symbols/svg-400/outlined/warning.svg?raw';

/** Google's Material Symbols, only the ones in use. */
const ICONS = {
  back, broken, chart, close, dice, djMic, down, drag, duet, exitFullscreen, favourite, forward, fullscreen, game, home, info, lyrics, mic, micOff, openWindow,
  pause, play, player, preview, queue, refresh, right, screen, sessions, skipNext, speed, stop, sync, timer, trophy, voices, volume, warning,
};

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
