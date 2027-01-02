import again from '@material-symbols/svg-400/outlined/refresh.svg?raw';
import align from '@material-symbols/svg-400/outlined/align_horizontal_center.svg?raw';
import back from '@material-symbols/svg-400/outlined/arrow_back.svg?raw';
import backup from '@material-symbols/svg-400/outlined/history.svg?raw';
import blade from '@material-symbols/svg-400/outlined/content_cut.svg?raw';
import clear from '@material-symbols/svg-400/outlined/ink_eraser.svg?raw';
import close from '@material-symbols/svg-400/outlined/close.svg?raw';
import done from '@material-symbols/svg-400/outlined/check.svg?raw';
import doneNext from '@material-symbols/svg-400/outlined/done_all.svg?raw';
import download from '@material-symbols/svg-400/outlined/download.svg?raw';
import downbeat from '@material-symbols/svg-400/outlined/more_time.svg?raw';
import down from '@material-symbols/svg-400/outlined/keyboard_arrow_down.svg?raw';
import draft from '@material-symbols/svg-400/outlined/edit_square.svg?raw';
import duet from '@material-symbols/svg-400/outlined/group.svg?raw';
import error from '@material-symbols/svg-400/outlined/error.svg?raw';
import exportFile from '@material-symbols/svg-400/outlined/file_save.svg?raw';
import files from '@material-symbols/svg-400/outlined/folder_open.svg?raw';
import follow from '@material-symbols/svg-400/outlined/keyboard_tab_rtl.svg?raw';
import gap from '@material-symbols/svg-400/outlined/first_page.svg?raw';
import goTo from '@material-symbols/svg-400/outlined/my_location.svg?raw';
import hidden from '@material-symbols/svg-400/outlined/visibility_off.svg?raw';
import keyboard from '@material-symbols/svg-400/outlined/keyboard.svg?raw';
import inspector from '@material-symbols/svg-400/outlined/info.svg?raw';
import left from '@material-symbols/svg-400/outlined/chevron_left.svg?raw';
import loop from '@material-symbols/svg-400/outlined/repeat.svg?raw';
import metronome from '@material-symbols/svg-400/outlined/timer.svg?raw';
import mic from '@material-symbols/svg-400/outlined/mic.svg?raw';
import more from '@material-symbols/svg-400/outlined/more_horiz.svg?raw';
import muted from '@material-symbols/svg-400/outlined/volume_off.svg?raw';
import next from '@material-symbols/svg-400/outlined/skip_next.svg?raw';
import notes from '@material-symbols/svg-400/outlined/sticky_note_2.svg?raw';
import pause from '@material-symbols/svg-400/outlined/pause.svg?raw';
import pitch from '@material-symbols/svg-400/outlined/show_chart.svg?raw';
import play from '@material-symbols/svg-400/outlined/play_arrow.svg?raw';
import redo from '@material-symbols/svg-400/outlined/redo.svg?raw';
import remove from '@material-symbols/svg-400/outlined/delete.svg?raw';
import right from '@material-symbols/svg-400/outlined/chevron_right.svg?raw';
import saved from '@material-symbols/svg-400/outlined/check_circle.svg?raw';
import search from '@material-symbols/svg-400/outlined/search.svg?raw';
import select from '@material-symbols/svg-400/outlined/arrow_selector_tool.svg?raw';
import shown from '@material-symbols/svg-400/outlined/visibility.svg?raw';
import spaces from '@material-symbols/svg-400/outlined/space_bar.svg?raw';
import start from '@material-symbols/svg-400/outlined/skip_previous.svg?raw';
import sync from '@material-symbols/svg-400/outlined/sync.svg?raw';
import tags from '@material-symbols/svg-400/outlined/label.svg?raw';
import tap from '@material-symbols/svg-400/outlined/touch_app.svg?raw';
import text from '@material-symbols/svg-400/outlined/edit_note.svg?raw';
import tones from '@material-symbols/svg-400/outlined/piano.svg?raw';
import tune from '@material-symbols/svg-400/outlined/tune.svg?raw';
import tv from '@material-symbols/svg-400/outlined/tv.svg?raw';
import undo from '@material-symbols/svg-400/outlined/undo.svg?raw';
import up from '@material-symbols/svg-400/outlined/keyboard_arrow_up.svg?raw';
import vocal from '@material-symbols/svg-400/outlined/graphic_eq.svg?raw';
import volume from '@material-symbols/svg-400/outlined/volume_up.svg?raw';
import waiting from '@material-symbols/svg-400/outlined/schedule.svg?raw';
import warning from '@material-symbols/svg-400/outlined/warning.svg?raw';
import waveform from '@material-symbols/svg-400/outlined/height.svg?raw';
import zoom from '@material-symbols/svg-400/outlined/zoom_in.svg?raw';

/** A magnet: Material Symbols has none. */
const snap = '<path d="M480-120q-117 0-198.500-81.500T200-400v-440h200v440q0 33 23.500 56.500T480-320q33 0 56.500-23.500T560-400v-440h200v440q0 117-81.500 198.500T480-120Zm0-80q83 0 141.500-58.500T680-400v-200h-40v200q0 66-47 113t-113 47q-66 0-113-47t-47-113v-200h-40v200q0 83 58.500 141.500T480-200ZM280-680h40v-80h-40v80Zm360 0h40v-80h-40v80Z"/>';

/** Google's Material Symbols, only the ones in use. */
const ICONS = {
  again, align, back, backup, blade, clear, close, done, doneNext, down, downbeat, download, draft, duet, error, export: exportFile, files, follow, gap, goTo, hidden, inspector, keyboard, left, loop, metronome, mic, more, muted, next, notes,
  pause, pitch, play, redo, remove, right, saved, search,
  select, shown, snap, spaces, start, sync, tags, tap, text, tones, tune, tv, undo, up, vocal, volume, waiting, warning, waveform, zoom,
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
