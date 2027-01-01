/** Notes and line breaks. */
import { other } from '@uk/chart';
import type { ChartBreak, ChartNote, Singer } from '@uk/chart';
import type { NoteType } from '@uk/editor-model';
import { isLinked } from './scene.ts';
import type { ArrangedItem, Scene } from './scene.ts';
import { NO_DASH, drawDiamond, drawText, drawUpright } from './shapes.ts';
import { beatToX, noteHeight, notesTop, pitchToY, notesBottom, guideBottom, xToBeat } from './viewport.ts';

type Context = CanvasRenderingContext2D;

const OTHER_DASH = [4, 3];
const BREAK_DASH = [5, 3];
const BREAK_DASH_SELECTED = [6, 4];
const PASTE_DASH = [4, 4];
/** Further away than this, notes have no syllables and line breaks are only hinted at. */
const FAR_ZOOM = 1;
const FAR_BREAK = 0.35;

/** What stands above a note, and how far from its end. */
const MARKS: Readonly<Record<NoteType, { text: string; back: number }>> = {
  normal: { text: '', back: 0 }, golden: { text: '★', back: 16 }, rap: { text: 'R', back: 13 }, goldenRap: { text: 'G', back: 13 },
  freestyle: { text: 'F', back: 12 },
};

export function drawNotes(ctx: Context, scene: Scene): void {
  for (const item of scene.arranged.items) {
    if (item.element.type === 'break') drawBreak(ctx, scene, item, item.element);
    else drawNote(ctx, scene, item, item.element);
  }
}

function drawBreak(ctx: Context, scene: Scene, item: ArrangedItem, line: ChartBreak): void {
  const { editor: { selection }, view, theme, arranged } = scene;
  const x = beatToX(view, line.startBeat);
  if (x < -10 || x > view.width + 10) return;
  const selected = selection.kind === 'notes' && selection.ids.has(line.id);
  // In a duet a line break for one singer has their colour; one for both is red
  const color = arranged.duet && line.singer != null && !isLinked(line) ? theme.singers[line.singer as Singer]
    : selected ? theme.lineBreakSelected : theme.lineBreak;
  const top = notesTop(view);
  const bottom = notesBottom(view);
  // With the whole song on the screen they would hide the notes
  if (!selected && view.zoom < FAR_ZOOM) {
    ctx.globalAlpha = FAR_BREAK * (item.other ? theme.otherSinger : 1);
    drawUpright(ctx, x, top, bottom, color, 1, NO_DASH);
    ctx.globalAlpha = 1;
    return;
  }
  const size = selected ? 8 : 6;
  const middle = (top + bottom) / 2;
  if (item.other) ctx.globalAlpha = theme.otherSinger;
  drawUpright(ctx, x, top, bottom, color, selected ? 4 : 3, selected ? BREAK_DASH_SELECTED : BREAK_DASH);
  drawDiamond(ctx, x, middle, size, color);
  if (selected) drawText(ctx, `break @${line.startBeat}`, x, middle - size - 4, theme.fonts.small, color, 'center');
  ctx.globalAlpha = 1;
}

function drawNote(ctx: Context, scene: Scene, { type, label, problem, other: othersNote }: ArrangedItem, note: ChartNote): void {
  const { editor, view, theme, arranged, found, hollow } = scene;
  const x = beatToX(view, note.startBeat);
  const width = note.duration * view.zoom;
  if (x + width < -4 || x > view.width + 4) return;
  const height = noteHeight(view);
  const top = pitchToY(view, note.pitch) - height / 2;
  const selected = editor.selection.kind === 'notes' && editor.selection.ids.has(note.id);
  const cut = editor.clipboard?.cutIds.has(note.id) ?? false;
  const opacity = othersNote ? theme.otherSinger : 1;
  const { fill } = theme;

  const colors = theme.notes[type];
  const singer = arranged.duet && note.singer != null && !isLinked(note) ? note.singer as Singer
    : arranged.duet ? editor.activeSinger : 1;
  const radius = type === 'rap' || type === 'goldenRap' ? 0 : Math.min(height / 2, 3);
  const gold = type === 'golden' || type === 'goldenRap';
  ctx.fillStyle = arranged.duet && type !== 'freestyle' ? theme.singers[singer] : colors.fill ?? theme.singers[singer];
  ctx.globalAlpha = opacity * (hollow ? (selected ? fill.hollowSelected : fill.hollow)
    : selected ? fill.selected : cut ? fill.cut : fill.normal);
  ctx.beginPath();
  ctx.roundRect(x, top, width, height, radius);
  ctx.fill();

  ctx.globalAlpha = opacity;
  if (selected) {
    drawFrame(ctx, x, top, width, height, 1, theme.selection, 1.5, 3);
  } else {
    if (cut) ctx.globalAlpha = opacity * theme.cutBorder;
    if (othersNote || type === 'freestyle') ctx.setLineDash(OTHER_DASH);
    drawFrame(ctx, x, top, width, height, 0, arranged.duet && !gold && type !== 'freestyle' ? theme.singers[singer] : colors.border ?? theme.singers[singer], gold ? 2 : 1, radius);
    if (othersNote || type === 'freestyle') ctx.setLineDash(NO_DASH);
    ctx.globalAlpha = opacity;
  }
  // Sung by both: a second border in the other singer's colour
  if (arranged.duet && isLinked(note)) drawFrame(ctx, x, top, width, height, 3, theme.singers[other(editor.activeSinger)], 1.5, radius);
  if (found?.ids.has(note.id)) {
    const current = found.current === note.id;
    drawFrame(ctx, x, top, width, height, 1, current ? theme.foundCurrent : theme.found, current ? 3 : 2);
  }

  const mark = MARKS[type];
  if (mark.text && width > 14) {
    drawText(ctx, mark.text, x + width - mark.back, top - 5, type === 'freestyle' ? theme.fonts.markSmall : theme.fonts.mark, colors.mark);
  }
  const endsWord = note.syllable.endsWith(' ');
  if (label && view.zoom > FAR_ZOOM && width > 10) {
    ctx.font = theme.fonts.syllable;
    ctx.textAlign = 'left';
    ctx.fillStyle = hollow || cut ? (endsWord ? theme.textWordEnd : theme.text) : '#10142b';
    ctx.fillText(label, x + 3, top + height / 2 + 3.5, width - 6);
  }
  if (problem) drawFrame(ctx, x, top, width, height, 1, theme.problem, 2);
  if (!endsWord && width > 6) {
    ctx.fillStyle = theme.joined;
    ctx.beginPath();
    ctx.arc(x + width - 4, top + 4, 3, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

/** A border `outside` pixels around a note. */
function drawFrame(
  ctx: Context, x: number, top: number, width: number, height: number, outside: number, color: string, thickness: number, radius = 0,
): void {
  ctx.strokeStyle = color;
  ctx.lineWidth = thickness;
  if (!radius) {
    ctx.strokeRect(x - outside, top - outside, width + outside * 2, height + outside * 2);
    return;
  }
  ctx.beginPath();
  ctx.roundRect(x - outside, top - outside, width + outside * 2, height + outside * 2, radius);
  ctx.stroke();
}

/** Cut or copied notes under the pointer, where a paste would put them. */
export function drawPaste(ctx: Context, scene: Scene): void {
  const { editor: { clipboard }, view, theme, pointer } = scene;
  if (!clipboard || !pointer) return;
  const from = Math.round(xToBeat(view, pointer.x));
  const height = noteHeight(view);
  ctx.globalAlpha = 0.4;
  for (const { startBeat, duration, pitch, syllable } of clipboard.notes) {
    const x = beatToX(view, from + startBeat);
    const width = duration * view.zoom;
    if (x + width < 0 || x > view.width) continue;
    const top = pitchToY(view, pitch) - height / 2;
    ctx.fillStyle = theme.paste;
    ctx.fillRect(x, top, width, height);
    drawFrame(ctx, x, top, width, height, 0, theme.paste, 1);
    if (view.zoom > FAR_ZOOM && width > 10) drawText(ctx, syllable.trim(), x + 2, top + height / 2 + 3, theme.fonts.syllable, theme.text);
  }
  ctx.globalAlpha = 1;
  drawUpright(ctx, beatToX(view, from), 0, guideBottom(view), theme.paste, 2, PASTE_DASH);
}
