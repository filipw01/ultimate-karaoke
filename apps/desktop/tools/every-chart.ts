// The client of every-chart.sh: opens each chart as the editor does, moves the first note up by one and saves.
import { readdirSync } from "node:fs";
import { join, relative } from "node:path";
import { type EditorFile, openChart, saveRequest } from "../../../packages/editor-model/src/index.ts";
import { createEngineClient } from "@uk/engine-client";

const [address, library] = process.argv.slice(2) as [string, string];
const engine = createEngineClient({ baseUrl: `${address}/api`, log: { ...console, log() {}, error() {}, warn() {}, info() {}, debug() {} } });
const sleep = (ms: number) => new Promise((next) => setTimeout(next, ms));

for (let tries = 0; ; tries++) {
  try {
    if ((await fetch(`${address}/api/health`)).ok) break;
  } catch {}
  if (tries > 240) throw new Error("The engine does not answer");
  await sleep(500);
}

const charts = readdirSync(library, { recursive: true, withFileTypes: true })
  .filter((file) => file.isFile() && file.name.toLowerCase().endsWith(".txt"))
  .map((file) => relative(library, join(file.parentPath, file.name)));
const problems: string[] = [];
let saved = 0;
for (const chart of charts) {
  try {
    const { session_id: session } = await engine.openLibraryChart(library, chart);
    const request = saveRequest(openChart((await engine.getEditorData(session)) as unknown as EditorFile));
    const first = request.notes.find((note) => note.type !== "break");
    if (!first || first.type === "break") throw new Error("no notes");
    first.pitch += 1;
    await engine.saveEditorState(session, request.notes as never, request.bpm, request.gapMs, request.extraHeaders, request.cleanupSegments);
    let output = await engine.getSongOutput(session);
    for (let tries = 0; output.saving && tries < 100; tries++) {
      await sleep(50);
      output = await engine.getSongOutput(session);
    }
    if (output.error) throw new Error(output.error);
    saved++;
  } catch (error) {
    problems.push(`${chart}: ${(error as Error).message.slice(0, 200)}`);
  }
}
console.log(`${saved} of ${charts.length} charts saved`);
for (const problem of problems) console.log(`  ${problem}`);
