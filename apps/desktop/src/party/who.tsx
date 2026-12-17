import { For, Show, createEffect, createMemo, createSignal } from "solid-js";
import { attempt } from "../app-state";
import { type Voices, type Who, commands } from "../bindings";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Icon } from "../ui/icon";
import { BOTH, type Voice, swapped, toggled, voicesOf, withVoice } from "./singers";
import { activePlayers, load, openWho, party, playerColor, playerName, setToConfirm, toConfirm, whoOf } from "./state";

/** A player as a coloured number. */
export function PlayerMark(props: { id: number; voice?: number | undefined }) {
  return (
    <span class="player-mark" style={{ background: playerColor(props.id) }} title={playerName(props.id)}>
      {props.id}
      <Show when={props.voice !== undefined}>
        <sub>{props.voice === BOTH ? "1+2" : props.voice! + 1}</sub>
      </Show>
    </span>
  );
}

/** Buttons for everyone or some of the players who are set up. */
export function PlayerChoice(props: { label: string; chosen: readonly number[]; change: (players: number[]) => void }) {
  const chosen = () => props.chosen.filter((id) => activePlayers().includes(id));
  return (
    <div class="player-choice" role="group" aria-label={props.label}>
      <button type="button" class="chip-button" aria-pressed={chosen().length === 0 ? "true" : "false"} onClick={() => props.change([])}>
        {t("party.everyone")}
      </button>
      <For each={activePlayers()}>
        {(id) => (
          <button
            type="button"
            class="chip-button"
            data-player={id}
            aria-label={playerName(id)}
            aria-pressed={chosen().includes(id) ? "true" : "false"}
            onClick={() => props.change(toggled(chosen(), activePlayers(), id))}
          >
            <PlayerMark id={id} />
          </button>
        )}
      </For>
    </div>
  );
}

const VOICES: readonly Voice[] = [0, 1, undefined];

/** Who sings a song of the queue or the one on stage. Every click counts at once; there is nothing to confirm. */
export function WhoSings() {
  const entry = createMemo(() => {
    const open = whoOf();
    if (!open) return undefined;
    const { stage, queue } = party();
    return open.entryId === null ? stage : queue.find((entry) => entry.id === open.entryId);
  });
  const song = () => entry()?.song;
  // The entry went on stage or was removed
  createEffect(() => !!whoOf() && !song(), (gone) => void (gone && openWho(undefined)));

  const [names, setNames] = createSignal<readonly [string, string] | undefined>(undefined);
  createEffect(
    () => (song()?.isDuet ? song()!.id : undefined),
    (id) => {
      let wanted = true;
      setNames(undefined);
      if (id) {
        void commands.songDetails(id).then(
          (details) => wanted && details?.voice1 && details.voice2 && setNames([details.voice1, details.voice2]),
          () => {},
        );
      }
      return () => void (wanted = false);
    },
  );

  const change = (who: Who) => void attempt(commands.setWhoSings(whoOf()!.entryId, who));
  const voices = () => voicesOf(entry()!.singers);
  const setVoices = (voices: Voices) => change({ players: [...voices.voice1, ...voices.voice2], voices });
  const voiceOf = (id: number): number | undefined => entry()!.singers.find((singer) => singer.playerId === id)?.voice;
  const label = (voice: Voice) => {
    if (voice === undefined) return t("party.not_singing");
    const name = names()?.[voice];
    if (voice === 0) return name ? t("duet.voice1_named", name) : t("duet.voice1");
    return name ? t("duet.voice2_named", name) : t("duet.voice2");
  };
  const alone = () => (entry()!.singers.length === 1 ? entry()!.singers[0] : undefined);

  return (
    <Show when={whoOf() && song()}>
      {(song) => (
        <Dialog class="who" title={song().isDuet ? t("window.duet_title", song().title) : song().title} close={() => openWho(undefined)}>
          <div class="body">
            <Show
              when={song().isDuet}
              fallback={(
                <>
                  <p class="muted">{t("party.who_sings")}</p>
                  <PlayerChoice label={t("party.who_sings")} chosen={entry()!.who.players ?? []} change={(players) => change({ players })} />
                </>
              )}
            >
              <p class="muted">{t("window.who_sings_which_voice")}</p>
              <div class="voices">
                <For each={activePlayers()}>
                  {(id) => (
                    <div class="voice-row" role="radiogroup" aria-label={playerName(id)} data-player={id}>
                      <PlayerMark id={id} />
                      <div class="segments">
                        <For each={VOICES}>
                          {(voice) => (
                            <button
                              type="button"
                              role="radio"
                              class="ellipsis"
                              aria-checked={voiceOf(id) === voice || (voice !== undefined && voiceOf(id) === BOTH) ? "true" : "false"}
                              onClick={() => setVoices(withVoice(voices(), id, voice))}
                            >
                              {label(voice)}
                            </button>
                          )}
                        </For>
                      </div>
                    </div>
                  )}
                </For>
              </div>
              <Show when={alone()?.voice === BOTH}><p class="small">{t("duet.sings_both", playerName(alone()!.playerId))}</p></Show>
            </Show>
          </div>
          <div class="foot">
            <Show when={song().isDuet}>
              <button type="button" class="button" title={t("window.swap_two_voices")} disabled={entry()!.singers.length < 2} onClick={() => setVoices(swapped(voices()))}>
                <Icon name="swap" class="md" />
                {t("window.swap")}
              </button>
              <button type="button" class="button" data-do="everyone" onClick={() => change({ players: [] })}>{t("party.everyone")}</button>
            </Show>
            <button
              type="button"
              class="button go"
              data-do="who-done"
              onClick={() => {
                const { after } = whoOf()!;
                openWho(undefined);
                void after?.();
              }}
            >
              {t(whoOf()!.after ? "game_player.play" : "window.close")}
            </button>
          </div>
        </Dialog>
      )}
    </Show>
  );
}

/** A blacklisted song asks first. */
export function ConfirmLoad() {
  const close = () => setToConfirm(undefined);
  return (
    <Show when={toConfirm()}>
      {(wanted) => (
        <Dialog class="confirm" title={t("window.blacklisted_title", wanted().title)} close={close}>
          <div class="foot">
            <button type="button" class="button" onClick={close}>{t("window.cancel")}</button>
            <button
              type="button"
              class="button go"
              data-do="load-anyway"
              onClick={() => {
                const { from } = wanted();
                close();
                void load(from, true);
              }}
            >
              {t("window.load_anyway")}
            </button>
          </div>
        </Dialog>
      )}
    </Show>
  );
}
