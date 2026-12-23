import { createEffect, createSignal, onSettled } from 'solid-js';
import { CHART_COLORS, drawScoreChart, songAt } from '../score-chart.ts';
import type { ChartLook, ChartModel } from '../score-chart.ts';

/** A canvas knows no `var(…)`: each colour goes through the canvas's own `color`. */
function lookOf(canvas: HTMLCanvasElement): ChartLook {
  const style = getComputedStyle(canvas);
  const color = (name: string) => {
    canvas.style.color = `var(${name})`;
    return style.color;
  };
  const look = {
    font: style.fontFamily, ink: color('--on-surface'), muted: color('--on-surface-variant'), surface: color('--surface-container-low'),
    raised: color('--surface-container-high'), grid: color('--ukd-grid'), axis: color('--outline-variant'), lines: CHART_COLORS.map(color),
  };
  canvas.style.color = '';
  return look;
}

/** The lines alone. What they mean, and every value, is in the table that belongs to it. */
export function ScoreChart(props: { model: ChartModel; name: string; /** In pixels. Without it the chart fills its box. */ height?: number }) {
  let canvas!: HTMLCanvasElement;
  /** As the drawing sees it, whose smallest type is 12 pixels: on a TV one of its pixels is several of the screen's. */
  const [box, setBox] = createSignal({ width: 0, height: 0, scale: 1 });
  const [hover, setHover] = createSignal(-1);
  /** Goes up when the colours or the screen's pixels change. */
  const [look, setLook] = createSignal(0);
  onSettled(() => {
    const again = () => setLook(n => n + 1);
    const sizes = new ResizeObserver(() => {
      const scale = props.height ? 1 : parseFloat(getComputedStyle(canvas).fontSize) / 15;
      setBox({ width: canvas.clientWidth / scale, height: canvas.clientHeight / scale, scale });
      again();
    });
    sizes.observe(canvas);
    const themes = new MutationObserver(again);
    themes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    return () => {
      sizes.disconnect();
      themes.disconnect();
    };
  });
  createEffect(() => props.model, () => void setHover(-1));
  createEffect(() => [props.model, box(), hover(), look()] as const, ([model, { width: across, height, scale }, song]) => {
    if (!across || !height) return;
    const ratio = devicePixelRatio * scale;
    canvas.width = Math.round(across * ratio);
    canvas.height = Math.round(height * ratio);
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    drawScoreChart(ctx, across, height, model, song, lookOf(canvas));
  });
  return (
    <canvas
      class="ukd-chart" role="img" aria-label={props.name} ref={el => (canvas = el)} style={props.height ? { height: `${props.height}px` } : {}}
      onPointerMove={event => setHover(songAt(props.model, box().width, box().height, event.offsetX / box().scale))} onPointerLeave={() => setHover(-1)}
    />
  );
}
