import { onSettled } from "solid-js";
import { Channel } from "@tauri-apps/api/core";
import { commands, type ClockMessage, type RunConfig } from "./bindings";
import { GameView, type Mode } from "./game";
import { environment, measureFrames, sleep } from "./stats";

/** Variants: `direct` draws the text anew in every frame, `cached` once per line. Add `-clock` for 60 messages/s. */
export function CanvasPage(props: { config: RunConfig }) {
  let canvas!: HTMLCanvasElement;
  onSettled(() => {
    const ctx = canvas.getContext("2d")!;
    const { config } = props;
    const mode: Mode = config.variant.startsWith("cached") ? "cached" : "direct";
    const view = new GameView(ctx, mode);
    if (config.auto) {
      void run(view, mode);
      return;
    }
    let frame = requestAnimationFrame(function tick(now) {
      view.draw(now / 1000);
      frame = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(frame);
  });

  async function run(view: GameView, mode: Mode) {
    const { seconds, variant } = props.config;
    await document.fonts.ready;
    await sleep(500);
    let messages = 0;
    const result: Record<string, unknown> = { mode, environment: await environment() };
    if (!variant.includes("cold")) result.firstUseOfEachScriptMs = view.warmUp();
    if (variant.endsWith("-clock")) {
      const clock = new Channel<ClockMessage>(() => void messages++);
      void commands.streamChannel(clock, 60, seconds, 0);
    }
    const shots = new Set([1, 5, 9, 13].map((s) => s * 60));
    result.frames = await measureFrames(seconds, (t, f) => {
      view.draw(t);
      if (variant === "shots" && shots.has(f)) void commands.snapshot(`canvas-${f}`);
    });
    // The canvas is drawn by another process: does it keep up, or only take orders? Reading a pixel waits for it.
    const ctx = canvas.getContext("2d")!;
    const costs: number[] = [];
    for (let i = 0; i < 120; i++) {
      await new Promise((r) => requestAnimationFrame(r));
      ctx.getImageData(0, 0, 1, 1);
      const t0 = performance.now();
      view.draw(seconds + i / 60);
      ctx.getImageData(0, 0, 1, 1);
      costs.push(performance.now() - t0);
    }
    costs.sort((a, b) => a - b);
    result.drawAndWaitMs = { p50: costs[60], p95: costs[114], max: costs[119] };
    result.messages = messages;
    await commands.report(`canvas-${variant || mode}`, JSON.stringify(result, null, 2));
    await commands.finish();
  }

  return <canvas class="stage" ref={(el) => (canvas = el)} width={1920} height={1080} />;
}
