import { For, Repeat, Show, createMemo, createProjection, createSignal, flush, onSettled } from "solid-js";
import { commands, type RunConfig } from "./bindings";
import { fold, makeSongs, type Song } from "./songs";
import { environment, measureFrames, sleep, summary } from "./stats";

const ROW = 32;
const OVERSCAN = 12;
const COUNT = 30_000;

type Column = "title" | "artist" | "album" | "year" | "bpm" | "language";
const COLUMNS: Column[] = ["title", "artist", "album", "year", "bpm", "language"];

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

function sortedOrder(songs: Song[], column: Column): Uint32Array {
  const order = Uint32Array.from(songs, (_, i) => i);
  const value = (i: number) => songs[i]![column];
  if (column === "year" || column === "bpm") return order.sort((a, b) => songs[a]![column] - songs[b]![column] || a - b);
  return order.sort((a, b) => collator.compare(value(a) as string, value(b) as string) || a - b);
}

/** Cells of one row. `song` changes while the row's elements stay. */
function Cells(props: { song: Song | undefined }) {
  return (
    <>
      <span>{props.song?.id}</span>
      <span>{props.song?.title}</span>
      <span>{props.song?.artist}</span>
      <span>{props.song?.album}</span>
      <span>{props.song?.year}</span>
      <span>{props.song?.bpm}</span>
      <span>{props.song?.language}</span>
      <span class={["tag", { draft: !!props.song?.draft }]}>{props.song?.draft ? "Draft" : "Done"}</span>
    </>
  );
}

export function TablePage(props: { config: RunConfig }) {
  const made = performance.now();
  const songs = makeSongs(COUNT);
  const makeMs = performance.now() - made;

  const [query, setQuery] = createSignal("");
  const [sort, setSort] = createSignal<{ column: Column; down: boolean }>({ column: "title", down: false });
  const [top, setTop] = createSignal(0);
  const [height, setHeight] = createSignal(900);
  const [selected, setSelected] = createSignal(-1);
  // Two rows change when the selection moves, not all of them.
  const isSelected = createProjection<Record<number, boolean>>((draft) => {
    for (const key of Object.keys(draft)) delete draft[Number(key)];
    draft[selected()] = true;
  }, {});

  // Sorting is the dear part, so each column is sorted once and kept.
  const orders = new Map<Column, Uint32Array>();
  const order = createMemo(() => {
    const { column, down } = sort();
    if (!orders.has(column)) orders.set(column, sortedOrder(songs, column));
    const up = orders.get(column)!;
    return down ? up.slice().reverse() : up;
  });
  const visible = createMemo(() => {
    const terms = fold(query()).split(/\s+/).filter(Boolean);
    const all = order();
    return terms.length ? all.filter((i) => terms.every((t) => songs[i]!.haystack.includes(t))) : all;
  });

  const first = createMemo(() => Math.max(0, Math.floor(top() / ROW) - OVERSCAN));
  const slots = createMemo(() => Math.ceil(height() / ROW) + 2 * OVERSCAN + 1);
  const song = (row: number): Song | undefined => songs[visible()[row] ?? -1];

  let scroller!: HTMLDivElement;
  let search!: HTMLInputElement;
  const recycle = () => props.config.variant !== "repeat";

  onSettled(() => {
    setHeight(scroller.clientHeight);
    const observer = new ResizeObserver(() => setHeight(scroller.clientHeight));
    observer.observe(scroller);
    if (props.config.auto) void run();
    return () => observer.disconnect();
  });

  /** Somebody else turns the wheel (tools/keys.sh): rows follow the scroll event, as in the real app. */
  async function wheel() {
    await sleep(300);
    void commands.logLine("TABLE READY");
    let blank = 0;
    let moved = 0;
    let last = -1;
    const frames = await measureFrames(props.config.seconds, () => {
      const y = scroller.scrollTop;
      if (y !== last) moved++;
      last = y;
      if (first() * ROW > y || (first() + slots()) * ROW < y + scroller.clientHeight) blank++;
    });
    await commands.report("table-wheel", JSON.stringify({ environment: await environment(), moved, blank, frames }, null, 2));
    await commands.finish();
  }

  async function run() {
    if (props.config.variant === "wheel") return wheel();
    const seconds = props.config.seconds;
    await sleep(500);
    const result: Record<string, unknown> = { variant: recycle() ? "recycled" : "repeat", rows: COUNT, makeMs, environment: await environment() };
    const max = () => visible().length * ROW - scroller.clientHeight;
    let blank = 0;
    // After our update, does every pixel of the view have a row?
    const scrollTo = (y: number) => {
      scroller.scrollTop = y;
      setTop(scroller.scrollTop); // the scroll event comes later; take the position now
      flush();
      if (first() * ROW > scroller.scrollTop || (first() + slots()) * ROW < scroller.scrollTop + scroller.clientHeight) blank++;
    };
    const bounce = (distance: number) => {
      const m = max();
      const p = distance % (2 * m);
      return p < m ? p : 2 * m - p;
    };
    result.idle = await measureFrames(Math.min(5, seconds), () => {});
    result.slow = await measureFrames(seconds, (_, f) => scrollTo(bounce(f * 6)));
    result.fast = await measureFrames(seconds, (_, f) => scrollTo(bounce(f * 170)));
    await commands.snapshot("table");
    await sleep(500);
    result.everyRowNew = await measureFrames(seconds, (_, f) => scrollTo(bounce(f * 5000)));
    result.blankFrames = blank;

    // Typing: from the input event to the next frame after it.
    const typing: { query: string; hits: number; updateMs: number; toNextFrameMs: number }[] = [];
    for (const text of ["l", "lo", "lov", "love", "love 1", "love 12", "", "z", "zo", "zol", "zolta lodz", ""]) {
      const t0 = performance.now();
      search.value = text;
      search.dispatchEvent(new InputEvent("input", { bubbles: true }));
      flush();
      const t1 = performance.now();
      await new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
      typing.push({ query: text, hits: visible().length, updateMs: t1 - t0, toNextFrameMs: performance.now() - t0 });
      await sleep(60);
    }
    result.typing = typing;
    result.typingUpdate = summary(typing.map((t) => t.updateMs));

    const sorting: Record<string, { firstMs: number; againMs: number }> = {};
    for (const column of COLUMNS) {
      orders.delete(column);
      const time = () => {
        const t0 = performance.now();
        setSort({ column, down: false });
        flush();
        return performance.now() - t0;
      };
      const firstMs = time();
      await sleep(50);
      setSort({ column: column === "year" ? "bpm" : "year", down: false });
      flush();
      const againMs = time();
      sorting[column] = { firstMs, againMs };
      await sleep(50);
    }
    result.sorting = sorting;

    const t0 = performance.now();
    for (let i = 0; i < 1000; i++) { setSelected(i % 40); flush(); }
    result.selectionMoveMs = (performance.now() - t0) / 1000;
    await commands.report(`table-${result.variant}`, JSON.stringify(result, null, 2));
    await commands.finish();
  }

  return (
    <div class="page">
      <div class="bar">
        <input ref={(el) => (search = el)} placeholder="Search" value={query()} onInput={(e) => setQuery(e.currentTarget.value)} />
        <span>{visible().length} songs</span>
        <button onClick={() => void commands.finish()}>Close</button>
      </div>
      <div class="head">
        <span>#</span>
        <For each={COLUMNS}>
          {(column) => (
            <span onClick={() => setSort((s) => ({ column, down: s.column === column && !s.down }))}>
              {column} {sort().column === column ? (sort().down ? "▾" : "▴") : ""}
            </span>
          )}
        </For>
        <span>state</span>
      </div>
      <div class="scroll" ref={(el) => (scroller = el)} onScroll={(e) => setTop(e.currentTarget.scrollTop)}>
        <div class="spacer" style={{ height: `${visible().length * ROW}px` }}>
          <Show
            when={recycle()}
            fallback={
              // A row that leaves the window is thrown away, a new one is created for each that enters.
              <Repeat from={first()} count={Math.max(0, Math.min(slots(), visible().length - first()))}>
                {(row) => (
                  <div class={["row", { selected: !!isSelected[row] }]} style={{ transform: `translateY(${row * ROW}px)` }} onClick={() => setSelected(row)}>
                    <Cells song={song(row)} />
                  </div>
                )}
              </Repeat>
            }
          >
            {/* A fixed set of elements: slot s shows the one row in the window with row % slots == s. */}
            <Repeat count={slots()}>
              {(slot) => {
                const row = createMemo(() => {
                  const n = slots();
                  const start = first();
                  return start + ((((slot - start) % n) + n) % n);
                });
                return (
                  <div
                    class={["row", { selected: !!isSelected[row()] }]}
                    style={{ transform: `translateY(${row() * ROW}px)`, display: row() < visible().length ? "" : "none" }}
                    onClick={() => setSelected(row())}
                  >
                    <Cells song={song(row())} />
                  </div>
                );
              }}
            </Repeat>
          </Show>
        </div>
      </div>
    </div>
  );
}
