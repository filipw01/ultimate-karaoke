/** How the engine writes songs into the library: the video's height, and MP3 or Ogg. For the app's settings. */
import type { AudioFormat, SongSettings } from '@uk/engine-client';
import { Show, createSignal, onSettled } from 'solid-js';
import type { CreatorHost } from '../host.ts';
import type { Page } from '../texts.ts';
import { AroundContext, Problem, Select, createRun, useAround } from './parts.tsx';

export interface SongFormatProps {
  readonly page: Page;
  readonly host: CreatorHost;
}

export function SongFormat(props: SongFormatProps) {
  return <AroundContext value={{ page: props.page, host: props.host }}><Format /></AroundContext>;
}

/** Those the engine takes. */
const HEIGHTS = [360, 480, 720, 1080].map(height => ({ value: String(height), name: `${height}p` }));
const FORMATS = [{ value: 'mp3', name: 'MP3' }, { value: 'ogg', name: 'Ogg Vorbis' }];

function Format() {
  const { page: { t }, host } = useAround();
  const { busy, problem, run } = createRun();
  const [settings, setSettings] = createSignal<SongSettings | null>(null);
  const look = () => run(async () => {
    const now = await host.ask(engine => engine.getSongSettings());
    setSettings(() => now);
  });
  /** The folder may have been changed elsewhere in the meantime. */
  const change = (part: Partial<SongSettings>) => run(async () => {
    const before = settings();
    setSettings(now => now && { ...now, ...part });
    try {
      const now = await host.ask(async engine => engine.saveSongSettings({ ...await engine.getSongSettings(), ...part }));
      setSettings(() => now);
    } catch (error) {
      setSettings(() => before);
      throw error;
    }
  });
  onSettled(() => void look());
  return (
    <section class="ukc-search" aria-label={t('create.format')}>
      <Show
        when={settings()}
        fallback={<Show when={!busy()}><div class="ukc-row"><button type="button" class="button" onClick={() => void look()}>{t('create.again')}</button></div></Show>}
      >
        {now => (
          <>
            <Select name={t('create.format_video')} value={String(now().video_height)} choices={HEIGHTS} disabled={busy()} change={height => void change({ video_height: Number(height) })} />
            <Select name={t('create.format_audio')} value={now().audio_format} choices={FORMATS} disabled={busy()} change={format => void change({ audio_format: format as AudioFormat })} />
            <p class="small muted">{t('create.format_about')}</p>
          </>
        )}
      </Show>
      <Problem text={problem()} />
    </section>
  );
}
