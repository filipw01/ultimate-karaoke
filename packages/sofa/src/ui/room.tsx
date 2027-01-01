import { For, Show } from 'solid-js';
import { LYRICS_HIDING } from '../audio-host.ts';
import { useRun } from './context.tsx';
import { COLUMNS } from '../settings-host.ts';
import type { RoomPanels } from '../settings-host.ts';
import { ABOUT, PORTS, WORDS, choose, portOf, toggle } from '../room.ts';
import { linear } from '../slider.ts';
import { usePage } from './context.tsx';
import { PageHead } from './page-head.tsx';
import { Box, Toggle } from './parts.tsx';
import { Action, Range, Row, SwitchRow } from './rows.tsx';

export function Game(p: RoomPanels['game']) {
  const { t } = usePage();
  const run = useRun();
  const index = () => LYRICS_HIDING.indexOf(p.view.lyricsHiding);
  const scale = linear({ min: 0, max: 5, step: 1, reset: 0 }, n => t(WORDS[n]!));
  const active = () => p.view.players.map(a => a.id);
  const select = (ids: number[]) => run(() => p.host.setNewSongsFor(ids));
  return <>
    <PageHead title={t('settings.page.game')} />
    <Box title={t('room.blind')}>
      <Range name={t('room.words')} value={index()} scale={scale} change={n => p.host.setLyricsHiding(LYRICS_HIDING[n]!)} />
      <p class="uks-note">{t(ABOUT[index()]!)}</p>
      <SwitchRow name={t('room.notes')} on={p.view.hideNotes} change={on => p.host.setHideNotes(on)} />
      <SwitchRow name={t('room.points')} on={p.view.hidePoints} change={on => p.host.setHidePoints(on)} />
    </Box>
    <Box title={t('room.play')}>
      <SwitchRow name={t('room.round')} on={p.view.speedRound} change={on => p.host.setSpeedRound(on)} />
      <SwitchRow name={t('settings.grid_lines')} on={p.view.gridLines} change={gridLines => p.host.changeSettings({ gridLines })} />
      <Row name={t('party.new_songs_for')}>
        <button type="button" class="uks-button" aria-pressed={!p.view.newSongsFor.some(n => active().includes(n)) ? 'true' : 'false'} onClick={() => select([])}>{t('party.everyone')}</button>
        <For each={p.view.players}>{player =>
          <button type="button" class="uks-button" aria-pressed={p.view.newSongsFor.includes(player.id) ? 'true' : 'false'}
            onClick={() => select(choose(p.view.newSongsFor, active(), player.id))}>{player.name}</button>}
        </For>
      </Row>
    </Box>
  </>;
}

export function Video(p: RoomPanels['video']) {
  const { t } = usePage();
  return <>
    <PageHead title={t('settings.page.video')} />
    <Box title={t('room.picture')}>
      <SwitchRow name={t('settings.reduce_effects')} hint={t('room.effects')} on={p.view.reduceEffects} change={reduceEffects => p.host.changeSettings({ reduceEffects })} />
      <SwitchRow name={t('room.theme')} hint={t('room.themeHint')} on={p.view.lightTheme} change={lightTheme => p.host.changeSettings({ lightTheme })} />
    </Box>
  </>;
}

export function Phones(p: RoomPanels['phones']) {
  const { t } = usePage();
  const run = useRun();
  const s = () => p.view.status;
  return <>
    <PageHead title={t('settings.page.phones')} />
    <Box title={t('room.service')}>
      <SwitchRow name={t('room.running')} hint={s().error ?? p.view.urls.join(' · ')} on={s().isRunning} change={on => on ? p.host.start() : p.host.stop()} />
      <SwitchRow name={t('songbook.start_app')} on={s().autoStart} change={on => p.host.setAutoStart(on)} />
      <Row name={t('room.port')} hint={s().isRunning ? t('room.port_locked') : `${PORTS.min}–${PORTS.max}`}>
        <input
          class="uks-input uks-port" type="text" inputmode="numeric" maxlength="5" autocomplete="off" aria-label={t('room.port')} value={String(s().port)} disabled={s().isRunning}
          onChange={event => {
            const port = portOf(event.currentTarget.value);
            if (port !== null && port !== s().port) run(() => p.host.setPort(port));
            else event.currentTarget.value = String(s().port);
          }}
          onKeyDown={event => {
            if (event.key === 'Enter') event.currentTarget.blur();
            else if (event.key === 'Escape') {
              event.stopPropagation();
              event.currentTarget.value = String(s().port);
              event.currentTarget.blur();
            }
          }}
        />
      </Row>
    </Box>
    <Box title={t('room.access')}>
      <SwitchRow name={t('songbook.allow_requests')} on={s().requestsOpen} change={on => p.host.setRequestsOpen(on)} />
      <SwitchRow name={t('songbook.party_pin')} on={s().pinEnabled} change={on => p.host.setPinEnabled(on)} />
      <Show when={s().pinEnabled}><Row name={s().pin}><Action name={t('songbook.new_pin')} run={() => p.host.regeneratePin()} /></Row></Show>
      <Action name={t('room.code')} disabled={!s().isRunning || !p.view.qr} run={() => p.host.setCodeFullScreen(!p.view.isCodeFullScreen)} />
    </Box>
  </>;
}

export const labels = {
  Artist: 'column_name.Artist',
  Year: 'column_name.Year',
  Language: 'column_name.Language',
  Genre: 'column_name.Genre',
  Tags: 'column_name.Tags',
  Edition: 'column_name.Edition',
  Creator: 'column_name.Creator',
  Bpm: 'column_name.Bpm',
  Rating: 'column_name.Rating',
  Source: 'column_name.Source',
  Media: 'column_name.Media',
  Plays: 'column_name.Plays',
  Ratings: 'column_name.Ratings',
  Liked: 'column_name.Liked',
  Accuracy: 'column_name.Accuracy',
} as const;

export function Songs(p: RoomPanels['songs']) {
  const run = useRun();
  const { t } = usePage();
  const busy = () => !!p.view.scanning;
  return <>
    <PageHead title={t('settings.page.songs')}>
      <Action name={t('sources.add_folder')} disabled={busy()} run={() => p.host.addSource()} />
    </PageHead>
    <Box title={t('room.folders')}>
      <For each={p.view.sources} keyed={s => s.id}>{s => <>
        <Row name={s().path} hint={s().enabled && !s().available ? t('sources.folder_not_found_drive') : t('sources.n_songs', s().songs)}>
          <Toggle name={s().path} on={s().enabled} change={on => run(() => p.host.setSourceEnabled(s().id, on))} />
          <Action name={t('room.show')} run={() => p.host.openSourceFolder(s().id)} />
          <Action name={t('sources.rescan')} disabled={busy() || !s().enabled} run={() => p.host.rescanSource(s().id)} />
          <Action name={t('room.remove')} disabled={busy()} run={() => p.host.removeSource(s().id)} />
        </Row>
      </>}</For>
      <Show when={p.view.scanning}>{scan => t('sources.scanning', scan().songs, scan().files)}</Show>
    </Box>
    <Box title={t('room.filter')} plain>
      <SwitchRow name={t('room.broken')} hint={t('room.brokenHint')} on={p.view.showBroken} change={showBroken => p.host.changeSettings({ showBroken })} />
      <SwitchRow name={t('room.blocked')} hint={t('room.blockedHint')} on={p.view.showBlacklisted} change={showBlacklisted => p.host.changeSettings({ showBlacklisted })} />
    </Box>
    <Box title={t('layout.library_columns')}>
      <div class="uks-choices"><For each={COLUMNS}>{c =>
        <button type="button" class="uks-choice" data-column={c} aria-pressed={p.view.columns.includes(c) ? 'true' : 'false'} onClick={() => run(async () => void (await p.host.changeSettings({ columns: toggle(p.view.columns, c) })))}>{t(labels[c])}</button>}
      </For></div>
    </Box>
  </>;
}
