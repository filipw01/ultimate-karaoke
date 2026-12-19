/** The windows of `@uk/creator-panels`, and what they need from the app. */

import { type CreatorHost, LyricsVersions, type Page, SongFormat, StartSong, Storage, UsdbAccount, YouTubeResults, writeEmpty } from "@uk/creator-panels";
import type { EngineClient, YouTubeVideo } from "@uk/engine-client";
import { Show, createSignal } from "solid-js";
import { attempt, say, tip } from "../app-state";
import { commands } from "../bindings";
import { videoPreview } from "../game/video-preview";
import { usdb } from "../party/state";
import { language, t } from "../texts";
import { ensureEngine, reasonFor } from "./engine";
import { Declined, withOffer } from "./fetching";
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
export { setStartOpen };

export const [storageOpen, setStorageOpen] = createSignal(false);

/** What is open over the window. */
export function CreatorWindows() {
  const places = () => folders().map(({ path, label }) => ({ path: path!, label }));
  return (
    <>
      <Show when={startOpen()}>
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
export const Videos = (props: { videos: readonly YouTubeVideo[]; choose: (video: YouTubeVideo) => void }) => (
  <YouTubeResults page={page} host={host} videos={props.videos} choose={(video) => props.choose(video)} />
);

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

/** In the settings. They ask the engine, which is started for that: only once somebody opens them. */
export function CreatorSettings() {
  const [isOpen, setOpen] = createSignal(false);
  const ofApp = () => {
    const username = usdb()?.hasLogin && usdb()!.username;
    return username ? { username, use: () => commands.giveEngineUsdbLogin() } : undefined;
  };
  return (
    <details class="card creator-settings" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary title={tip(t("party.creator_settings_tip"))}>{t("party.creator_settings")}</summary>
      <Show when={isOpen()}>
        <span class="label">{t("create.format")}</span>
        <SongFormat page={page} host={host} />
        <span class="label">{t("create.usdb")}</span>
        <UsdbAccount page={page} host={host} ofApp={ofApp()} />
        <div>
          <button type="button" class="button" data-do="storage" onClick={() => setStorageOpen(true)}>{t("create.storage")}</button>
        </div>
      </Show>
    </details>
  );
}
