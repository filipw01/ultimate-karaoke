/** The windows of `@uk/creator-panels`, and what they need from the app. */

import { type CreatorHost, LyricsVersions, type Page, StartSong, Storage, YouTubeResults, YouTubeWaiting, writeEmpty } from "@uk/creator-panels";
import type { EngineClient, YouTubeVideo } from "@uk/engine-client";
import { Show, createSignal } from "solid-js";
import { attempt, say } from "../app-state";
import { commands } from "../bindings";
import { videoPreview } from "../game/video-preview";
import { language, t } from "../texts";
import { ensureEngine, reasonFor } from "./engine";
import { Declined, withOffer } from "./fetching";
import { askForFolder, asksFolder } from "../panels/first-folder";
import { editing, folders, lookAtQueue, openSession, rememberLanguage, remove, startLanguage } from "./state";

const page: Page = {
  t,
  get language() {
    return language();
  },
};

const host: CreatorHost = {
  async ask(call) {
    const engine = await ensureEngine();
    if (!engine) throw new Error(t("creator.engine_gone"));
    return withOffer(engine, call as (engine: EngineClient) => ReturnType<typeof call>);
  },
  reason: (error) => (error instanceof Declined ? null : reasonFor(error)),
  videoPreview,
  openLink: (url) => void attempt(commands.openLink(url)),
  openFolder: (path) => void attempt(commands.openFolder(path)),
};

// --- A song from own files ---

const [startOpen, setStartOpen] = createSignal(false);
/** Its song needs a place, so without a folder that is asked first. */
export const startOwnFiles = () => {
  askForFolder();
  setStartOpen(true);
};

export const [storageOpen, setStorageOpen] = createSignal(false);

/** What is open over the window. */
export function CreatorWindows() {
  const places = () => folders().map(({ path, label }) => ({ path: path!, label }));
  return (
    <>
      <Show when={startOpen() && !asksFolder()}>
        <StartSong
          page={page}
          host={host}
          language={startLanguage()}
          folders={places()}
          folder={places()[0]?.path}
          opened={(session, names) => {
            setStartOpen(false);
            openSession(session, names);
          }}
          queued={(_, language) => {
            setStartOpen(false);
            void rememberLanguage(language);
            void lookAtQueue();
          }}
          close={() => setStartOpen(false)}
        />
      </Show>
      <Show when={storageOpen()}>
        <Storage page={page} host={host} open={editing()?.session} deleted={() => void lookAtQueue()} close={() => setStorageOpen(false)} />
      </Show>
    </>
  );
}

// --- Parts of the app's own windows ---

/** Each can be seen and heard before it is taken. */
export const Videos = (props: { videos: readonly YouTubeVideo[]; isTaken: (video: YouTubeVideo) => boolean; choose: (video: YouTubeVideo) => void }) => (
  <YouTubeResults
    page={page} host={host} videos={props.videos} action={t("add.take")} taken={{ is: (video) => props.isTaken(video), label: t("add.taken") }}
    choose={(video) => props.choose(video)}
  />
);
export { YouTubeWaiting };

/** The engine's answer. null: somebody said no to the download it needs, so there is nothing to tell. */
export async function search(words: string): Promise<{ videos: readonly YouTubeVideo[] } | { problem: string } | null> {
  try {
    return { videos: (await host.ask((engine) => engine.searchYouTube(words))).results };
  } catch (error) {
    const problem = host.reason(error);
    return problem === null ? null : { problem };
  }
}

type LyricsProps = Pick<Parameters<typeof LyricsVersions>[0], "session" | "artist" | "title" | "match" | "use" | "close">;
export const Lyrics = (props: LyricsProps) => <LyricsVersions page={page} host={host} note={t("fix.lyrics_note")} {...props} />;

/** A song whose words nobody finds: its notes are written by hand. False: it did not work, which is told. */
export async function writeByHand(session: string, song: Parameters<typeof writeEmpty>[2]): Promise<boolean> {
  try {
    await writeEmpty(host.ask, session, song);
  } catch (error) {
    const reason = host.reason(error);
    if (reason) say("Warning", reason);
    return false;
  }
  openSession(session, song);
  // It failed there, and nothing waits for it any more. The song and its notes stay
  await remove([session]);
  return true;
}
