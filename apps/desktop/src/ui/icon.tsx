import addFolder from "@material-symbols/svg-400/outlined/create_new_folder.svg?raw";
import arrowDown from "@material-symbols/svg-400/outlined/arrow_drop_down.svg?raw";
import block from "@material-symbols/svg-400/outlined/block.svg?raw";
import checkCircle from "@material-symbols/svg-400/outlined/check_circle.svg?raw";
import close from "@material-symbols/svg-400/outlined/close.svg?raw";
import copy from "@material-symbols/svg-400/outlined/content_copy.svg?raw";
import remove from "@material-symbols/svg-400/outlined/delete.svg?raw";
import editNote from "@material-symbols/svg-400/outlined/edit_note.svg?raw";
import favourite from "@material-symbols/svg-400/outlined/favorite-fill.svg?raw";
import filterOff from "@material-symbols/svg-400/outlined/filter_list_off.svg?raw";
import folder from "@material-symbols/svg-400/outlined/folder_open.svg?raw";
import group from "@material-symbols/svg-400/outlined/group.svg?raw";
import info from "@material-symbols/svg-400/outlined/info.svg?raw";
import keyboard from "@material-symbols/svg-400/outlined/keyboard.svg?raw";
import add from "@material-symbols/svg-400/outlined/add.svg?raw";
import build from "@material-symbols/svg-400/outlined/build.svg?raw";
import check from "@material-symbols/svg-400/outlined/check.svg?raw";
import pause from "@material-symbols/svg-400/outlined/pause.svg?raw";
import edit from "@material-symbols/svg-400/outlined/edit.svg?raw";
import artist from "@material-symbols/svg-400/outlined/artist.svg?raw";
import title from "@material-symbols/svg-400/outlined/title.svg?raw";
import back from "@material-symbols/svg-400/outlined/arrow_back.svg?raw";
import songs from "@material-symbols/svg-400/outlined/library_music.svg?raw";
import mic from "@material-symbols/svg-400/outlined/mic_external_on.svg?raw";
import menu from "@material-symbols/svg-400/outlined/menu.svg?raw";
import more from "@material-symbols/svg-400/outlined/more_vert.svg?raw";
import movie from "@material-symbols/svg-400/outlined/movie.svg?raw";
import noSound from "@material-symbols/svg-400/outlined/volume_off.svg?raw";
import note from "@material-symbols/svg-400/outlined/music_note.svg?raw";
import phone from "@material-symbols/svg-400/outlined/mobile.svg?raw";
import play from "@material-symbols/svg-400/outlined/play_arrow.svg?raw";
import playCircle from "@material-symbols/svg-400/outlined/play_circle.svg?raw";
import queue from "@material-symbols/svg-400/outlined/queue_music.svg?raw";
import refresh from "@material-symbols/svg-400/outlined/refresh.svg?raw";
import restart from "@material-symbols/svg-400/outlined/restart_alt.svg?raw";
import report from "@material-symbols/svg-400/outlined/report.svg?raw";
import schedule from "@material-symbols/svg-400/outlined/schedule.svg?raw";
import search from "@material-symbols/svg-400/outlined/search.svg?raw";
import settings from "@material-symbols/svg-400/outlined/settings.svg?raw";
import youtube from "@material-symbols/svg-400/outlined/smart_display.svg?raw";
import speaker from "@material-symbols/svg-400/outlined/speaker.svg?raw";
import stop from "@material-symbols/svg-400/outlined/stop.svg?raw";
import home from "@material-symbols/svg-400/outlined/home.svg?raw";
import minus from "@material-symbols/svg-400/outlined/remove.svg?raw";
import up from "@material-symbols/svg-400/outlined/arrow_upward.svg?raw";
import down from "@material-symbols/svg-400/outlined/arrow_downward.svg?raw";
import skipNext from "@material-symbols/svg-400/outlined/skip_next.svg?raw";
import clearAll from "@material-symbols/svg-400/outlined/clear_all.svg?raw";
import swap from "@material-symbols/svg-400/outlined/swap_horiz.svg?raw";
import leaderboard from "@material-symbols/svg-400/outlined/leaderboard.svg?raw";
import logout from "@material-symbols/svg-400/outlined/logout.svg?raw";
import sync from "@material-symbols/svg-400/outlined/sync.svg?raw";
import table from "@material-symbols/svg-400/outlined/table_chart.svg?raw";
import update from "@material-symbols/svg-400/outlined/system_update_alt.svg?raw";
import warning from "@material-symbols/svg-400/outlined/warning.svg?raw";

/** Google's Material Symbols, only the ones in use. */
const ICONS = {
  add, addFolder, arrowDown, artist, back, block, build, check, checkCircle, clearAll, close, copy, down, edit, editNote, favourite, filterOff, folder, group, home, info, keyboard, leaderboard, logout, menu, mic, minus, more, movie,
  noSound, note, pause, phone, play, playCircle, queue, refresh, remove, report, restart, schedule, search, settings, skipNext, songs, speaker, stop, swap, sync, table, title, up, update, warning, youtube,
};

export type IconName = keyof typeof ICONS;

const paths = Object.fromEntries(
  Object.entries(ICONS).map(([name, svg]) => [name, / d="([^"]+)"/.exec(svg)?.[1] ?? ""]),
) as Record<IconName, string>;

export function Icon(props: { name: IconName; class?: string; tip?: string | undefined }) {
  return (
    <svg class={["icon", props.class]} viewBox="0 -960 960 960" aria-hidden="true">
      <path d={paths[props.name]} />
      {props.tip ? <title>{props.tip}</title> : null}
    </svg>
  );
}
