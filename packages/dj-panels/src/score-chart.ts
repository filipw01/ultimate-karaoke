/** Each singer's score over time, as Ultrastar DJ's ScoreChart.cs draws it: songs in the order sung along x, 0 to 100 % up. */
import { MAX_LINES, percent } from './sessions.ts';
import type { Slots } from './sessions.ts';
import type { ScoreLines, ScorePoint } from './sessions-host.ts';
import type { Translate } from './texts.ts';

export interface ChartModel {
  /** As the readout names them. */
  readonly songs: readonly { readonly title: string; readonly when: string }[];
  /** `slot` 1 to 8: the colour. */
  readonly lines: readonly { readonly slot: number; readonly name: string; readonly points: readonly ScorePoint[] }[];
  readonly evenings: readonly { readonly songIndex: number; readonly label: string }[];
}

export const chartOf = (t: Translate, scores: ScoreLines, slots: Slots): ChartModel => ({
  songs: scores.songs.map(song => ({ title: `${song.title} — ${song.artist}`, when: t('chart.when', Date.parse(song.startedAtUtc)) })),
  lines: scores.people.flatMap(({ personKey, displayName, points }) => {
    const slot = slots.get(personKey);
    return slot === undefined ? [] : [{ slot, name: displayName, points }];
  }),
  evenings: scores.evenings.map(songIndex => ({ songIndex, label: t('chart.evening', Date.parse(scores.songs[songIndex]!.startedAtUtc)) })),
});

/** The colours of the page, as a canvas takes them. */
export interface ChartLook {
  readonly font: string;
  readonly ink: string;
  readonly muted: string;
  /** What the chart lies on. */
  readonly surface: string;
  readonly raised: string;
  readonly grid: string;
  readonly axis: string;
  readonly lines: readonly string[];
}

export const CHART_COLORS = Array.from({ length: MAX_LINES }, (_, i) => `--ukd-chart-${i + 1}`);

const LINE = 2;
const MARKER = 4;
const RING = 2;
/** Closer than this, markers would merge into a band: lines alone, and the markers of the song under the pointer. */
const MIN_MARKER_SPACING = 12;
const AXIS_WIDTH = 44;
const AXIS_BAND = 24;
const TOP = 10;
const END_LABEL_ROOM = 100;
/** More names at the ends run into each other: the table under the chart has them all. */
const MAX_END_LABELS = 4;
/** A marker's room inside both ends. */
const INSET = MARKER + RING + 2;
const SMALL = { size: 12, line: 15 };
const NORMAL = { size: 14, line: 18 };

interface Plot {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

const plotOf = (model: ChartModel, width: number, height: number): Plot => ({
  left: AXIS_WIDTH,
  right: Math.max(AXIS_WIDTH + 1, width - (model.lines.length <= MAX_END_LABELS ? END_LABEL_ROOM : 16)),
  top: TOP,
  bottom: Math.max(TOP + 1, height - AXIS_BAND),
});

const stepOf = (songs: number, plot: Plot): number => (plot.right - plot.left - 2 * INSET) / (songs - 1);
/** The only song stands in the middle. */
const xOf = (songs: number, plot: Plot, index: number): number => (songs <= 1 ? (plot.left + plot.right) / 2 : plot.left + INSET + index * stepOf(songs, plot));
const yOf = (plot: Plot, share: number): number => plot.bottom - Math.min(1, Math.max(0, share)) * (plot.bottom - plot.top);
/** One whole pixel instead of two half ones. */
const crisp = (at: number): number => Math.round(at) + 0.5;

/** The song nearest to the pointer; -1 without songs. */
export function songAt(model: ChartModel, width: number, height: number, x: number): number {
  const songs = model.songs.length;
  if (songs <= 1) return songs - 1;
  const plot = plotOf(model, width, height);
  return Math.min(songs - 1, Math.max(0, Math.round((x - plot.left - INSET) / stepOf(songs, plot))));
}

/** `hover`: the song under the pointer, or -1. In CSS pixels; the caller scales. */
export function drawScoreChart(ctx: CanvasRenderingContext2D, width: number, height: number, model: ChartModel, hover: number, look: ChartLook): void {
  ctx.clearRect(0, 0, width, height);
  const songs = model.songs.length;
  if (!songs) return;
  const plot = plotOf(model, width, height);
  const pointOf = (point: ScorePoint) => [xOf(songs, plot, point.songIndex), yOf(plot, point.share)] as const;
  const colorOf = (slot: number) => look.lines[slot - 1]!;
  ctx.textBaseline = 'middle';
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  const write = (text: string, x: number, y: number, color: string, { size } = SMALL, weight = 400) => {
    ctx.font = `${weight} ${size}px ${look.font}`;
    ctx.fillStyle = color;
    ctx.fillText(text, x, y);
  };
  const widthOf = (text: string, { size } = SMALL, weight = 400) => {
    ctx.font = `${weight} ${size}px ${look.font}`;
    return ctx.measureText(text).width;
  };
  const stroke = (points: readonly (readonly [number, number])[], color: string, thickness = 1) => {
    ctx.beginPath();
    points.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
    ctx.strokeStyle = color;
    ctx.lineWidth = thickness;
    ctx.stroke();
  };

  for (const share of [0, 0.25, 0.5, 0.75, 1]) {
    const y = crisp(yOf(plot, share));
    stroke([[plot.left, y], [plot.right, y]], share === 0 ? look.axis : look.grid);
    if (share % 0.5 === 0) write(percent(share), plot.left - 8 - widthOf(percent(share)), y, look.muted);
  }

  // A line between an evening's last song and the next one's first, the date under it unless it would touch the one before
  let written = -Infinity;
  for (const { songIndex, label } of model.evenings) {
    const x = songIndex === 0 ? plot.left : crisp((xOf(songs, plot, songIndex - 1) + xOf(songs, plot, songIndex)) / 2);
    if (songIndex > 0) stroke([[x, plot.top], [x, plot.bottom]], look.grid);
    const left = Math.min(x + (songIndex === 0 ? 0 : 4), width - widthOf(label));
    if (left < written + 8) continue;
    write(label, left, plot.bottom + 6 + SMALL.line / 2, look.muted);
    written = left + widthOf(label);
  }

  for (const line of model.lines) {
    if (line.points.length > 1) stroke(line.points.map(pointOf), colorOf(line.slot), LINE);
  }
  // Over every line, with a ring where lines cross them
  const hasMarkers = songs === 1 || stepOf(songs, plot) >= MIN_MARKER_SPACING;
  for (const line of model.lines) {
    for (const point of line.points) {
      const isHovered = point.songIndex === hover;
      if (!isHovered && !hasMarkers && line.points.length > 1) continue;
      const radius = isHovered ? MARKER + 1 : MARKER;
      for (const [size, color] of [[radius + RING, look.surface], [radius, colorOf(line.slot)]] as const) {
        ctx.beginPath();
        ctx.arc(...pointOf(point), size, 0, 2 * Math.PI);
        ctx.fillStyle = color;
        ctx.fill();
      }
    }
  }

  if (model.lines.length <= MAX_END_LABELS) {
    // One that would cover another is left to the table
    const taken: { x: number; right: number; y: number }[] = [];
    for (const line of model.lines) {
      const [end, y] = pointOf(line.points.at(-1)!);
      const x = end + MARKER + RING + 4;
      const right = x + widthOf(line.name);
      if (right > width || taken.some(other => x < other.right + 2 && right > other.x - 2 && Math.abs(y - other.y) < SMALL.line + 2)) continue;
      write(line.name, x, y, look.ink);
      taken.push({ x, right, y });
    }
  }

  const song = model.songs[hover];
  if (!song) return;
  // The value first and strong, the name after it, with a short stroke of the line's colour before them
  const x = crisp(xOf(songs, plot, hover));
  stroke([[x, plot.top], [x, plot.bottom]], look.axis);
  const rows = model.lines.flatMap(line => line.points.filter(point => point.songIndex === hover)
    .map(point => ({ color: colorOf(line.slot), value: percent(point.share), name: line.name })));
  const [pad, key, gap] = [10, 14, 6];
  const valueWidth = Math.max(0, ...rows.map(row => widthOf(row.value, NORMAL, 600)));
  let { title } = song;
  const longest = width - 2 * pad;
  if (widthOf(title, NORMAL, 600) > longest) {
    const letters = [...title];
    while (letters.length && widthOf(`${letters.join('')}…`, NORMAL, 600) > longest) letters.pop();
    title = `${letters.join('').trimEnd()}…`;
  }
  const boxWidth = 2 * pad + Math.max(widthOf(title, NORMAL, 600), widthOf(song.when), ...rows.map(row => key + gap + valueWidth + gap + widthOf(row.name)));
  const boxHeight = 2 * pad + NORMAL.line + SMALL.line + (rows.length ? 4 : 0) + rows.length * NORMAL.line;
  const left = x + 12 + boxWidth <= width ? x + 12 : Math.max(0, x - 12 - boxWidth);
  ctx.beginPath();
  ctx.roundRect(left, plot.top, boxWidth, boxHeight, 6);
  ctx.fillStyle = look.raised;
  ctx.fill();
  ctx.strokeStyle = look.axis;
  ctx.lineWidth = 1;
  ctx.stroke();
  let y = plot.top + pad + NORMAL.line / 2;
  write(title, left + pad, y, look.ink, NORMAL, 600);
  y += (NORMAL.line + SMALL.line) / 2;
  write(song.when, left + pad, y, look.muted);
  y += (NORMAL.line + SMALL.line) / 2 + 4;
  for (const { color, value, name } of rows) {
    stroke([[left + pad, y], [left + pad + key, y]], color, LINE);
    write(value, left + pad + key + gap, y, look.ink, NORMAL, 600);
    write(name, left + pad + key + gap + valueWidth + gap, y, look.muted);
    y += NORMAL.line;
  }
}
