import { Channel } from "@tauri-apps/api/core";
import { For, createSignal, onSettled } from "solid-js";
import { commands, events, type ClockMessage, type RunConfig, type SendStats } from "./bindings";
import { GameView } from "./game";
import { environment, measureFrames, sleep, summary } from "./stats";

/** The core's clock in page time: the answer with the shortest round trip wins. */
async function clockOffset(rounds = 200) {
  const trips: number[] = [];
  let best = { trip: Infinity, offsetMs: 0 };
  for (let i = 0; i < rounds; i++) {
    const before = performance.now();
    const coreUs = await commands.ping();
    const after = performance.now();
    const trip = after - before;
    trips.push(trip);
    if (trip < best.trip) best = { trip, offsetMs: (before + after) / 2 - coreUs / 1000 };
  }
  return { ...best, roundTrip: summary(trips) };
}

type Arrival = { seq: number; sentMs: number; ms: number };

export function BridgePage(props: { config: RunConfig }) {
  const [lines, setLines] = createSignal<string[]>([]);
  let canvas!: HTMLCanvasElement;
  onSettled(() => void run());

  async function measure(
    title: string,
    offsetMs: number,
    start: (arrived: (seq: number, coreUs: number) => void) => Promise<SendStats>,
    draw: boolean,
  ) {
    const { seconds } = props.config;
    const got: Arrival[] = [];
    const handler: number[] = [];
    const view = new GameView(canvas.getContext("2d")!, "direct");
    await sleep(300);
    const sending = start((seq, coreUs) => {
      const ms = performance.now();
      got.push({ seq, sentMs: coreUs / 1000 + offsetMs, ms });
      handler.push(performance.now() - ms);
    });
    const frames = await measureFrames(seconds - 0.5, (t) => draw && view.draw(t));
    const sent = await sending;
    await sleep(300);
    const gaps = got.slice(1).map((a, i) => a.ms - got[i]!.ms);
    const result = {
      title, sent, received: got.length,
      inOrder: got.every((a, i) => a.seq === i),
      /** From `send` in Rust to our handler, in ms. */
      latencyMs: summary(got.map((a) => a.ms - a.sentMs)),
      intervalMs: summary(gaps),
      jitterMs: summary(gaps.map((g, i) => Math.abs(g - (got[i + 1]!.sentMs - got[i]!.sentMs)))),
      frames,
    };
    setLines((l) => [...l, `${title}: latency p50 ${result.latencyMs.p50} p99 ${result.latencyMs.p99} ms`]);
    return result;
  }

  async function run() {
    if (!props.config.auto) return;
    await sleep(500);
    const offset = await clockOffset();
    const { seconds } = props.config;
    const view = new GameView(canvas.getContext("2d")!, "direct");
    const channel = (hz: number, pad: number) => (arrived: (s: number, us: number) => void) =>
      commands.streamChannel(new Channel<ClockMessage>((m) => arrived(m.seq, m.coreUs)), hz, seconds, pad);
    const raw = (hz: number, pad: number) => (arrived: (s: number, us: number) => void) =>
      commands.streamRaw(new Channel<ArrayBuffer>((b) => {
        const v = new DataView(b);
        arrived(v.getFloat64(0, true), v.getFloat64(8, true));
      }), hz, seconds, pad);
    const event = async (arrived: (s: number, us: number) => void) => {
      const stop = await events.clockEvent.listen((e) => arrived(e.payload.seq, e.payload.coreUs));
      const sent = await commands.streamEvents(60, seconds);
      await sleep(200);
      stop();
      return sent;
    };
    const o = offset.offsetMs;
    const passes = [];
    const still = await measureFrames(seconds, () => {});
    const drawing = await measureFrames(seconds, (t) => view.draw(t));
    passes.push(await measure("channel-60-still", o, channel(60, 0), false));
    passes.push(await measure("channel-60-drawing", o, channel(60, 0), true));
    passes.push(await measure("event-60-still", o, event, false));
    passes.push(await measure("event-60-drawing", o, event, true));
    passes.push(await measure("raw-60-drawing", o, raw(60, 0), true));
    passes.push(await measure("channel-60-4kB-drawing", o, channel(60, 4000), true));
    passes.push(await measure("channel-60-16kB-drawing", o, channel(60, 16000), true));
    passes.push(await measure("raw-60-16kB-drawing", o, raw(60, 16000), true));
    passes.push(await measure("channel-500-drawing", o, channel(500, 0), true));

    const flood = [];
    for (const [count, pad] of [[5000, 0], [5000, 1000]] as const) {
      let n = 0;
      let last = 0;
      const t0 = performance.now();
      const done = new Promise<void>((r) => {
        void commands.floodChannel(new Channel<ClockMessage>(() => { last = performance.now(); if (++n === count) r(); }), count, pad);
      });
      await Promise.race([done, sleep(20_000)]);
      flood.push({ count, pad, received: n, usPerMessage: ((last - t0) * 1000) / n });
      await sleep(300);
    }
    const again = await clockOffset();
    await commands.report("bridge", JSON.stringify({
      environment: await environment(), offset, driftMs: again.offsetMs - offset.offsetMs, baseline: { still, drawing }, passes, flood,
    }, null, 2));
    await commands.finish();
  }

  return (
    <div style={{ position: "relative" }}>
      <canvas class="stage" ref={(el) => (canvas = el)} width={1920} height={1080} />
      <div class="log" style={{ position: "absolute", top: "0", left: "0" }}>
        <For each={lines()}>{(l) => <div>{l}</div>}</For>
      </div>
    </div>
  );
}
