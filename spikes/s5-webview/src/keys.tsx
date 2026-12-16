import { For, createSignal, createStore, onSettled } from "solid-js";
import { commands, type RunConfig } from "./bindings";
import { environment } from "./stats";

type Entry = {
  type: string; key: string; code: string; data: string; repeat: boolean; composing: boolean; keyCode: number;
  target: string; ms: number; stamp: number; trusted: boolean;
};
const KEY_EVENTS = ["keydown", "keypress", "keyup"];
const TEXT_EVENTS = ["beforeinput", "input", "compositionstart", "compositionupdate", "compositionend"];
const FOCUS_EVENTS = ["focusin", "focusout", "pointerdown", "click"];

export function KeysPage(props: { config: RunConfig }) {
  const [log, setLog] = createStore<Entry[]>([]);
  const [counts, setCounts] = createStore({ down: 0, repeats: 0, up: 0, native: 0, buttonClicks: 0 });
  const [text, setText] = createSignal("");
  const [active, setActive] = createSignal("");
  const all: Entry[] = [];
  let canvas!: HTMLCanvasElement;

  const name = (t: EventTarget | null) => (t instanceof Element ? t.id || t.tagName.toLowerCase() : "window");

  onSettled(() => {
    const note = (e: Event) => {
      const k = e as KeyboardEvent & InputEvent;
      const entry: Entry = {
        type: e.type, key: k.key ?? "", code: k.code ?? "", data: k.data ?? "", repeat: !!k.repeat,
        composing: !!k.isComposing, keyCode: k.keyCode ?? 0, target: name(e.target),
        ms: Math.round(performance.now() * 10) / 10, stamp: Math.round(e.timeStamp * 10) / 10, trusted: e.isTrusted,
      };
      all.push(entry);
      setLog((l) => {
        l.unshift(entry);
        if (l.length > 60) l.pop();
      });
      setActive(name(document.activeElement));
    };
    const space = (e: KeyboardEvent) => {
      if (e.code !== "Space") return;
      setCounts((c) => {
        if (e.type === "keyup") c.up++;
        else if (e.repeat) c.repeats++;
        else c.down++;
      });
    };
    // Circumstances under which a press could arrive twice
    const twist = (e: KeyboardEvent) => {
      if (e.code !== "Space") return;
      const { variant } = props.config;
      if (variant.includes("prevent")) e.preventDefault();
      if (variant.includes("focus")) (document.activeElement === canvas ? document.getElementById("button") : canvas)?.focus();
    };
    const busy = props.config.variant.includes("busy")
      ? setInterval(() => { const t = performance.now(); while (performance.now() - t < 350); }, 400)
      : 0;
    window.addEventListener("keydown", twist);
    const types = [...KEY_EVENTS, ...TEXT_EVENTS, ...FOCUS_EVENTS];
    for (const type of types) window.addEventListener(type, note, true);
    window.addEventListener("keydown", space, true);
    window.addEventListener("keyup", space, true);
    // What the toolkit got for the same key presses
    const timer = setInterval(async () => {
      const keys = await commands.nativeKeys();
      for (const k of keys) all.push({ type: `gtk-${k.kind}`, key: k.key, code: "", data: "", repeat: false, composing: false, keyCode: 0, target: "gtk", ms: 0, stamp: k.eventMs, trusted: !k.sendEvent });
      const presses = keys.filter((k) => k.key === "space" && k.kind === "press").length;
      if (presses) setCounts((c) => void (c.native += presses));
    }, 200);
    if (props.config.auto) {
      void environment().then((env) => {
        void commands.logLine("KEYS READY");
        setTimeout(async () => {
          await commands.report(`keys-${props.config.variant || "run"}`, JSON.stringify({ environment: env, counts: { ...counts }, text: text(), events: all }, null, 1));
          await commands.finish();
        }, props.config.seconds * 1000);
      });
    }
    return () => {
      clearInterval(timer);
      clearInterval(busy);
      window.removeEventListener("keydown", twist);
      for (const type of types) window.removeEventListener(type, note, true);
      window.removeEventListener("keydown", space, true);
      window.removeEventListener("keyup", space, true);
    };
  });

  const reset = () => {
    setCounts((c) => { c.down = c.repeats = c.up = c.native = c.buttonClicks = 0; });
    setLog(() => []);
  };

  return (
    <div class="page">
      <div class="bar">
        <button id="button" onClick={() => setCounts((c) => void c.buttonClicks++)}>A button (Space presses it)</button>
        <input id="text" placeholder="Type here" style={{ width: "600px" }} value={text()} onInput={(e) => setText(e.currentTarget.value)} />
        <button id="reset" onClick={reset}>Reset counts</button>
        <button onClick={() => void commands.finish()}>Close</button>
      </div>
      <canvas id="canvas" tabindex="0" ref={(el) => (canvas = el)} width={1200} height={200} style={{ width: "1200px", height: "200px", background: "#24425f" }} onPointerDown={() => canvas.focus()} />
      <canvas id="plain" width={1200} height={100} style={{ width: "1200px", height: "100px", background: "#3f2a52" }} />
      <div class="counts">
        <b>Space: keydown</b><b>keydown (repeat)</b><b>keyup</b><b>GTK presses</b><b>button clicks</b><b>focus is on</b>
        <span>{counts.down}</span><span>{counts.repeats}</span><span>{counts.up}</span><span>{counts.native}</span><span>{counts.buttonClicks}</span><span>{active()}</span>
      </div>
      <div>Text: {text()}</div>
      <div class="log">
        <For each={log} keyed={false}>
          {(e) => <div>{`${e().type.padEnd(18)} ${e().key.padEnd(12)} ${e().code.padEnd(10)} ${e().repeat ? "repeat" : "      "} ${e().composing ? "composing" : "         "} ${e().data.padEnd(8)} on ${e().target.padEnd(8)} ${e().stamp}`}</div>}
        </For>
      </div>
    </div>
  );
}
