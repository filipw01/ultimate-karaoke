/** The app's real page, bundled as for the app, in a Chromium without a window. Its Rust side is a stand-in: it tells the page
 * what a test gives it, and never answers what it does not know. */
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { type OpenPage, openHtml } from "../../../../packages/sofa/test/browser/chromium.ts";

const app = resolve(import.meta.dirname, "../..");
const languages = (code: string) =>
  Object.assign(
    {},
    ...["../../languages", "../../packages/game-view/languages", "../../packages/editor/languages", "../../packages/sofa/languages", "../../packages/creator-panels/languages"].map(
      (folder) => JSON.parse(readFileSync(resolve(app, folder, `${code}.json`), "utf8")),
    ),
  );

/** In the page. `tell(event, payload)`: as the core does. `answers`: by the command's name. */
const STAND_IN = `
  window.isTauri = true;
  const called = new Map(), heard = new Map();
  let last = 0;
  window.answers = {};
  window.tell = (event, payload) => (heard.get(event) ?? []).forEach(id => called.get(id)?.({ event, id, payload }));
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    transformCallback(callback) { called.set(++last, callback); return last; },
    unregisterCallback(id) { called.delete(id); },
    convertFileSrc: path => path,
    invoke(command, args) {
      if (command === "plugin:event|listen") {
        heard.set(args.event, [...(heard.get(args.event) ?? []), args.handler]);
        return Promise.resolve(args.handler);
      }
      const answer = window.answers[command];
      return answer === undefined ? new Promise(() => {}) : Promise.resolve(typeof answer === "function" ? answer(args) : answer);
    },
  };`;

/** `pictures`: a folder that stands for the Rust side's `picture://localhost`. */
function bundled(pictures?: string, updater = false, development = false): string {
  const folder = mkdtempSync(join(tmpdir(), "app-page-"));
  try {
    execFileSync(process.execPath, [join(app, "node_modules/vite/bin/vite.js"), "build", "--outDir", folder, "--emptyOutDir", "--logLevel", "error"], { cwd: app });
    const file = (path: string) => readFileSync(join(folder, path));
    const html = file("index.html").toString();
    const source = /src="([^"]+)"/.exec(html)![1]!;
    const css = /href="([^"]+\.css)"/.exec(html)![1]!;
    // From a file nothing else can be loaded: all in one, the fonts too
    const styles = file(css).toString().replace(/url\(["']?(\/assets\/[^)"']+\.woff2)["']?\)/g, (_, font: string) => `url(data:font/woff2;base64,${file(font).toString("base64")})`);
    const built = file(source).toString();
    const code = pictures ? built.replaceAll("picture://localhost", pathToFileURL(pictures).href) : built;
    return `<!doctype html><html lang="en"><meta charset="utf-8"><style>${styles}</style><body><div id="root"></div>
<script>${STAND_IN}
  const TEXTS = ${JSON.stringify({ en: languages("en"), pl: languages("pl") }).replaceAll("</", "<\\/")};
  const texts = language => ({ language, texts: TEXTS[language] });
  Object.assign(answers, {
    whats_new: [],
    check_app_update: ({previews}) => previews ? {version: "0.1.0-macos.3", notes: ["New release notes"]} : null,
    install_app_update: ({version}) => { window.requested = version; return "Blocked"; },
    app_texts: () => texts("en"), choose_language: ({ code }) => texts(code),
    // An empty library with its folder; a test gives another and tells "library-changed"
    songs: { revision: 1, rows: [] }, sources: [{ id: "local", label: "Songs", path: "/songs", enabled: true, available: true }], marks: [], song_numbers: { plays: {}, ratings: {} },
    query_songs: { revision: 1, order: [], total: 0, filters: {
      ratings: [], ratingTotal: 0, languages: [], languageTotal: 0, genres: [], genreTotal: 0, decades: [], decadeTotal: 0, tags: [], tagTotal: 0, sources: [], sourceTotal: 0,
    } },
    creator_document: { language: null, unfinished: false }, save_creator_document: null,
    app_info: { development: ${development}, can_update: ${updater}, version: "0.1.0-macos.2", languages: [], language_chosen: true, restored: false, memory_gb: 32, check: null,
      settings: { lightTheme: true, tooltips: true, columns: [], showBroken: true, showBlacklisted: true, noteBarStyle: "Black", gridLines: true, reduceEffects: true } },
  });
</script>
<script type="module">${code.replaceAll("</script", "<\\/script")}</script>
<script type="module">document.fonts.load('600 16px "Inter Variable"').then(() => setTimeout(() => (window.ready = true), 300));</script></body></html>`;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export const openApp = (chromium: string, pictures?: string, updater = false, development = false): Promise<OpenPage> => openHtml(chromium, bundled(pictures, updater, development));
