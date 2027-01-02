import assert from "node:assert/strict";
import { test } from "node:test";
import type { EngineDownload, ProcessingStep, QueueItem } from "@uk/engine-client";
import type { SongRow } from "../src/bindings.ts";
import {
  STEPS, countSteps, doubtsIn, helpsFor, indexSongs, isEmpty, isShown, isUsed, jobOf, lacksText, linksIn, matches, nameOf, pendingRow, reasonOf, seconds, songOf,
  sortJobs, withSetting, withWhisper,
} from "../src/creator/jobs.ts";
import { type ImportProject, isChosenFirst, isNotInLibrary, kindOf, needsFolder } from "../src/creator/import-projects-list.ts";
import { isSongLanguage, languageOptions } from "../src/creator/languages.ts";

type Change = Partial<Omit<QueueItem, "steps">> & { failed?: ProcessingStep; running?: ProcessingStep };

function item({ failed, running, ...change }: Change = {}): QueueItem {
  const steps = STEPS.map((step) => ({
    step, settings: {}, reused: false, seconds: null, error: null, state: step === failed ? "failed" : step === running ? "running" : "waiting",
  })) as QueueItem["steps"];
  return {
    id: "a1", filename: "Some Song.mp3", added: 1, state: "waiting", steps, artist: "Artist", title: "Song", alignment: null, progress: null,
    song_path: null, autosave_error: null, library_chart: null, lyrics_match: null, tags: [], draft: false, ...change,
  };
}

const part = (id: string): EngineDownload =>
  ({ id, name: id, used_for: "", source: "", bytes: 1e6, licence: "MIT", non_commercial: false, in_setup: false, installed: false });

const song = (change: Partial<SongRow>): SongRow => ({ ...pendingRow(jobOf(item(), true)), id: "src::x", creatorSession: null, ...change });

test("the engine's states become four", () => {
  const state = (change: Change, live = true) => jobOf(item(change), live).state;
  assert.equal(state({}), "queued");
  for (const s of ["downloading", "separating", "lyrics", "generating"] as const) assert.equal(state({ state: s }), "running");
  assert.equal(state({ state: "ready" }), "done");
  assert.equal(state({ state: "failed" }), "attention");
  // Without an engine nothing is worked on, but what is over is over
  assert.equal(state({ state: "generating" }, false), "queued");
  assert.equal(state({ state: "failed" }, false), "attention");
});

test("the step and its percentage", () => {
  const step = (change: Change) => [jobOf(item(change), true).step, jobOf(item(change), true).percent];
  assert.deepEqual(step({ state: "generating", progress: { step: "pitch", percent: 40 } }), ["pitch", 40]);
  assert.deepEqual(step({ state: "generating", progress: { step: "align", percent: null } }), ["align", undefined]);
  assert.deepEqual(step({ state: "generating", running: "notes" }), ["notes", undefined]);
  assert.deepEqual(step({ state: "separating" }), ["separate", undefined]);
  assert.deepEqual(step({}), [undefined, undefined]);
});

test("a song that needs a download waits for it, or for a yes", () => {
  const asks = { ...item({ state: "failed", failed: "separate", error: "To go on, …" }), downloads: [part("roformer")] };
  const [unasked, coming] = [jobOf(asks, true), jobOf(asks, true, undefined, true)];
  assert.deepEqual([unasked.state, unasked.reason, unasked.step], ["attention", "missing", "separate"]);
  assert.deepEqual([coming.state, coming.reason], ["queued", "missing"]);
  // Another choice for the step may do without it
  assert.deepEqual(helpsFor(unasked), ["separate"]);
  // Another failure is not cured by a download
  assert.equal(jobOf(item({ state: "failed", failed: "separate" }), true, undefined, true).state, "attention");
});

test("only what the song uses is downloaded for it", () => {
  const setup = ["demucs", "whisper-medium", "words-en", "aligner", "fcpe", "game"].map((id) => ({ ...part(id), in_setup: true }));
  const used = (settings: Parameters<typeof isUsed>[1], language = "en") =>
    [...setup, part("roformer")].filter((p) => isUsed(p, settings, [language])).map((p) => p.id);
  assert.deepEqual(used({}), ["demucs", "aligner", "fcpe", "game", "roformer"]);
  assert.deepEqual(used({ separate: { engine: "roformer" }, notes: { engine: "fcpe" }, pitch: { engine: "pyin" } }), ["aligner", "roformer"]);
  const whisper = withWhisper({ lyrics: { source: "whisper" } }, undefined) as Parameters<typeof isUsed>[1];
  assert.deepEqual(used(whisper), ["demucs", "whisper-medium", "aligner", "fcpe", "game", "roformer"]);
  assert.deepEqual(used({ align: { engine: "legacy" } }), ["demucs", "whisper-medium", "words-en", "fcpe", "game", "roformer"]);
  assert.deepEqual(used({ align: { engine: "legacy" } }, "pl"), ["demucs", "whisper-medium", "fcpe", "game", "roformer"]);
});

test("a draft needs a look while it is one", () => {
  const found = { artist: "Queen", title: "Innuendo (Live)", album: "", duration: null, id: null };
  const lyrics_match = { asked: { artist: "Queen", title: "Innuendo" }, found, same_artist: true, same_title: false };
  const draft = item({ state: "ready", draft: true, lyrics_match });
  assert.deepEqual(doubtsIn(draft), [{ kind: "lyrics", artist: "Queen", title: "Innuendo (Live)" }]);
  assert.deepEqual(helpsFor(jobOf(draft, true)), ["lyrics"]);
  assert.equal(isShown(jobOf(draft, true), "look"), true);
  assert.deepEqual(doubtsIn(item({ state: "ready", draft: true })), []);
  // Somebody said it is done
  assert.deepEqual(doubtsIn(item({ state: "ready", lyrics_match })), []);
});

test("a chart that could not be written needs attention", () => {
  const job = jobOf(item({ state: "ready", autosave_error: "The disk is full" }), true);
  assert.deepEqual([job.state, job.step, job.reason], ["attention", "write", "not_saved"]);
});

test("every failure has its reason and what helps", () => {
  assert.equal(reasonOf("lyrics", "Artist and title are needed to find lyrics. Enter them."), "names");
  assert.equal(reasonOf("lyrics", "No matching lyrics on LRCLIB"), "no_lyrics");
  assert.equal(reasonOf("lyrics", "Whisper heard no words in the vocals"), "no_words");
  assert.equal(reasonOf("lyrics", "This video has no subtitles"), "no_subtitles");
  assert.equal(reasonOf("download", "HTTP Error 403"), "download");
  assert.equal(reasonOf("align", "whatever"), "alignment");
  assert.equal(reasonOf("tempo", "whatever"), "other");
  assert.equal(reasonOf(undefined, ""), "other");
  const helps = (failed: ProcessingStep) => helpsFor(jobOf(item({ state: "failed", failed, error: "?" }), true));
  assert.deepEqual(helps("align"), ["lyrics", "align", "separate"]);
  // Nothing is known: at least that step's own settings
  assert.deepEqual(helps("separate"), ["separate"]);
  assert.deepEqual(helps("write"), []);
});

test("a song is found by the chart it became, the chart it is made from, or its session", () => {
  const songs = [
    song({ id: "1", chart: "C:\\Songs\\A - B\\A - B.txt" }),
    song({ id: "2", chart: "/songs/C/C.txt", creatorSession: "s2" }),
  ];
  const index = indexSongs(songs);
  const find = (change: Change) => songOf(item(change), index)?.id;
  assert.equal(find({ song_path: "C:/Songs/A - B/A - B.txt" }), "1");
  assert.equal(find({ id: "s2" }), "2");
  assert.equal(find({ library_chart: "/songs/C/C.txt" }), "2");
  assert.equal(find({ filename: "C.txt" }), undefined);
});

test("the one at work is first, then in the order of the queue", () => {
  const jobs = [
    jobOf(item({ id: "late", added: 1, queued: 9 }), true),
    jobOf(item({ id: "early", added: 2 }), true),
    jobOf(item({ id: "now", added: 5, state: "generating" }), true),
  ];
  assert.deepEqual(sortJobs(jobs).map((job) => job.item.id), ["now", "early", "late"]);
});

test("the filters", () => {
  const [queued, failed, ready] = [jobOf(item(), true), jobOf(item({ state: "failed" }), true), jobOf(item({ state: "ready" }), true)] as const;
  const shown = (filter: Parameters<typeof isShown>[1]) => [queued, failed, ready].map((job) => isShown(job!, filter));
  assert.deepEqual(shown("all"), [true, true, true]);
  assert.deepEqual(shown("queue"), [true, false, false]);
  assert.deepEqual(shown("attention"), [false, true, false]);
  assert.deepEqual(shown("drafts"), [false, false, false]);
});

test("songs without a folder are found by their words", () => {
  const job = jobOf(item({ artist: "Beyoncé", title: "Déjà Vu" }), true);
  assert.ok(matches(job, "") && matches(job, "deja beyonce") && !matches(job, "deja xyz"));
  assert.equal(nameOf({ artist: null, title: null, filename: "01. Some.Song.mp3" }), "01. Some.Song");
});

test("settings are changed one by one", () => {
  const engine = withSetting({}, "align", "engine", "legacy");
  assert.deepEqual(engine, { align: { engine: "legacy" } });
  const both = withSetting(engine, "lyrics", "source", "text");
  assert.ok(lacksText(both) && !lacksText(engine));
  assert.ok(!lacksText(withSetting(both, "lyrics", "text", "la la")));
  assert.deepEqual(withSetting(both, "align", "engine", undefined), { lyrics: { source: "text" } });
  assert.ok(isEmpty({}) && isEmpty({ align: {} }) && !isEmpty(engine));
});

test("what runs again is counted over the songs", () => {
  assert.deepEqual(countSteps([["write", "align", "notes"], ["notes", "write"]]), [["align", 1], ["notes", 2], ["write", 2]]);
});

test("YouTube links are found in what is pasted", () => {
  const link = (id: string) => `https://www.youtube.com/watch?v=${id}`;
  assert.deepEqual(linksIn("https://youtu.be/dQw4w9WgXcQ?t=3\nhttps://www.youtube.com/watch?list=PL1&v=abcdefghijk"), [link("dQw4w9WgXcQ"), link("abcdefghijk")]);
  assert.deepEqual(linksIn("see youtube.com/shorts/abcdefghij_ and music.youtube.com/watch?v=abcdefghij_"), [link("abcdefghij_")]);
  for (const none of ["abcdefghijk", "https://vimeo.com/123", "youtu.be/short", "https://youtu.be/dQw4w9WgXcQtoolong"]) assert.deepEqual(linksIn(none), []);
});

test("durations", () => {
  assert.deepEqual([0.25, 12.4, 83].map(seconds), ["0.3 s", "12 s", "1:23 min"]);
});

test("languages have names in every language of the app", () => {
  for (const code of ["en", "pl"]) {
    const options = languageOptions(code);
    assert.ok(options.length > 90 && options.every((o) => o.label && o.label !== o.value), code);
  }
  const first = (code: string) => languageOptions(code).slice(0, 3).map((o) => o.label);
  assert.deepEqual([first("pl"), first("en")], [["Polski", "Angielski", "Afrikaans"], ["English", "Afrikaans", "Albanian"]], "the app's own, English, then the others");
  assert.equal(languageOptions("en").find((o) => o.value === "jw")?.label, "Javanese");
  assert.ok(isSongLanguage("pl") && !isSongLanguage("xx"));
});

test("Whisper's other settings go along when it is named again", () => {
  const own = { lyrics: { source: "whisper", model: "large-v3", passage_seconds: 12, language: "pl" } };
  assert.deepEqual(withWhisper({ lyrics: { source: "whisper", passage_seconds: 8 } }, own), { lyrics: { model: "large-v3", source: "whisper", passage_seconds: 8, word_times: false } });
  // Another source has no use for them, and without a source nothing starts over
  assert.deepEqual(withWhisper({ lyrics: { source: "chart" } }, own), { lyrics: { source: "chart" } });
  assert.deepEqual(withWhisper({ lyrics: { passage_seconds: 8 } }, own), { lyrics: { passage_seconds: 8 } });
  assert.deepEqual(withWhisper({ lyrics: { source: "whisper" } }, undefined), { lyrics: { source: "whisper", word_times: false } });
  // The alignment by Whisper's word times needs them
  const byWords = { align: { engine: "legacy" } } as const;
  assert.deepEqual(withWhisper({ lyrics: { source: "whisper" }, ...byWords }, undefined), { lyrics: { source: "whisper" }, ...byWords });
  assert.deepEqual(withWhisper({ lyrics: { source: "whisper" } }, byWords), { lyrics: { source: "whisper" } });
});

test("imported projects: charts are chosen, work is not started unasked", () => {
  const project = (change: Partial<ImportProject>): ImportProject => ({
    id: "x", artist: "A", title: "T", state: "generated", bytes: 1, draft: false, song_folder: "/songs/x", song_folder_exists: true,
    missing: [], already_here: false, ...change,
  });
  assert.deepEqual([project({}), project({ draft: true }), project({ state: "queued" }), project({ state: "failed" })].map(kindOf), ["done", "draft", "unfinished", "failed"]);
  assert.equal(isChosenFirst(project({})), true);
  for (const change of [{ state: "unfinished" }, { already_here: true }, { missing: ["vocal_audio"] }, { song_folder_exists: false }] as const) {
    assert.equal(isChosenFirst(project(change)), false, JSON.stringify(change));
  }
  // Never saved: somewhere to save it is needed. A folder that is gone is made again where it was
  const [never, gone] = [project({ song_folder: null, song_folder_exists: null }), project({ song_folder_exists: false })];
  assert.deepEqual([never, gone, project({})].map(needsFolder), [true, false, false]);
  assert.deepEqual([never, gone, project({})].map(isNotInLibrary), [true, true, false]);
});
