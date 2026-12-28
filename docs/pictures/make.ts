/**
 * The README's pictures, from the app's own page and its own drawing code: node docs/pictures/make.ts
 * Needs the setup (tools/setup.sh) and a Chromium: one that Playwright has left, or its path in CHROMIUM. Every song,
 * singer, cover and address in them is invented; keep it so. Names after the command make only those (start songs workshop
 * next singing eight); OUT=<folder> puts them there, to compare before they replace the ones here.
 */
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { type OpenPage, findChromium, openHtml } from "../../packages/sofa/test/browser/chromium.ts";
import { openApp } from "../../apps/desktop/test/browser/app-page.ts";

const root = resolve(import.meta.dirname, "../..");
const chromium = findChromium();
if (!chromium) throw new Error("There is no Chromium: give its path in CHROMIUM");
/** Covers for the next song's screen: two colours and a drawing, 100 units wide, by the song's id. */
const COVERS = Object.fromEntries(([
  ["s2", "#7a2a12", "#f7a63c", '<circle cx="50" cy="56" r="24" fill="#ffe0a3"/><path d="M0 62h100M0 71h100M0 80h100" stroke="#7a2a12" stroke-width="5"/>'],
] as const).map(([id, dark, light, drawing]) => [id, `data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="600" height="600"><linearGradient id="g" x2="1" y2="1"><stop stop-color="${light}"/><stop offset="1" stop-color="${dark}"/></linearGradient><rect width="100" height="100" fill="url(#g)"/>${drawing}</svg>`)}`]));
/** In the page: the app asks its Rust side for a cover by an address of its own; here that picture is one of those above. */
const COVER_HOOK = `(() => {
  const covers = ${JSON.stringify(COVERS)}, asked = new WeakMap(), { setAttribute, getAttribute } = Element.prototype;
  const src = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, "src");
  const given = (image, address) => {
    const cover = String(address).includes("/cover/") && covers[String(address).split("/").pop()];
    if (cover) asked.set(image, address);
    return cover || address;
  };
  Element.prototype.setAttribute = function (name, value) { setAttribute.call(this, name, this.tagName === "IMG" && name === "src" ? given(this, value) : value); };
  Element.prototype.getAttribute = function (name) { return name === "src" && asked.has(this) ? asked.get(this) : getAttribute.call(this, name); };
  Object.defineProperty(HTMLImageElement.prototype, "src", { get: src.get, set(value) { src.set.call(this, given(this, value)); } });
})(); 0`;
const save = async (page: OpenPage, name: string) => writeFileSync(join(process.env["OUT"] ?? import.meta.dirname, `${name}.png`), await page.picture());
const only = process.argv.slice(2);
const wanted = (name: string) => !only.length || only.includes(name);

const SINGERS = ["Ania", "Tomek", "Ola", "Kuba"];
const SONGS = [
  ["Two Umbrellas", "Mara Quill & Joe Tandy", 2019, true], ["Harbour Lights Again", "Stary Port", 1988, false], ["Copper Sky", "Glass Orchard", 2004, false],
  ["Zielone światło", "Poranny Autobus", 2021, false], ["Red Balcony", "Saint Avenue", 1996, false], ["Paper Moon Motel", "The Late Trams", 1979, true],
  ["Kołysanka z trzeciego piętra", "Kwartet Żółć", 2011, false], ["Seven Bicycles", "Nora Fields", 1967, false], ["Winter Radio", "Glass Orchard", 2008, false],
  ["Ostatni tramwaj", "Poranny Autobus", 2023, false], ["Lemon Street", "The Late Trams", 1983, false], ["Say It Slowly", "Mara Quill", 2016, false],
] as const;
const song = (i: number) => ({ id: `s${i}`, title: SONGS[i]![0], artist: SONGS[i]![1], isDuet: SONGS[i]![3], voiceNames: [null, null], unavailable: null });
const entry = (i: number, names: string[]) => ({ id: i + 1, song: song(i), guest: null, who: { players: [] }, singers: [], named: names.map((name) => ({ who: { name }, voice: null })) });
const party = (revision: number, change: object) => ({
  revision, players: ["blue", "red", "green", "yellow"].map((color, i) => ({ id: i + 1, color, active: true, mark: "plain", difficulty: "Medium" })), newSongsFor: [], queue: [], requests: [], evening: SINGERS,
  floor: { mics: [], lanes: [], mayStart: false }, leftOver: true, stage: { state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false }, ...change,
});
const mics = ["Blue", "Red", "Blue, taped", "Red, taped"].map((label, i) => ({ mic: i + 1, label, usable: true, speaking: i === 1, holder: null }));

/** Looks like a code to scan and is none: no address is in it. */
const corner = (x: number, y: number) => {
  const [a, b] = [Math.max(Math.abs(x - 3), Math.abs(y - 3)), x <= 7 && y <= 7];
  return b ? a <= 1 || a === 3 : undefined;
};
const code = Array.from({ length: 33 }, (_, y) => Array.from({ length: 33 }, (_, x) => corner(x, y) ?? corner(32 - x, y) ?? corner(x, 32 - y) ?? (x * 31 + y * 17 + x * y * 7) % 11 < 5));

const STEPS = ["download", "separate", "lyrics", "tempo", "pitch", "align", "notes", "write"];
const job = (i: number, state: string, at: number, more: object = {}) => ({
  id: `j${i}`, filename: `${SONGS[i]![0]}.mp3`, added: i, state, artist: SONGS[i]![1], title: SONGS[i]![0], alignment: null, song_path: null, library_chart: null, autosave_error: null, lyrics_match: null,
  steps: STEPS.map((step, n) => ({ step, state: n < at ? "done" : n > at ? "waiting" : state === "failed" ? "failed" : "running", settings: {}, seconds: n < at ? 20 : null, log: [], reused: false })),
  progress: state === "lyrics" ? { step: STEPS[at], percent: 60 } : null, ...more,
});

if (["start", "songs", "workshop", "next"].some(wanted)) {
  const page = await openApp(chromium);
  await page.js(COVER_HOOK);
  const tell = (event: string, payload: unknown) => page.js(`tell(${JSON.stringify(event)}, ${JSON.stringify(payload)}); new Promise(done => setTimeout(done, 200))`);
  const go = async (place: string) => (await page.click(`.places [data-view="${place}"]`), await page.js("new Promise(done => setTimeout(done, 700))"));
  const rows = SONGS.map(([title, artist, year, isDuet], i) => ({
    id: `s${i}`, sourceId: "home", title, artist, year, language: /[ąćęłńóśźż]|Ostatni/.test(title) ? "Polish" : "English", genre: ["Pop", "Rock", "Disco"][i % 3], tags: null, edition: null, creator: null,
    bpm: 240, stars: null, isDuet, isDraft: false, hasAudio: true, hasVideo: true, hasYoutube: false, chart: `${i}.txt`,
  }));
  const count = rows.length;
  const answers = {
    songs: { revision: 2, rows }, sources: [{ id: "home", label: "karaoke songs", path: "/songs", enabled: true, available: true }],
    marks: [0, 3, 7].map((i) => ({ songId: `s${i}`, favourite: true, broken: false, blacklisted: false, note: "" })),
    song_numbers: { plays: Object.fromEntries(rows.map(({ id }, i) => [id, (i * 5 + 3) % 12])), ratings: Object.fromEntries(rows.map(({ id }, i) => [id, { count: 3 + (i % 5), liked: 3.4 + ((i * 7) % 16) / 10, accuracy: 4 }])) },
    query_songs: { revision: 2, order: rows.map((_, i) => i), total: count, filters: {
      ratings: [{ value: "Favourites", count: 3 }, { value: "Duets", count: 2 }], ratingTotal: count, languages: [{ value: "English", count: 9 }, { value: "Polish", count: 3 }], languageTotal: count, genres: [{ value: "Pop", count: 4 }],
      genreTotal: count, decades: [], decadeTotal: count, tags: [], tagTotal: count, sources: [{ value: "home", count }], sourceTotal: count,
    } },
  };
  const queue = { items: [job(3, "lyrics", 4), job(4, "failed", 2, { error: "No matching lyrics", reason: null }), job(1, "waiting", 0), job(6, "waiting", 0), job(0, "ready", 8)], paused: false };
  await page.size(1600, 900);
  await page.js(`Object.assign(answers, ${JSON.stringify(answers)}); for (const command of ["set_engine_in_use"]) answers[command] = null;
    window.fetch = async (address, init = {}) => {
      const path = new URL(address).pathname.replace("/api", "");
      const answer = path === "/processing-queue" ? ${JSON.stringify(queue)}
        : path === "/setup/status" ? { ffmpeg: true, demucs: true, whisperx: true, wav2vec2: true, aligner: true, pitch: true, notes: true }
        : path === "/setup/downloads" ? { downloads: [] } : { queued: [], refused: [] };
      return new Response(JSON.stringify(answer), { headers: { "content-type": "application/json" } });
    }; 0`);
  await tell("library-changed", 2);
  await tell("music-changed", { isEnabled: true, song: song(7) });
  await tell("songbook-changed", { status: { isRunning: true }, urls: [], qr: code, url: "http://192.168.1.20:4747" });
  await tell("party-changed", party(1, { floor: { mics, lanes: [], mayStart: false } }));
  if (wanted("start")) await save(page, "start");
  await tell("party-changed", party(2, { queue: [entry(0, ["Ania", "Tomek"]), entry(9, ["Ola"]), entry(5, ["Kuba", "Ania"]), entry(2, ["Tomek"])] }));
  await go("songs");
  if (wanted("songs")) await save(page, "songs");
  await tell("engine-changed", { state: "Ready", pid: 1, port: 1, version: "1", attached: false, byHand: false, canSwitchPriority: true, memoryMb: 4100, makesRoom: false, error: null });
  await go("workshop");
  await page.js("new Promise(done => setTimeout(done, 1500))");
  if (wanted("workshop")) await save(page, "workshop");
  // Between songs: three are next, one with their phone, and one of them was heard already
  const take = (name: string, mic: number, more: object = {}) => ({ who: { name }, voice: null, voiceName: null, mic, from: null, keeps: false, heard: false, ...more });
  const five = party(3, {}).players.concat({ id: 5, color: "purple", active: true, mark: "plain", difficulty: "Medium" });
  await tell("party-changed", party(3, {
    players: five,
    queue: [entry(2, ["Ania", "Tomek", "Ola"]), entry(9, ["Kuba"]), entry(6, ["Ania", "Kuba"]), entry(7, ["Tomek"]), entry(4, ["Ola"])],
    floor: { mics: [...mics, { mic: 5, label: "", usable: true, speaking: false, holder: { name: "Ola" }, phone: true }], lanes: [take("Ania", 1, { keeps: true, heard: true }), take("Tomek", 2), take("Ola", 5, { keeps: true })], mayStart: false },
  }));
  await go("sing");
  if (wanted("next")) await save(page, "next");
  await page.close();
}

/** The demo has four made-up singers. These are eight, in the colours of the app's microphones. */
const EIGHT = ["Ania", "Michał", "Ola", "Kuba", "Tomek", "Zosia", "Jan", "Ewa"].map((name, i) => {
  const color = ["blue", "red", "green", "yellow", "purple", "orange", "teal", "white"][i]!;
  return { name, micName: color, color, mark: "plain" };
});
const eightInDemo = (code: string) => code
  .replace(/drawing: \[[\s\S]*?\n  \],/, () => `drawing: ${JSON.stringify(EIGHT)},`)
  .replace("[140, 220, 90, 340]", "[140, 220, 90, 340, 160, 200, 110, 260]")
  // So that the eight do not fall off one after the other: each misses a little
  .replace("luck >= 11 - player", "luck >= [10, 8, 9, 7, 9, 8, 10, 8][player - 1]");

for (const [name, singers] of [["singing", 2], ["eight", 8]] as const) if (wanted(name)) {
  // Two lines over 60 beats, for eight as a duet with words of its own for each voice; the demo sings them
  const line = (at: number, words: [string, number, number, string?][]) => {
    let beat = at;
    return words.map(([text, length, pitch, kind = ":"]) => { const row = `${kind} ${beat} ${length} ${pitch} ${text}`; beat += length + 1; return row; });
  };
  const first = [...line(0, [["Two ", 3, 0], ["um", 2, 4], ["brel", 4, 7, "*"], ["las ", 3, 5], ["in ", 2, 4], ["the ", 2, 2], ["rain", 6, 0]]), "- 30",
    ...line(32, [["and ", 2, 2], ["no", 2, 4], ["bo", 2, 5], ["dy ", 3, 4], ["else ", 3, 7, "*"], ["a", 2, 5], ["round", 6, 4]])];
  const second = [
    ...line(0, [["one ", 3, 5], ["for ", 2, 4], ["me ", 4, 2], ["and ", 3, 4], ["one ", 2, 5], ["for ", 2, 4], ["you", 6, 2]]), "- 30",
    ...line(32, [["walk", 2, 4], ["ing ", 2, 5], ["home ", 2, 7], ["the ", 3, 5], ["long ", 3, 4, "*"], ["way ", 2, 2], ["round", 6, 0]]),
  ];
  const chart = ["#TITLE:Two Umbrellas", "#ARTIST:Mara Quill & Joe Tandy", "#MP3:a.mp3", "#BPM:300", "#GAP:1000",
    ...(singers > 4 ? ["#P1:Mara", "#P2:Joe", "P1", ...first, "P2", ...second] : first), "E", ""].join("\n");
  execFileSync(process.execPath, [join(root, "packages/game-view/demo/build.ts")], { stdio: "ignore" });
  const html = readFileSync(join(root, "packages/game-view/local/demo.html"), "utf8")
    .replace("FIXTURES = {", () => `ready = true; FIXTURES = {"mine": ${JSON.stringify(chart)}, `)
    // The names the demo has of its own are in its modules
    .replace(/data:text\/javascript;base64,([\w+/=]+)/g, (_, code: string) =>
      `data:text/javascript;base64,${Buffer.from((singers > 4 ? eightInDemo : String)(Buffer.from(code, "base64").toString()).replaceAll("The Test Cats", "Mara Quill & Joe Tandy").replaceAll("Houdini", "Copper Sky").replaceAll("Dua Lipa", "Glass Orchard")).toString("base64")}`);
  const page = await openHtml(chromium, html);
  await page.size(1600, 900);
  await page.js(`new Promise(done => setTimeout(done, 800))`);
  await page.js(`document.body.classList.add("full"); demo.load("mine", ${singers}, "drawing"); demo.core.go("Countdown"); new Promise(done => setTimeout(done, 9300))`);
  await save(page, name);
  await page.close();
}
