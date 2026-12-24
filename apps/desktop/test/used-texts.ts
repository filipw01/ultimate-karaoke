import { globSync, readFileSync } from "node:fs";

const root = new URL("../../../", import.meta.url).pathname;
const sources = [
  "apps/desktop/src/**/*.{ts,tsx}",
  "apps/desktop/src-tauri/src/**/*.rs",
  "crates/*/src/**/*.rs",
  "crates/uk-songbook/pages/**/*.{html,js}",
  "packages/{editor,game-view,sofa,creator-panels}/{src,demo}/**/*.{ts,tsx}",
];

/** Read production sources only. A key mentioned by its own test does not count. */
export function usedTexts() {
  const keys = new Set<string>();
  for (const path of globSync(sources, { cwd: root })) {
    if (/\/(check(-[^/]+)?|bindings)\.ts$/.test(path)) continue;
    const source = readFileSync(root + path, "utf8").split("#[cfg(test)]\nmod tests")[0]!;
    for (const [, key] of source.matchAll(/["']([\w.]+)["']/g)) {
      keys.add(key!);
      if (path.endsWith("room.rs")) keys.add("sofa." + key);
    }
  }
  // The interface builds these keys from typed protocol values.
  const groups = {
    "difficulty.": "Easy Medium Hard",
    "engine.state_": "Busy Failed Ready Starting Stopped Stopping",
    "step.": "align download lyrics notes pitch separate tempo write",
    "fix.reason_": "alignment download missing names no_lyrics no_subtitles no_words not_saved other",
    "sofa.make_why_": "bot private age country live removed offline no_words no_artist lyrics_service tools disk folder folder_off engine",
    "import.kind_": "done draft failed unfinished unreadable",
    "import.skipped_": "already_here failed not_found unreadable",
  };
  for (const [prefix, values] of Object.entries(groups)) {
    for (const value of values.split(" ")) keys.add(prefix + value);
  }
  return keys;
}
