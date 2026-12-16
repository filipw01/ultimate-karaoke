# Solid 2 notes

For whoever writes interface code here. Versions: `solid-js` 2.0.5, `@solidjs/web` 2.0.5, `@solidjs/vite-plugin`
3.0.1, TypeScript 7.0.2, Vite 8.4.4.

**Do not write Solid from memory.** Most examples on the web, and what language models remember, are Solid 1 or React.
Read `node_modules/solid-js/CHEATSHEET.md` (complete, ships with the version you use); warnings are explained in
`node_modules/solid-js/skills/reactivity-diagnostics/SKILL.md`. The official guide is
[MIGRATION.md](https://github.com/solidjs/solid/blob/main/documentation/solid-2.0/MIGRATION.md).

✔ = checked against the installed version by [`checks/solid2.mjs`](checks/solid2.mjs)
(`node --conditions=browser --conditions=development checks/solid2.mjs`). ◆ = used in this spike's pages, so compiled
and run in WebKitGTK. Points without a mark are from the shipped documentation only.

## Setup ◆

- Packages: `solid-js`, `@solidjs/web`, and for the build `@solidjs/vite-plugin`. The old `vite-plugin-solid` is still
  "latest" 2.11 on npm: that one is for Solid 1.
- `tsconfig.json`: `"jsx": "preserve"`, `"jsxImportSource": "@solidjs/web"`.
- `solid-js/web` and `solid-js/store` no longer exist ✔. `render`, `Portal`, `dynamic` come from `@solidjs/web`; stores
  come from `solid-js` ✔.

## What replaced what ✔

| Solid 1 | Solid 2 |
|---|---|
| `createEffect(fn)` | `createEffect(compute, apply)`: the first half reads, the second acts |
| `onMount(fn)` | `onSettled(() => { …; return cleanup })` |
| `on(dep, fn)` | the first half of `createEffect` |
| `batch(fn)` | nothing: writes are always batched; `flush()` applies them now |
| `createResource` | an async `createMemo`, under `<Loading>` |
| `Suspense`, `ErrorBoundary`, `Index` | `<Loading>`, `<Errored>`, `<For keyed={false}>` |
| `mergeProps`, `splitProps`, `unwrap` | `merge`, `omit`, `snapshot` |
| `setStore("a", "b", v)`, `produce` | `setStore((s) => { s.a.b = v; })` |
| `createSelector` | `createProjection` |
| `classList={{…}}`, `use:x`, `on:x` | `class={["base", { on: x() }]}`, `ref={x()}`, `onX` |
| `<Ctx.Provider value>` | `<Ctx value>` |

`createRenderEffect` still exists. It is what JSX is compiled to; application code uses `createEffect`.

## Reading and writing

- **A write is not readable at once** ✔. `setN(1); n()` gives the old value until the next microtask or `flush()`. This
  holds for stores too. Code that reads back its own write (for example a scroll handler that sets a position and then
  measures the rows) needs `flush()` between ◆. Several `setN((n) => n + 1)` in a row do add up ✔.
- `flush()` belongs in event handlers, animation frames and tests; not inside effects or actions (there are warnings for both).
- **Writing inside a memo or the first half of an effect throws** in development ✔. Derive instead:
  `createMemo`, or `createSignal(() => props.x)` for a derived value that can also be set ◆.
- **Do not read signals or props at the top of a component**, and do not destructure props: the value freezes. Read in
  JSX, in a memo, in the first half of an effect, or in an event handler.
- Pass values, not accessors: `<Row song={song()} />`.

## Effects ✔

- Only reads in the first half are tracked.
- **Effects do not compare.** If the first half runs again and returns the same value, the second half runs again. Put a
  memo in between (`const playing = createMemo(() => state() === "playing")`) when that matters.
- The second half gets `(value, previous)` and may return a cleanup. `{ defer: true }` skips the first run.
- `{ effect, error }` as the second argument catches errors, also those of a rejected promise.
- Set up and clean up once per component with `onSettled`; do not use `onCleanup` for that.
- A `createRoot` inside another one ends with the outer one ✔. To outlive it: `runWithOwner(null, …)`.

## Stores ✔

- Change the draft; do not build new objects. Only readers of the changed field run again. Returning a new value from
  the setter replaces (use it for `filter`); items that stay keep their identity.
- Assigning to the store outside its setter does nothing, without an error.
- **Selection**: `createProjection` over the selected id, then `isSelected[row]`: two rows run again, not all ✔ ◆.
- **Do not put 30,000 songs in a store.** Keep them as plain objects in an array, and put what changes into signals: the
  order and the filter result as a `Uint32Array` of indexes ◆. (Typed arrays in a store stay plain ✔.)

## Async: the trap ✔

An async memo does not have a "loading" flag; the interface waits for it. **When something on screen reads the async
value, every write made in the same batch as its input is held back until the data arrives**: and so is every later
write to those same signals. Measured with a 40 ms load: `setId(2); setMenu("shut")` leaves *both* at their old values,
also for code that reads them, until the load is over; another signal written in a batch of its own goes through.

For us that means: a click that selects a song, closes a menu and triggers a request to the engine would do nothing
visible until the engine answers (which may be busy separating). So:

- `latest(id)` reads the new value while it is held ✔.
- `onFlush(() => setMenu("shut"))` keeps one write out of the hold ✔.
- **`createDeferred(() => load(id()))` never holds anything**: the input changes at once, the old data stays until the new
  arrives, `isPending(() => data())` says so. Make this the normal form for requests to the Python engine ✔.
- `<Loading>` shows its fallback only before the first value.
- Reads in `createEffect` alone do not hold anything ✔. Holding comes from what is rendered.
- `refresh(data)` asks again quietly. For a visible wait: `affects(data); refresh(data)`.
- An `action` with `createOptimistic(false)` gives a "saving…" flag that falls back by itself ✔.

## Lists ◆

- `<For each>`: the item is plain, the index a function. With `keyed={false}` the other way round.
- New objects for the same songs rebuild all rows. Key by a field: `keyed={(s) => s.id}`.
- WebKitGTK 2.54 has `Element.moveBefore` switched off, so a focused row that moves loses the focus.
- **Virtual scrolling**: use a fixed set of row elements and change what they show, as in [`src/table.tsx`](src/table.tsx).
  `<Repeat from count>` (the documentation's recipe) creates and removes rows while scrolling: with every row new in
  every frame it took 13.5 ms of script against 8.3 ms, and fell to 43 frames a second.

## Elements ◆

- Event names need the capital letter: `onClick`. `onclick={fn}` sets an attribute and does nothing.
- `onClick={a() ? f : g}` is decided once. Decide inside the handler.
- Attributes are lower case: `tabindex`.
- A `ref` runs before the element is in the page. Measure and listen in `onSettled`.
- Inputs: keep what is typed in a signal with `onInput`. If `value` is bound to something that does not follow the typing,
  another attribute's change can overwrite the text.

## What we should avoid

- **Fast data in signals** (clock, meters, pitch, anything above about 20 per second). Draw it from the channel's callback
  or an animation frame to a canvas ◆. Solid warns about such signals (`HOT_SCOPE_RERUNS`), but only with its
  diagnostics on.
- Effects that copy one value into another. That is a memo.
- `untrack` to silence a warning. The value is then simply wrong later.
- Adding a library before checking that its `peerDependencies` allow `solid-js` 2. On 2026-12-16 the router, Kobalte and
  Floating UI do; many others are Solid 1 only.
