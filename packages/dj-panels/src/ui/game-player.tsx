import { For, Show, createEffect, createSignal, onSettled, untrack } from 'solid-js';
import { MUSIC, amplitudeOfVolume } from '../meter.ts';
import { mixLevel, percentText } from '../microphone.ts';
import { quietText } from '../mix.ts';
import type { Listen } from '../audio-host.ts';
import { LYRICS_HIDING } from '../player-host.ts';
import type { GamePlayerHost, GamePlayerView, GamePlayerWindow, Levels, PlayerKey, SingerMix, StageSinger, StageSong } from '../player-host.ts';
import {
  HIDING_NAMES, SPEEDS, TRACK, VOLUME, buttonsOf, firstPlace, insideWindow, playTip, skipTarget, speedText, timesAt, voiceText,
} from '../player.ts';
import type { Page, TextKey } from '../texts.ts';
import { PageContext, createSetting, usePage, useRun } from './context.ts';
import { IconButton, Popup, Switch } from './controls.tsx';
import { Fader } from './fader.tsx';
import type { Hear } from './fader.tsx';
import { Icon } from './icon.tsx';
import { MixFader } from './mix-fader.tsx';
import { Progress, Spinner, VideoBox } from './picture.tsx';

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
  const skipTo = (fraction: number) => {
    const { position, speed } = props.view;
    const target = position && skipTarget(position, speed, props.host.nowSec(), fraction);
    if (target !== null) run(() => props.host.skipTo(target));
  };
  return (
    <div class="ukd-picture">
      <Show when={props.view.picture && !props.view.showsVideo && props.view.picture}>{picture => <img src={picture()} alt="" draggable="false" />}</Show>
      <Show when={props.view.showsVideo}><VideoBox tell={box => props.window.videoBox?.(box)} /></Show>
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
        <Progress
          times={() => props.view.position && timesAt(props.view.position, props.view.speed, props.host.nowSec())} tip={t('game_player.skip_drag')} onlyForward={true}
          canSeek={props.view.canSkip} seek={skipTo}
        />
      </Show>
      <Show when={props.view.loading || props.view.busy}><Spinner name={t('game_player.song_loading')} /></Show>
      <Show when={props.view.loading}>
        <IconButton icon="close" class="ukd-cancel" name={t('player.cancel_loading')} onClick={() => run(() => props.host.cancelLoad())} />
      </Show>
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
export function Speed(props: { view: GamePlayerView; host: GamePlayerHost }) {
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

type HearLevels = (levels: Levels) => void;

/** The game's volume, over the song's level as it is heard with it. */
export function SongFader(props: { volume: number; set: (gain: number) => void; tip?: string; onLevels: Listen<Levels> }) {
  const { t } = usePage();
  let hearSong: Hear = () => {};
  let volumeNow = 0;
  createEffect(() => props.volume, value => void (volumeNow = value));
  // Measured before the volume
  onSettled(() => props.onLevels(levels => hearSong(levels.song * amplitudeOfVolume(volumeNow))));
  return (
    <Fader
      name={t('dj.game_volume')} tip={props.tip ?? ''} range={VOLUME} value={props.volume} text={percentText(props.volume)} onInput={gain => props.set(gain)}
      meter={{ scale: MUSIC, hear: hear => (hearSong = hear) }}
    />
  );
}

/** The song and every singer on the speakers. */
function Mix(props: GamePlayerProps) {
  const { t } = usePage();
  const volume = createSetting(() => props.volume, gain => props.host.setVolume(gain));
  const rows = new Map<number, HearLevels>();
  let hearSong: HearLevels = () => {};
  onSettled(() => props.host.onLevels(levels => {
    hearSong(levels);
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
        <SongFader
          volume={volume.value()} set={volume.set} tip={withKey(props, t('game_player.song_knob'), 'volume')}
          onLevels={hear => {
            hearSong = hear;
            return () => (hearSong = () => {});
          }}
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

function Singer(props: { singer: StageSinger; player: SingerMix; voice: string; host: GamePlayerHost; hears: (hear: HearLevels) => () => void }) {
  const { t, tip } = usePage();
  const run = useRun();
  const id = () => props.player.id;
  const mix = createSetting(() => props.player.mixGain, gain => props.host.setMixGain(id(), gain));
  let hear: Hear = () => {};
  let passes = { mix: 0, muted: false };
  const [quiet, setQuiet] = createSignal<TextKey | null>(null);
  createEffect(() => ({ mix: mix.value(), muted: props.player.mixMuted }), now => void (passes = now));
  onSettled(() => props.hears(({ mics }) => {
    const mic = mics.find(one => one.playerId === props.player.id);
    hear(mic && !passes.muted ? mixLevel(mic, passes.mix) : 0);
    setQuiet(quietText(mic?.quiet));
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
      <MixFader
        name={`${props.player.name}: MIX`} tip={t('game_player.mix_knob')} mix={mix.value()} set={mix.set} disabled={props.player.mixMuted} hear={one => (hear = one)}
      />
      <Show when={props.voice}><b class="ukd-voice ellipsis small">{props.voice}</b></Show>
      <Show when={quiet()}>{text => <p class="ukd-quiet ukd-missing small" role="status">{t(text())}</p>}</Show>
    </div>
  );
}
