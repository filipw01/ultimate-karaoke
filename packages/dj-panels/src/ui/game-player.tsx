import { For, Show, createEffect, createSignal, onSettled, untrack } from 'solid-js';
import { MICROPHONE, MUSIC, amplitudeOfVolume } from '../meter.ts';
import { MIX, mixLevel, percentText } from '../microphone.ts';
import { LYRICS_HIDING } from '../player-host.ts';
import type { GamePlayerHost, GamePlayerView, GamePlayerWindow, Levels, PlayerKey, SingerMix, StageSinger, StageSong } from '../player-host.ts';
import {
  HIDING_NAMES, SPEEDS, TRACK, VOLUME, buttonsOf, firstPlace, insideWindow, playTip, skipTarget, speedText, timesAt, voiceText,
} from '../player.ts';
import type { Page } from '../texts.ts';
import { PageContext, createSetting, usePage, useRun } from './context.ts';
import { IconButton, Popup, Switch } from './controls.tsx';
import { Fader } from './fader.tsx';
import type { Hear } from './fader.tsx';
import { Icon } from './icon.tsx';

export interface GamePlayerProps {
  readonly page: Page;
  readonly view: GamePlayerView;
  /** All of them, from the `AudioView`. */
  readonly players: readonly SingerMix[];
  /** Of the game's output, from the `AudioView`. */
  readonly volume: number;
  readonly host: GamePlayerHost;
  readonly window: GamePlayerWindow;
}

/** The card over the DJ's window that plays the song on stage. It is moved by its header and stays inside the window. */
export function GamePlayer(props: GamePlayerProps) {
  return (
    <PageContext value={props.page}>
      <Card {...props} />
    </PageContext>
  );
}

/** "Play (Ctrl+P)" */
const withKey = (props: Pick<GamePlayerProps, 'window'>, text: string, key: PlayerKey): string => {
  const keys = props.window.keys?.[key];
  return keys ? `${text} (${keys})` : text;
};

function Card(props: GamePlayerProps) {
  const { t, tip } = usePage();
  const song = () => props.view.song;
  let card!: HTMLElement;
  const [place, setPlace] = createSignal(untrack(() => props.window.place));
  const [drag, setDrag] = createSignal<{ readonly dx: number; readonly dy: number } | null>(null);
  const size = () => ({ width: card.offsetWidth, height: card.offsetHeight });
  const inWindow = () => ({ width: innerWidth, height: innerHeight });

  onSettled(() => {
    // The card grows with the singers, and a kept place may come from a larger window
    const keepInside = () => setPlace(now => {
      const rightPanel = parseFloat(getComputedStyle(card).getPropertyValue('--right-panel-width')) || 0;
      return insideWindow(now ?? firstPlace(size(), inWindow(), rightPanel), size(), inWindow());
    });
    const sizes = new ResizeObserver(keepInside);
    sizes.observe(card);
    window.addEventListener('resize', keepInside);
    return () => {
      sizes.disconnect();
      window.removeEventListener('resize', keepInside);
    };
  });

  return (
    <section
      class="ukd-player" aria-label={t('game_player.game_player')} ref={el => (card = el)}
      style={{ left: `${place()?.x ?? 0}px`, top: `${place()?.y ?? 0}px`, visibility: place() ? 'visible' : 'hidden' }}
    >
      <div
        class={['ukd-player-head', { dragged: drag() !== null }]} title={tip(t('game_player.drag_move'))}
        onPointerDown={event => {
          const { x, y } = place() ?? { x: 0, y: 0 };
          if (event.button !== 0 || (event.target as Element).closest('button')) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          setDrag({ dx: event.clientX - x, dy: event.clientY - y });
        }}
        onPointerMove={event => {
          const grabbed = drag();
          if (grabbed) setPlace(insideWindow({ x: event.clientX - grabbed.dx, y: event.clientY - grabbed.dy }, size(), inWindow()));
        }}
        onLostPointerCapture={() => {
          setDrag(null);
          props.window.moved(place()!);
        }}
      >
        <Icon name="player" />
        <h3 class="title ukd-grow">{t('game_player.game_player')}</h3>
        <Icon name="drag" class="md muted" />
        <IconButton icon="close" name={t('game_player.close_reopen_sidebar')} onClick={() => props.window.close()} />
      </div>

      <Show when={props.view.isSingleScreen}>
        <button type="button" class="ukd-single-label" title={tip(t('single.label_tip'))} onClick={() => props.window.openDisplays()}>
          <Icon name="screen" class="md" />
          {t('single.title')}
        </button>
      </Show>

      <Picture {...props} />

      <div class="ukd-row">
        <div class="ukd-grow">
          <div class={{ 'ukd-pending': !song() && !!props.view.loading }}>
            <p class="title ellipsis">{song()?.title ?? props.view.loading?.title ?? t('game_player.no_song')}</p>
            <p class="muted ellipsis">{song()?.artist ?? props.view.loading?.artist}</p>
          </div>
        </div>
        <Show when={song()}>{shown => <Marks song={shown()} host={props.host} />}</Show>
      </div>
      <Show when={song() && props.view.duet}>
        {duet => (
          <div class="ukd-row ukd-duet">
            <Icon name="duet" class="md" />
            <strong>{t('game_player.duet')}</strong>
            <Show when={duet().unconfirmed}>
              <span class="ukd-missing" title={tip(t('game_player.players_changed_assign_voices'))}><Icon name="warning" class="sm" /></span>
            </Show>
            <button
              type="button" class="button ukd-small" title={tip(t('game_player.choose_who_sings_which'))} disabled={!duet().canAssign}
              onClick={() => props.window.assignVoices(false)}
            >
              <Icon name="voices" class="sm" />
              {t('game_player.assign_voices')}
            </button>
          </div>
        )}
      </Show>
      <Show when={song()?.requestedBy}>
        {guest => (
          <p class="ukd-guest small" title={tip(t(guest().isFromBefore ? 'queue.requested_before_restart' : 'game_player.requested_songbook'))}>
            <Icon name="mic" class="sm" />
            <span class="ellipsis">{guest().guest}</span>
          </p>
        )}
      </Show>

      <Transport {...props} />
      <Mix {...props} />
    </section>
  );
}

/** Set where a bad song shows: in the game. */
function Marks(props: { song: StageSong; host: GamePlayerHost }) {
  const { t } = usePage();
  const run = useRun();
  return (
    <div class="ukd-marks">
      <IconButton
        icon="favourite" name={t(props.song.isFavourite ? 'game_player.remove_favourite' : 'game_player.favourite')} class={props.song.isFavourite ? 'favourite' : ''}
        on={props.song.isFavourite} onClick={() => run(() => props.host.setFavourite(!props.song.isFavourite))}
      />
      <IconButton
        icon="broken" name={t(props.song.isBroken ? 'game_player.not_broken' : 'game_player.mark_broken')} class={props.song.isBroken ? 'broken' : ''}
        on={props.song.isBroken} onClick={() => run(() => props.host.setBroken(!props.song.isBroken))}
      />
    </div>
  );
}

// ──── The picture ────

/** What the displays show behind the game, with their numbers. It has the same height when it is empty. */
function Picture(props: GamePlayerProps) {
  const { t, tip } = usePage();
  const run = useRun();
  const number = () => props.view.countdown || props.view.speedDrop;
  return (
    <div class="ukd-picture">
      <Show when={props.view.picture && !props.view.showsVideo && props.view.picture}>{picture => <img src={picture()} alt="" draggable="false" />}</Show>
      <Show when={props.view.showsVideo}><VideoBox window={props.window} /></Show>
      <Show when={!props.view.song && !props.view.loading && !props.view.busy}><Icon name="game" class="ukd-large" /></Show>
      <Show when={number() > 0}><span class="ukd-number">{number()}</span></Show>
      <Show when={props.view.state === 'Paused'}><span class="ukd-paused">{t('game_player.paused')}</span></Show>
      <Show when={props.view.canSkipToLyrics}>
        <button
          type="button" class="ukd-skip" title={tip(withKey(props, t('game_player.skip_to_lyrics_tip'), 'skipToLyrics'))} onClick={() => run(() => props.host.skipToLyrics())}
        >
          {t('game_player.skip_to_lyrics')}
          <Icon name="skipNext" class="md" />
        </button>
      </Show>
      <Show when={['Playing', 'Paused'].includes(props.view.state) && props.view.position}>
        <Progress view={props.view} host={props.host} />
      </Show>
      <Show when={props.view.loading || props.view.busy}><span class="ukd-spinner" role="status" aria-label={t('game_player.song_loading')} /></Show>
      <Show when={props.view.loading}>
        <IconButton icon="close" class="ukd-cancel" name={t('player.cancel_loading')} onClick={() => run(() => props.host.cancelLoad())} />
      </Show>
    </div>
  );
}

function VideoBox(props: { window: GamePlayerWindow }) {
  let box!: HTMLDivElement;
  onSettled(() => {
    props.window.videoBox?.(box);
    return () => props.window.videoBox?.(null);
  });
  return <div class="ukd-video" ref={el => (box = el)} />;
}

/** How often elapsed and remaining are drawn. The time itself is the core's clock. */
const DRAW_EVERY_MS = 100;

/**
 * Elapsed, remaining and the line at the bottom, drawn past the reactive state. The line is dragged or pressed to skip ahead, never back: what
 * was sung must not come round again. The jump comes when it is let go.
 */
function Progress(props: { view: GamePlayerView; host: GamePlayerHost }) {
  const { t, tip } = usePage();
  const run = useRun();
  let elapsed!: HTMLSpanElement;
  let remaining!: HTMLSpanElement;
  let strip!: HTMLDivElement;
  let dragged: number | null = null;

  const draw = () => untrack(() => {
    const { position, speed } = props.view;
    if (!position) return;
    const times = timesAt(position, speed, props.host.nowSec());
    if (elapsed.textContent !== times.elapsed) elapsed.textContent = times.elapsed;
    if (remaining.textContent !== times.remaining) remaining.textContent = times.remaining;
    strip.style.setProperty('--at', String(Math.max(times.fraction, dragged ?? 0)));
  });
  createEffect(() => props.view.position, () => draw());
  onSettled(() => {
    const timer = setInterval(draw, DRAW_EVERY_MS);
    return () => clearInterval(timer);
  });

  const at = (event: PointerEvent): number => {
    const { left, width } = strip.getBoundingClientRect();
    return width > 0 ? Math.min(1, Math.max(0, (event.clientX - left) / width)) : 0;
  };
  const follow = (to: number | null) => {
    dragged = to;
    strip.classList.toggle('dragged', to !== null);
    draw();
  };
  return (
    <div class="ukd-progress">
      <div class="ukd-times">
        <span ref={el => (elapsed = el)} />
        <span ref={el => (remaining = el)} />
      </div>
      <div
        class="ukd-strip" title={tip(t('game_player.skip_drag'))} ref={el => (strip = el)}
        onPointerDown={event => {
          if (event.button !== 0 || !props.view.canSkip) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          follow(at(event));
        }}
        onPointerMove={event => dragged !== null && follow(at(event))}
        onPointerUp={event => {
          const { position, speed } = props.view;
          if (dragged === null || !position) return;
          const target = skipTarget(position, speed, props.host.nowSec(), at(event));
          if (target !== null) run(() => props.host.skipTo(target));
        }}
        onLostPointerCapture={() => follow(null)}
      >
        <div><div /></div>
      </div>
    </div>
  );
}

// ──── Buttons ────

function Transport(props: GamePlayerProps) {
  const { t, tip } = usePage();
  const run = useRun();
  const view = () => props.view;
  const buttons = () => buttonsOf(props.view);
  const isPause = () => view().playButton === 'Pause';
  const press = () => {
    if (isPause()) return run(() => props.host.pause());
    if (view().playButton === 'Resume') return run(() => props.host.resume());
    // Who sings has changed since the voices were assigned: ask first
    if (view().duet?.unconfirmed && view().singers.length > 0) return props.window.assignVoices(true);
    run(() => props.host.play());
  };
  const key = (text: string, name: PlayerKey) => withKey(props, text, name);
  return (
    <div class="ukd-transport">
      <Show when={buttons().homeAndReady}>
        <IconButton
          icon="home" large={true} name={key(t('game_player.displays_start_view_song'), 'home')} disabled={!view().canHome || view().busy} onClick={() => run(() => props.host.home())}
        />
        <IconButton
          icon="screen" large={true} name={key(t('game_player.show_get_ready_screen'), 'getReady')} disabled={!view().canGetReady || view().busy}
          onClick={() => run(() => props.host.getReady())}
        />
      </Show>
      <Show when={buttons().play}>
        <button
          type="button" class={['button', 'ukd-round', { go: !isPause() }]} title={tip(key(t(playTip(view())), 'play'))} aria-label={t(playTip(view()))}
          disabled={!view().canPlay || view().busy} onClick={press}
        >
          <Icon name={isPause() ? 'pause' : 'play'} class="ukd-large" />
        </button>
      </Show>
      <Show when={buttons().stopAndSkip}>
        <button
          type="button" class="button stop ukd-round" title={tip(key(t('game_player.stop_show_scores'), 'stop'))} aria-label={t('game_player.stop_show_scores')}
          disabled={!view().canStop} onClick={() => run(() => props.host.stop())}
        >
          <Icon name="stop" />
        </button>
        <IconButton
          icon="forward" large={true} name={key(t('game_player.skip_forward'), 'skipForward')} disabled={!view().canSkip} onClick={() => run(() => props.host.skipForward())}
        />
      </Show>
      <Show when={buttons().speed}><Speed view={view()} host={props.host} /></Show>
      <Rules view={view()} host={props.host} />
      <Show when={buttons().selectDisplays}>
        <button type="button" class="button" title={tip(t('game_player.opens_game_displays_open'))} onClick={() => props.window.openDisplays()}>
          <Icon name="screen" class="md" />
          {t('game_player.select_displays')}
        </button>
      </Show>
    </div>
  );
}

/** Back to 1× with every new song. */
function Speed(props: { view: GamePlayerView; host: GamePlayerHost }) {
  const { t } = usePage();
  const run = useRun();
  return (
    <Popup
      name={t('game_player.speed_tip')} class="ukd-text-button" role="menu"
      label={<span class={{ 'ukd-on': Math.abs(props.view.speed - 1) > 0.001 }}>{speedText(props.view.speed)}</span>}
    >
      {close => (
        <>
          <For each={SPEEDS}>
            {speed => (
              <button
                type="button" role="menuitemradio" aria-checked={Math.abs(props.view.speed - speed) < 0.001 ? 'true' : 'false'} disabled={props.view.speedRound}
                onClick={() => {
                  close();
                  run(() => props.host.setSpeed(speed));
                }}
              >
                {speedText(speed)}
              </button>
            )}
          </For>
          <Show when={props.view.speedRound}><p class="muted small ukd-note-in-menu">{t('dj.speed_round_controls_speed')}</p></Show>
        </>
      )}
    </Popup>
  );
}

/** The party's rules, before loading or while it plays: how many words the displays hide, and the speed round. */
function Rules(props: { view: GamePlayerView; host: GamePlayerHost }) {
  const { t } = usePage();
  const run = useRun();
  const step = createSetting(() => LYRICS_HIDING.indexOf(props.view.lyricsHiding), index => props.host.setLyricsHiding(LYRICS_HIDING[index]!));
  const name = () => t(HIDING_NAMES[LYRICS_HIDING[step.value()]!]);
  return (
    <Popup
      name={`${t('dj.hide_lyrics_tip', name())}${props.view.speedRound ? `\n${t('dj.speed_round')}` : ''}`} class="ukd-text-button" role="dialog"
      label={
        <>
          <Icon name="lyrics" class={step.value() > 0 ? 'md ukd-on' : 'md'} />
          <Show when={step.value() > 0}><span class="ukd-on">{step.value()}</span></Show>
          <Show when={props.view.speedRound}><Icon name="speed" class="md ukd-on" /></Show>
        </>
      }
    >
      {() => (
        <div class="ukd-rules">
          <span class="label">{t('dj.hide_lyrics')}</span>
          <input
            type="range" min="0" max={LYRICS_HIDING.length - 1} step="1" value={step.value()} aria-label={t('dj.hide_lyrics')} aria-valuetext={name()}
            onInput={event => step.set(event.currentTarget.valueAsNumber)}
          />
          <p class="ukd-hidden-name">{name()}</p>
          <div class="setting">
            <span>{t('dj.speed_round')}</span>
            <Switch on={props.view.speedRound} name={t('dj.speed_round')} change={on => run(() => props.host.setSpeedRound(on))} />
          </div>
        </div>
      )}
    </Popup>
  );
}

// ──── The mix ────

type HearMic = (levels: Levels) => void;

/** The song and every singer on the speakers. */
function Mix(props: GamePlayerProps) {
  const { t } = usePage();
  const volume = createSetting(() => props.volume, gain => props.host.setVolume(gain));
  const rows = new Map<number, HearMic>();
  let hearSong: Hear = () => {};
  let volumeNow = 0;
  createEffect(volume.value, value => void (volumeNow = value));
  onSettled(() => props.host.onLevels(levels => {
    // Measured before the volume
    hearSong(levels.song * amplitudeOfVolume(volumeNow));
    for (const hear of rows.values()) hear(levels);
  }));
  const singers = () => props.view.singers.filter(({ playerId }) => props.players.some(player => player.id === playerId));
  return (
    <div class="ukd-mix">
      {/* Keeps its room while nothing can play, so the card does not jump when a display opens */}
      <div class="ukd-mix-row" inert={!props.view.anyDisplayOpen} style={{ visibility: props.view.anyDisplayOpen ? 'visible' : 'hidden' }}>
        <span />
        <Icon name="volume" class="md" />
        <span class="muted">{t('game_player.song')}</span>
        <Fader
          name={t('dj.game_volume')} tip={withKey(props, t('game_player.song_knob'), 'volume')} range={VOLUME} value={volume.value()} text={percentText(volume.value())}
          onInput={volume.set} meter={{ scale: MUSIC, hear: hear => (hearSong = hear) }}
        />
        <span class="muted ukd-value">{percentText(volume.value())}</span>
      </div>
      <Show when={props.view.tracks}>{tracks => <Tracks tracks={tracks()} host={props.host} />}</Show>
      <For each={singers()} keyed={singer => singer.playerId}>
        {singer => (
          <Singer
            singer={singer()} player={props.players.find(player => player.id === singer().playerId)!} voice={voiceText(t, singer(), props.view.song)} host={props.host}
            hears={hear => {
              const id = singer().playerId;
              rows.set(id, hear);
              return () => void (rows.get(id) === hear && rows.delete(id));
            }}
          />
        )}
      </For>
    </div>
  );
}

function Tracks(props: { tracks: NonNullable<GamePlayerView['tracks']>; host: GamePlayerHost }) {
  const { t } = usePage();
  const vocals = createSetting(() => props.tracks.vocals, gain => props.host.setTrackGains(gain, instrumental.value()));
  const instrumental = createSetting(() => props.tracks.instrumental, gain => props.host.setTrackGains(vocals.value(), gain));
  const row = (name: () => string, gain: typeof vocals) => (
    <div class="ukd-mix-row">
      <span />
      <span />
      <span class="muted">{name()}</span>
      <Fader name={name()} range={TRACK} value={gain.value()} text={percentText(gain.value())} onInput={gain.set} />
      <span class="muted ukd-value">{percentText(gain.value())}</span>
    </div>
  );
  return (
    <>
      {row(() => t('dj.vocals'), vocals)}
      {row(() => t('dj.instrumental'), instrumental)}
    </>
  );
}

function Singer(props: { singer: StageSinger; player: SingerMix; voice: string; host: GamePlayerHost; hears: (hear: HearMic) => () => void }) {
  const { t, tip } = usePage();
  const run = useRun();
  const id = () => props.player.id;
  const mix = createSetting(() => props.player.mixGain, gain => props.host.setMixGain(id(), gain));
  let hear: Hear = () => {};
  let passes = { mix: 0, muted: false };
  createEffect(() => ({ mix: mix.value(), muted: props.player.mixMuted }), now => void (passes = now));
  onSettled(() => props.hears(({ mics }) => {
    const mic = mics.find(one => one.playerId === props.player.id);
    hear(mic && !passes.muted ? mixLevel(mic, passes.mix) : 0);
  }));
  return (
    <div class="ukd-mix-row" style={{ '--player': `var(--player-${props.player.color})` }}>
      <span class="ukd-display-number" title={tip(t('game_player.sings_on_display', props.singer.display))}>
        <Icon name="screen" />
        <b>{props.singer.display}</b>
      </span>
      <IconButton
        icon={props.player.mixMuted ? 'micOff' : 'mic'} class="ukd-mute" name={t('game_player.mute_speakers')} on={props.player.mixMuted}
        onClick={() => run(() => props.host.setMixMuted(id(), !props.player.mixMuted))}
      />
      <span class="muted">{props.player.name}</span>
      <Fader
        name={`${props.player.name}: MIX`} tip={t('game_player.mix_knob')} range={MIX} value={mix.value()} text={percentText(mix.value())} onInput={mix.set}
        disabled={props.player.mixMuted} meter={{ scale: MICROPHONE, hear: one => (hear = one) }}
      />
      <span class="muted ukd-value">{percentText(mix.value())}</span>
      <Show when={props.voice}><b class="ukd-voice ellipsis small">{props.voice}</b></Show>
    </div>
  );
}
