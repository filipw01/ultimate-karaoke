import { For, Show } from 'solid-js';

/** Things, not interface: the same on light and dark. */
const SHELL = '#d9dce1';
const SHELL_DARK = '#b8bcc4';
const DJ_ROW = '#d5d9e0';
const PLAYERS = ['#4285f4', '#ea4335', '#34a853', '#fbbc04'];
/** A short phrase: where each note begins, how long and how high it is, as parts of the lane. */
const BARS = [[0.06, 0.16, 0.6], [0.25, 0.22, 0.35], [0.5, 0.14, 0.5], [0.68, 0.24, 0.25]] as const;

interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/** The pictures of Ultrastar DJ's explanation: the DJ's laptop between two displays, or one laptop that shows the game. */
export function ScreensPicture(props: { single: boolean }) {
  return (
    <svg class="ukd-screens" viewBox="0 0 600 200" aria-hidden="true">
      <Show
        when={props.single}
        fallback={
          <>
            <Monitor screen={{ x: 8, y: 10, width: 196, height: 118 }} players={[0, 1]} />
            <Monitor screen={{ x: 396, y: 10, width: 196, height: 118 }} players={[2, 3]} />
            <Laptop screen={{ x: 205, y: 54, width: 190, height: 110 }} />
          </>
        }
      >
        <Laptop screen={{ x: 170, y: 18, width: 260, height: 150 }} players={[0, 1, 2, 3]} />
      </Show>
    </svg>
  );
}

function Bezel({ screen: { x, y, width, height } }: { screen: Box }) {
  return <rect x={x - 6} y={y - 6} width={width + 12} height={height + 12} rx="7" fill={SHELL} />;
}

function Monitor({ screen, players }: { screen: Box; players: readonly number[] }) {
  const middle = screen.x + screen.width / 2;
  const bottom = screen.y + screen.height + 6;
  return (
    <>
      <Bezel screen={screen} />
      <Game screen={screen} players={players} />
      <rect x={middle - 14} y={bottom} width="28" height="26" fill={SHELL_DARK} />
      <rect x={middle - 42} y={bottom + 26} width="84" height="7" rx="3" fill={SHELL} />
    </>
  );
}

/** Without players it shows the DJ's window. */
function Laptop({ screen, players }: { screen: Box; players?: readonly number[] }) {
  const left = screen.x - 6;
  const right = screen.x + screen.width + 6;
  const bottom = screen.y + screen.height + 6;
  const extra = screen.width * 0.12;
  return (
    <>
      <Bezel screen={screen} />
      {players ? <Game screen={screen} players={players} /> : <DjWindow screen={screen} />}
      <path d={`M${left - extra * 0.3} ${bottom}H${right + extra * 0.3}L${right + extra} ${bottom + 10}H${left - extra}Z`} fill={SHELL_DARK} />
      <rect x={left - extra} y={bottom + 10} width={right - left + 2 * extra} height="4" rx="2" fill={SHELL} />
    </>
  );
}

function Game({ screen: { x, y, width, height }, players }: { screen: Box; players: readonly number[] }) {
  const lanes = height * 0.74;
  const lane = lanes / players.length;
  const bar = Math.max(3, lane * 0.16);
  const lyrics = y + lanes + (height - lanes) * 0.25;
  return (
    <>
      <rect x={x} y={y} width={width} height={height} rx="3" fill="#101828" />
      <For each={players.map((player, i) => ({ color: PLAYERS[player], top: y + i * lane }))}>
        {({ color, top }) => (
          <>
            <rect x={x + 4} y={top + lane - 1} width={width - 8} height="0.8" fill="#fff" opacity="0.08" />
            <For each={BARS}>{([at, long, high]) => <rect x={x + width * at} y={top + lane * high} width={width * long} height={bar} rx={bar / 2} fill={color} />}</For>
          </>
        )}
      </For>
      <rect x={x + width * 0.2} y={lyrics} width={width * 0.6} height="4" rx="2" fill="#4f8ef7" />
      <rect x={x + width * 0.3} y={lyrics + 9} width={width * 0.4} height="3" rx="1.5" fill="#fff" opacity="0.55" />
    </>
  );
}

/** The library in the middle, the preview player on the right. */
function DjWindow({ screen: { x, y, width, height } }: { screen: Box }) {
  const beside = width * 0.27;
  const list = { x: x + width * 0.08, y: y + 5, width: width * 0.92 - beside - 6, bottom: y + height - 5 };
  const panel = { x: x + width - beside, width: beside - 5 };
  const video = panel.width * 0.6;
  const rows = (from: number, to: number) => Array.from({ length: Math.max(0, Math.ceil((to - from) / 7)) }, (_, i) => from + i * 7);
  return (
    <>
      <rect x={x} y={y} width={width} height={height} rx="3" fill="#f6f7f9" />
      <rect x={x} y={y} width={width * 0.06} height={height} fill="#e4e7ec" />
      <rect x={list.x} y={list.y} width={list.width * 0.45} height="6" rx="2" fill={DJ_ROW} />
      <For each={rows(list.y + 13, list.bottom - 3)}>{top => <rect x={list.x} y={top} width={list.width} height="2" fill={DJ_ROW} />}</For>
      <rect x={panel.x} y={list.y} width={panel.width} height={video} rx="2" fill="#1b2230" />
      <circle cx={panel.x + panel.width / 2} cy={list.y + video + 12} r="6" fill="#1e8e3e" />
      <For each={rows(list.y + video + 24, list.bottom - 2)}>{top => <rect x={panel.x} y={top} width={panel.width} height="2" fill={DJ_ROW} />}</For>
    </>
  );
}
