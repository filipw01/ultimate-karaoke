/** The Game Player card and the preview player, with what the app knows about their songs. */
import { type GamePlayerHost, type GamePlayerView, type PreviewHost, type PreviewView, GamePlayer, PreviewPlayer } from "@uk/dj-panels";
import { Show, createEffect, createMemo, createSignal, flush } from "solid-js";
import { attempt, hostOf, page, view as appView } from "../app-state";
import { type PlayerCard_Serialize as PlayerCard, type PreviewCard_Serialize as PreviewCard, commands, events } from "../bindings";
import { gameVideoBox, previewVideoBox } from "../game/holes";
import { changeMark, markOf } from "../library/state";
import { pictureOf } from "../library/picture";
import { ctrl, shift } from "../panels/shortcuts";
import { enqueue, load, openWho, party } from "../party/state";
import { t } from "../texts";
import { audio, noSound } from "./audio";
import { compareClocks, coreNowSec } from "./clock";
import { onLevels } from "./levels";

const [card, setCard] = createSignal<PlayerCard | undefined>(undefined);
const [heard, setHeard] = createSignal<PreviewCard | undefined>(undefined);
/** The card is on the window. */
const [isOpen, setOpen] = createSignal(true);
const [place, setPlace] = createSignal<{ x: number; y: number } | null>(null);
export { card, heard, isOpen as isPlayerOpen };

function show(next: PlayerCard) {
  if (next.revision < (card()?.revision ?? -1)) return;
  setCard(next);
  flush();
}

export async function startPlayers() {
  await events.playerCardChanged.listen(({ payload }) => show(payload as PlayerCard));
  await events.previewChanged.listen(({ payload }) => void setHeard(payload as PreviewCard));
  const kept = await attempt(commands.playerPlace());
  if (kept) {
    setOpen(!kept.hidden);
    setPlace(kept.x !== null && kept.y !== null ? { x: kept.x, y: kept.y } : null);
  }
  await attempt(compareClocks());
  const now = await attempt(commands.playerCard());
  if (now) show(now);
  setHeard((await attempt(commands.preview())) ?? undefined);
}

const keep = () => void attempt(commands.keepPlayerPlace({ hidden: !isOpen(), x: place()?.x ?? null, y: place()?.y ?? null }));

export function togglePlayer(open = !isOpen()) {
  setOpen(open);
  keep();
}

const press = (action: Parameters<typeof commands.transport>[0]) => () => commands.transport(action);
const onStage = () => party().stage.song;
const mark = (change: { favourite?: boolean; broken?: boolean }) => {
  const song = onStage();
  return song ? changeMark(song.id, change) : Promise.resolve();
};

/** With what has no button on the card, only keys. */
export const playerHost = hostOf<GamePlayerHost & Record<"home" | "getReady", () => Promise<void>>>({
  home: press("Home"),
  getReady: press("GetReady"),
  play: press("Play"),
  pause: press("Pause"),
  resume: press("Resume"),
  stop: press("Stop"),
  cancelLoad: commands.cancelLoading,
  skipTo: commands.skipTo,
  skipForward: press("SkipForward"),
  skipToLyrics: press("SkipToLyrics"),
  setSpeed: commands.setSpeed,
  setSpeedRound: commands.setSpeedRound,
  setLyricsHiding: commands.setLyricsHiding,
  setVolume: (gain) => commands.setVolume("Game", gain),
  setTrackGains: commands.setTrackGains,
  setMixGain: (id, gain) => commands.turnPlayerKnob(id, "MixGain", gain),
  setMixMuted: commands.setMixMuted,
  setFavourite: (favourite) => mark({ favourite }),
  setBroken: (broken) => mark({ broken }),
  onLevels: (listener) => onLevels(({ song, mics }) => listener({ song, mics })),
  nowSec: coreNowSec,
});

/** Play was pressed on a duet nobody said yes to: it starts once the DJ has closed the dialog. */
export function assignVoices(thenPlay: boolean) {
  openWho({ entryId: null, after: async () => {
    await attempt(commands.agreeToSingers());
    if (thenPlay) await attempt(commands.transport("Play"));
  } });
}

/** The card's big button, from the keyboard. */
export function playOrPause() {
  const now = card();
  if (!now?.canPlay) return;
  if (now.playButton === "Play" && now.duet?.unconfirmed && now.singers.length) return assignVoices(true);
  void attempt(commands.transport(now.playButton));
}

/** In steps of 5 %. */
export function turnVolume(of: "Game" | "Preview", up: boolean) {
  const output = audio()?.output;
  if (!output) return;
  const { gain } = of === "Game" ? output.game : output.preview;
  void attempt(commands.setVolume(of, Math.min(1, Math.max(0, Math.round(gain * 20 + (up ? 1 : -1)) / 20))));
}

/** The card's view, and the one of the bar over the game. */
export function stageView(card: PlayerCard): GamePlayerView {
  const { song = null, guest = null, loading = null } = party().stage;
  const marked = song && markOf(song.id);
  const { duet, ...rest } = card;
  return {
    ...rest,
    singers: card.singers as GamePlayerView["singers"],
    song: song && {
      title: song.title, artist: song.artist, voice1: duet?.voice1 ?? null, voice2: duet?.voice2 ?? null,
      isFavourite: !!marked?.favourite, isBroken: !!marked?.broken,
      requestedBy: guest && { guest: guest.name, isFromBefore: guest.fromBefore },
    },
    loading,
    picture: song && pictureOf(song.id),
    duet: duet && { canAssign: duet.canAssign, unconfirmed: duet.unconfirmed },
  };
}

/** Once over the whole window. */
export function PlayerOnWindow() {
  // Seen under Songs only; elsewhere the video has no hole below the card
  const isSeen = () => appView() === "songs";
  let videoBox: HTMLElement | null = null;
  createEffect(isSeen, (seen) => void (videoBox && gameVideoBox(seen ? videoBox : null)), { defer: true });
  // Whoever loads a song wants to see the card, also from a phone
  createEffect(() => party().stage.loading?.title, (loading) => void (loading && !isOpen() && togglePlayer(true)));
  const view = createMemo(() => card() && stageView(card()!));
  return (
    <Show when={isOpen() && audio() && view()}>
      {(view) => (
        <GamePlayer
          page={page}
          view={view()}
          players={audio()!.input.players}
          volume={audio()!.output.game.gain}
          host={playerHost}
          window={{
            assignVoices,
            close: () => togglePlayer(false),
            place: place(),
            moved: (to) => {
              setPlace(to);
              keep();
            },
            videoBox: (box) => {
              videoBox = box;
              gameVideoBox(isSeen() ? box : null);
            },
            keys: {
              play: ctrl("P"), stop: ctrl("E"), skipForward: ctrl("→"), skipToLyrics: ctrl(shift("→")), volume: `${ctrl("↑")} ↓`,
            },
          }}
        />
      )}
    </Show>
  );
}

// --- The preview ---

/** Why a song failed comes as an event. */
export const loadPreview = (songId: string) => attempt(commands.loadPreview(songId));

const previewed = () => heard()?.song?.id;

export const previewHost = hostOf<PreviewHost>({
  toggle: commands.togglePreview,
  seek: commands.seekPreview,
  cancelLoad: commands.closePreview,
  addToQueue: async () => void (previewed() && (await enqueue(previewed()!))),
  loadIntoGame: async () => void (previewed() && (await load({ Library: previewed()! }))),
  setVolume: (gain) => commands.setVolume("Preview", gain),
  setDjMicVolume: (volume) => commands.turnDjMicKnob("Volume", volume),
  toggleDjMic: () => commands.toggleDjMic(false),
  onLevels: (listener) => onLevels(({ preview, mics }) => listener({ preview, djMic: mics.find(({ playerId }) => playerId === 0) ?? null })),
  nowSec: coreNowSec,
});

const previewKeys = () => ({ play: t("keys.space"), queue: shift("Q"), load: shift("L"), volume: `${shift("↑")} ↓` });

/** At the top of the column beside the library. */
export function PreviewAtTop() {
  const view = createMemo((): PreviewView => {
    const now = heard() ?? { song: null, isLoading: false, isPlaying: false, atCoreSec: 0, positionSec: 0, lengthSec: 0, showsVideo: false };
    return {
      ...now,
      picture: now.song && pictureOf(now.song.id),
      canLoad: party().stage.canLoad,
    };
  });
  return (
    <Show when={audio()} fallback={<p class="small muted">{noSound()}</p>}>
      {(audio) => <PreviewPlayer page={page} view={view()} volume={audio().output.preview.gain} djMic={audio().djMic} host={previewHost} window={{ videoBox: previewVideoBox, keys: previewKeys() }} />}
    </Show>
  );
}
