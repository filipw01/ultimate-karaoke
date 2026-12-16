// Checks the claims of SOLID2-NOTES.md against the installed solid-js.
// node --conditions=browser --conditions=development checks/solid2.mjs
import * as S from "solid-js";
import * as W from "@solidjs/web";
import { readFileSync } from "node:fs";

const { createSignal, createMemo, createEffect, createRoot, createStore, createProjection, flush, untrack, merge, omit, snapshot, isPending, refresh, action, createOptimistic, onSettled, onFlush, latest, createDeferred, createRenderEffect } = S;
const version = JSON.parse(readFileSync(new URL("../node_modules/solid-js/package.json", import.meta.url))).version;
let failed = 0;
const check = (name, ok, extra = "") => { if (!ok) failed++; console.log(`${ok ? "ok  " : "FAIL"} ${name}${extra ? `  (${extra})` : ""}`); };
const warnings = [];
for (const m of ["warn", "error"]) console[m] = (...a) => warnings.push(a.map(String).join(" "));
const warned = (code) => warnings.some((w) => w.includes(code));
const tick = (ms = 5) => new Promise((r) => setTimeout(r, ms));
const root = (fn) => createRoot((dispose) => { const r = fn(dispose); return r; });

console.log("solid-js", version);
const gone = ["createResource", "onMount", "batch", "on", "Index", "Suspense", "SuspenseList", "ErrorBoundary", "createComputed", "mergeProps", "splitProps", "unwrap", "produce", "createMutable", "createSelector", "startTransition", "useTransition", "catchError", "onError", "observable", "indexArray", "createRenderEffect"];
console.log("still exported:", gone.filter((n) => n in S).join(", ") || "none");
for (const n of ["createResource", "onMount", "batch", "on", "Index", "Suspense", "ErrorBoundary", "mergeProps", "splitProps", "produce", "createSelector"]) check(`${n} is gone`, !(n in S));
for (const n of ["For", "Show", "Switch", "Match", "Repeat", "Loading", "Errored", "Reveal", "onFlush", "latest", "until", "affects", "createDeferred", "from", "reconcile", "deep"]) check(`${n} is in solid-js`, n in S);
for (const n of ["render", "Portal", "dynamic"]) check(`${n} is in @solidjs/web`, n in W);
for (const sub of ["web", "store"]) {
  let found = true;
  try { await import(`solid-js/${sub}`); } catch { found = false; }
  check(`solid-js/${sub} does not resolve`, !found);
}

{ // reads lag writes
  const [n, set] = createSignal(0);
  set(1);
  const before = n();
  flush();
  check("a write is readable only after flush()", before === 0 && n() === 1);
  set(2); await null; await null;
  check("… or after the microtask", n() === 2);
  set((c) => c + 1); set((c) => c + 1); flush();
  check("function setters see the pending value", n() === 4, `n = ${n()}`);
}
{ // effects
  const seen = [];
  const [a, setA] = createSignal(0);
  const [b, setB] = createSignal("x");
  let cleaned = 0;
  root(() => createEffect(() => a(), (v, prev) => { b(); seen.push([v, prev]); return () => cleaned++; }));
  flush();
  check("an effect runs after flush with (value, undefined)", seen.length === 1 && seen[0][0] === 0 && seen[0][1] === undefined);
  setB("y"); flush();
  check("reads in the apply half are not tracked", seen.length === 1);
  setA(1); flush();
  check("apply gets the previous value, returned cleanup ran", seen[1]?.[1] === 0 && cleaned === 1);
  let threw = "";
  try { root(() => createEffect(() => a())); flush(); } catch (e) { threw = String(e); }
  check("createEffect with one function fails", !!threw || warned("MISSING_EFFECT_FN"), threw.slice(0, 80));
  let runs = 0;
  const [n, setN] = createSignal(1);
  root(() => createEffect(() => n() > 0, () => { runs++; }));
  flush(); setN(2); flush();
  check("effects do not compare: equal result, apply ran again", runs === 2, `runs = ${runs}`);
  let memoRuns = 0;
  root(() => { const positive = createMemo(() => n() > 0); createEffect(() => positive(), () => { memoRuns++; }); });
  flush(); setN(3); flush();
  check("a memo in between stops that", memoRuns === 1);
  let deferred = 0;
  root(() => createEffect(() => n(), () => { deferred++; }, { defer: true }));
  flush(); const d0 = deferred; setN(4); flush();
  check("defer skips the first run", d0 === 0 && deferred === 1);
}
{ // writes in owned scopes
  const [n] = createSignal(1);
  const [, setX] = createSignal(0);
  let threw = "";
  try { root(() => { const m = createMemo(() => { setX(n()); return 1; }); m(); }); flush(); } catch (e) { threw = String(e); }
  check("writing a signal in a memo throws in dev", threw.includes("REACTIVE_WRITE") || warned("REACTIVE_WRITE"), threw.slice(0, 60));
  let applied = false;
  const [y, setY] = createSignal(0);
  root(() => createEffect(() => n(), (v) => { setY(v + 1); applied = true; }));
  flush(); flush();
  check("writing in an effect's apply half works", applied && y() === 2);
}
{ // stores
  const [s, set] = createStore({ user: { name: "A" }, list: [{ id: 1, v: 1 }, { id: 2, v: 2 }] });
  const first = s.list[0];
  set((d) => { d.user.name = "B"; d.list.push({ id: 3, v: 3 }); });
  const before = s.user.name;
  flush();
  check("store writes go through a draft and lag too", before === "A" && s.user.name === "B" && s.list.length === 3, `before flush: ${before}`);
  set((d) => d.list.length ? { ...d, list: d.list.filter((x) => x.id !== 2) } : d); flush();
  check("returned value replaces; kept items keep identity", s.list.length === 2 && s.list[0] === first);
  let pathSetter = "";
  try { set("user", "name", "C"); flush(); pathSetter = s.user.name; } catch (e) { pathSetter = "threw"; }
  check("path setters are gone", pathSetter !== "C", pathSetter);
  s.user.name = "Z"; flush();
  check("direct assignment is ignored", s.user.name === "B");
  check("snapshot gives plain data", !Object.is(snapshot(s), s) && JSON.stringify(snapshot(s).user) === '{"name":"B"}');
  let runs = 0;
  root(() => createEffect(() => s.list[0].v, () => { runs++; }));
  flush(); set((d) => { d.list[1].v = 99; }); flush();
  check("a reader of one field is not woken by another", runs === 1);
  const plain = new Uint32Array([3, 1, 2]);
  const [o] = createStore({ plain });
  check("typed arrays in a store stay as they are", o.plain === plain);
}
{ // projection as a selector
  const [sel, setSel] = createSignal(1);
  const runs = {};
  root(() => {
    const is = createProjection((d) => { for (const k of Object.keys(d)) delete d[k]; d[sel()] = true; }, {});
    for (let i = 0; i < 5; i++) createEffect(() => !!is[i], () => { runs[i] = (runs[i] ?? 0) + 1; });
  });
  flush(); setSel(2); flush();
  check("createProjection as selector: only two rows ran again", JSON.stringify(runs) === '{"0":1,"1":2,"2":2,"3":1,"4":1}', JSON.stringify(runs));
}
{ // props helpers
  const m = merge({ a: 1, b: 2 }, { b: undefined });
  check("merge: undefined overrides", m.b === undefined && m.a === 1);
  const o = omit({ a: 1, b: 2 }, "a");
  check("omit", !("a" in o) && o.b === 2);
}
{ // async
  const [id, setId] = createSignal(1);
  let calls = 0;
  const seen = [];
  let pending = [];
  root(() => {
    const song = createMemo(async () => { const i = id(); calls++; await tick(10); return `song ${i}`; });
    createEffect(() => song(), (v) => { seen.push(v); });
    createEffect(() => isPending(() => song()), (p) => { pending.push(p); });
  });
  flush();
  await tick(30);
  check("an async memo delivers through an effect", seen.join() === "song 1", seen.join());
  setId(2); flush();
  await tick(30);
  check("isPending was true in between", pending.includes(true), JSON.stringify(pending));
  check("then the new value", seen.join() === "song 1,song 2" && calls === 2, `${seen.join()} calls ${calls}`);
  let caught;
  root(() => { const bad = createMemo(async () => { throw new Error("no"); }); createEffect(() => bad(), { effect() {}, error: (e) => { caught = e; } }); });
  flush(); await tick(10);
  check("a rejected memo reaches the effect's error handler", String(caught).includes("no"), String(caught));
}
{ // What a write waits for while async data that depends on it loads. A render effect stands for JSX.
  const held = async (Data, write) => {
    const [id, setId] = createSignal(1);
    const [menu, setMenu] = createSignal("open");
    const [far, setFar] = createSignal(0);
    root(() => {
      const song = Data(async () => { const i = id(); await tick(40); return `song ${i}`; });
      for (const read of [song, id, menu, far]) createRenderEffect(() => read(), () => {});
    });
    flush(); await tick(80);
    write(setId, setMenu); flush(); await tick(2);
    const early = { id: id(), latest: latest(id), menu: menu() };
    setFar(1); flush(); setMenu("again"); flush(); await tick(2);
    const later = { menu: menu(), far: far() };
    await tick(80);
    return { early, later, end: { id: id(), menu: menu(), far: far() } };
  };
  const together = (setId, setMenu) => { setId(2); setMenu("shut"); };
  const one = await held(createMemo, together);
  check("rendered: the input and all writes made with it wait for the data", one.early.id === 1 && one.early.menu === "open" && one.early.latest === 2, JSON.stringify(one));
  check("  … a later write to a held signal waits too, one to another signal does not", one.later.menu === "open" && one.later.far === 1);
  check("  … then everything lands", one.end.id === 2 && one.end.menu === "again");
  const two = await held(createMemo, (setId, setMenu) => { onFlush(() => setMenu("shut")); setId(2); });
  check("onFlush keeps a write out of the hold", two.early.menu === "shut" && two.early.id === 1, JSON.stringify(two.early));
  const three = await held(createDeferred, together);
  check("createDeferred: nothing waits, the data comes later", three.early.id === 2 && three.early.menu === "shut", JSON.stringify(three.early));
}
{
  const [id, setId] = createSignal(1);
  const log = [];
  root(() => {
    const song = createDeferred(async () => { const i = id(); await tick(30); return i; });
    createRenderEffect(() => `${song()} ${isPending(() => song())}`, (v) => { log.push(v); });
  });
  flush(); await tick(60); setId(2); flush(); await tick(60);
  check("createDeferred with isPending: old value + pending, then the new one", log.join() === "1 false,1 true,2 false", log.join());
}
{ // actions
  const log = [];
  const [saving, setSaving] = root(() => createOptimistic(false));
  root(() => createEffect(() => saving(), (v) => { log.push(v); }));
  flush();
  const save = action(function* () { setSaving(true); yield tick(10); return "done"; });
  const p = save();
  await tick(2);
  const during = saving();
  const result = await p; await tick(5);
  check("an optimistic flag is true during an action and reverts", during === true && saving() === false && result === "done", `${log}`);
}
{ // onSettled, createRoot ownership, untrack
  let settled = 0, cleaned = 0, dispose;
  root((d) => { dispose = d; onSettled(() => { settled++; return () => cleaned++; }); });
  flush();
  dispose(); flush();
  check("onSettled runs once, its returned cleanup on disposal", settled === 1 && cleaned === 1);
  const [n, setN] = createSignal(0);
  let inner = 0, out;
  createRoot((d) => { out = d; createRoot(() => createEffect(() => n(), () => { inner++; })); });
  flush(); out(); setN(1); flush();
  check("an inner root is disposed with the outer one", inner === 1);
  check("untrack reads", untrack(() => n()) === 1);
}
console.log(failed ? `${failed} FAILED` : "all ok");
process.exit(failed ? 1 : 0);
