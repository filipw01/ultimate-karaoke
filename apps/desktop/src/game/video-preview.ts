/** A YouTube video in the editor's window with the song's files: the host's preview player plays it, and it is seen below the page. */
import type { VideoPreview, VideoPreviewHost, VideoPreviewView } from "@uk/editor";
import { type PreviewCard_Serialize as PreviewCard, commands, events } from "../bindings";
import { coreNowSec } from "../sound/clock";
import { editorVideoBox } from "./holes";

/** This close to its end a video that stopped by itself has ended, and is not waiting for YouTube. */
const END_SEC = 1.5;

/** The one before has let the player go. */
let free: Promise<unknown> = Promise.resolve();

export const videoPreview: VideoPreviewHost = {
  start(videoId: string, box: HTMLElement, changed: (view: VideoPreviewView) => void): VideoPreview {
    let isStopped = false;
    let isPaused = false;
    let view: VideoPreviewView | undefined;
    let now: PreviewCard | undefined;

    const positionSec = () => {
      if (!now) return 0;
      const sec = now.positionSec + (now.isPlaying ? coreNowSec() - now.atCoreSec : 0);
      return now.lengthSec ? Math.min(sec, now.lengthSec) : sec;
    };
    const tell = (state: VideoPreviewView["state"], error: string | null = null) => {
      const lengthSec = now?.lengthSec ?? 0;
      if (isStopped || (view?.state === state && view.error === error && view.lengthSec === lengthSec)) return;
      view = { state, error, lengthSec };
      changed(view);
    };
    const hear = (card: PreviewCard | null) => {
      if (isStopped || card?.song?.id !== `youtube::${videoId}` || card.isLoading) return;
      now = card;
      if (card.isPlaying) tell("playing");
      else if (card.lengthSec && card.positionSec > card.lengthSec - END_SEC) tell("ended");
      else tell(isPaused ? "paused" : "playing");
    };
    const listening = events.previewChanged.listen(({ payload }) => hear(payload as PreviewCard));

    const play = async (before: Promise<unknown>) => {
      isPaused = false;
      tell("loading");
      await before.catch(() => {});
      if (isStopped) return;
      const answer = await commands.previewVideo(videoId).catch((error): { Failed: string } => ({ Failed: String(error) }));
      // Stopped before the player had heard of it
      if (isStopped) return void (answer === "Loaded" && (await commands.closePreview()));
      if (answer === "Loaded") {
        editorVideoBox(box);
        hear(await commands.preview());
      } else if (typeof answer === "object" && "Failed" in answer) tell("failed", answer.Failed);
    };
    let playing = play(free);

    return {
      positionSec,
      toggle() {
        if (view?.state === "ended" || view?.state === "failed") playing = play(playing);
        else if (view?.state !== "loading") {
          isPaused = view?.state === "playing";
          void commands.togglePreview();
        }
      },
      seek: (sec) => void commands.seekPreview(sec),
      stop() {
        if (isStopped) return;
        isStopped = true;
        editorVideoBox(null);
        void listening.then((unlisten) => unlisten());
        free = commands.closePreview().then(() => playing);
      },
    };
  },
};
