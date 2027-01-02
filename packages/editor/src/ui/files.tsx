/** The song's folder: where it is, its video and its pictures. */
import type { YouTubeVideo } from '@uk/engine-client';
import { For, Show, createEffect, createMemo, createSignal, onSettled } from 'solid-js';
import type { Picture, SongFiles } from '../song.ts';
import { useEditor } from './context.ts';
import { youTubeId } from '../youtube.ts';
import { Dialog, Tool } from './controls.tsx';
import { VideoPreviewer, minutes } from './video-preview.tsx';
import type { Previewed } from './video-preview.tsx';

export function FilesWindow() {
  const { session, state, t, videoPreview } = useEditor();
  const [previewed, setPreviewed] = createSignal<Previewed | null>(null);
  return (
    <Dialog
      title={t('editor.files')} class="uke-song-files" close={() => session.openWindow(null)}
      above={(
        <Show when={videoPreview && previewed()} keyed>
          {video => (
            <VideoPreviewer
              video={video} host={videoPreview!} t={t} close={() => setPreviewed(null)}
              starts={() => {
                if (session.state.playing) session.togglePlayback();
              }}
            />
          )}
        </Show>
      )}
    >
      <Show when={state().files} fallback={<p class="muted">{t('editor.loading')}</p>}>
        {files => (
          <>
            <p class={['small', 'uke-path', { 'uke-danger': !!files().output.error }]}>
              {files().output.error ?? files().output.path ?? t('editor.files_none')}
            </p>
            <Show when={files().output.saving}><p class="small muted" role="status">{t('editor.folder_saving')}</p></Show>
            <Video files={files()} previewed={previewed()} preview={video => setPreviewed(() => video)} />
            <div class="uke-pictures">
              <Artwork picture="cover" width={480} height={480} name={t('editor.cover')} />
              <Artwork picture="background" width={1920} height={1080} name={t('editor.background')} />
            </div>
          </>
        )}
      </Show>
    </Dialog>
  );
}

function Video(props: { files: SongFiles; previewed: Previewed | null; preview: (video: Previewed | null) => void }) {
  const { session, state, t, videoPreview } = useEditor();
  const stored = session.state.files!.output;
  const { song } = session.state.editor;
  const [include, setInclude] = createSignal(stored.include_video);
  const [url, setUrl] = createSignal(stored.video_url);
  const [gap, setGap] = createSignal(String(stored.video_gap));
  const [query, setQuery] = createSignal(`${song.artist} ${song.title}`);
  const [found, setFound] = createSignal<readonly YouTubeVideo[] | null>(null);
  const gapSec = () => Number(gap().replace(',', '.') || 0);
  const changed = () => {
    const { include_video, video_url, video_gap } = props.files.output;
    return include() !== include_video || url().trim() !== video_url || gapSec() !== video_gap;
  };
  /** Plays it above, or ends that. */
  const PreviewButton = (its: { id: string | null; title: string }) => {
    const isOn = () => its.id !== null && props.previewed?.id === its.id;
    const name = () => (isOn() ? t('editor.video_preview_close') : t('editor.video_preview'));
    return (
      <Show when={videoPreview}>
        <Tool
          name={`${name()}: ${its.title || its.id || ''}`} icon={isOn() ? 'close' : 'play'} on={isOn()} disabled={!its.id}
          onClick={() => its.id && props.preview(isOn() ? null : { id: its.id, title: its.title || url().trim() })}
        />
      </Show>
    );
  };
  return (
    <section class="uke-form uke-section">
      <div class="setting">
        <span>{t('editor.video_include')}</span>
        <button
          type="button" class="toggle" role="switch" aria-label={t('editor.video_include')} aria-checked={include() ? 'true' : 'false'}
          onClick={() => {
            setInclude(!include());
            props.preview(null);
          }}
        />
      </div>
      <Show when={props.files.output.video_status}>{status => <p class="small muted">{status()}</p>}</Show>
      <Show when={include()}>
        <div class="uke-inline">
          <label class="uke-labelled">
            <span class="small muted">{t('editor.video_url')}</span>
            <input type="text" class="text" placeholder={t('editor.video_auto')} value={url()} onInput={event => setUrl(event.currentTarget.value)} />
          </label>
          <PreviewButton id={youTubeId(url())} title="" />
        </div>
        <form
          class="uke-lookup"
          onSubmit={event => {
            event.preventDefault();
            if (query().trim()) void session.song.searchVideos(query()).then(videos => videos && setFound(() => videos));
          }}
        >
          <input type="text" class="text" aria-label={t('editor.video_search')} value={query()} onInput={event => setQuery(event.currentTarget.value)} />
          <button type="submit" class="button" disabled={state().busy}>{t('editor.video_search')}</button>
        </form>
        <Show when={found()}>
          {videos => (
            <div class="uke-rows">
              <Show when={!videos().length}><p class="muted">{t('editor.video_none')}</p></Show>
              <For each={videos()}>
                {video => (
                  <div class="uke-entry">
                    <Show when={video.thumbnail}>{picture => <img class="uke-thumb" src={picture()} alt="" loading="lazy" />}</Show>
                    <PreviewButton id={youTubeId(video.url)} title={video.title} />
                    <span>
                      <div class="ellipsis">{video.title}</div>
                      <div class="small muted ellipsis">{[video.channel, video.duration && minutes(video.duration)].filter(Boolean).join(' · ')}</div>
                    </span>
                    <button
                      type="button" class="button plain"
                      onClick={() => {
                        setUrl(video.url);
                        setFound(null);
                        props.preview(null);
                      }}
                    >
                      {t('editor.usdb_use')}
                    </button>
                  </div>
                )}
              </For>
            </div>
          )}
        </Show>
        <label class="uke-labelled">
          <span class="small muted">{t('editor.video_gap')}</span>
          <input type="text" inputmode="decimal" class="text uke-number" value={gap()} onInput={event => setGap(event.currentTarget.value)} />
        </label>
      </Show>
      <div class="uke-actions">
        <button
          type="button" class="button go" disabled={state().busy || !changed() || !Number.isFinite(gapSec())}
          onClick={() => void session.song.saveVideo({ include: include(), url: url(), gapSec: gapSec() })}
        >
          {t('editor.save')}
        </button>
      </div>
    </section>
  );
}

/** A picture of the song. A new one is cut to the size the games want. */
function Artwork(props: { picture: Picture; name: string; width: number; height: number }) {
  const { session, state, t } = useEditor();
  const [image, setImage] = createSignal<ImageBitmap | null>(null);
  const [zoom, setZoom] = createSignal(1);
  const [across, setAcross] = createSignal(0);
  const [down, setDown] = createSignal(0);
  const address = createMemo(() => (state().files, session.song.picture(props.picture)));
  let canvas!: HTMLCanvasElement;
  let opened: ImageBitmap | null = null;
  const take = (next: ImageBitmap | null) => {
    opened?.close();
    opened = next;
    setZoom(1);
    setAcross(0);
    setDown(0);
    setImage(() => next);
  };
  onSettled(() => () => opened?.close());
  const choose = async (input: HTMLInputElement) => {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const next = await createImageBitmap(file).catch(() => null);
    if (next) take(next);
    else session.tell('editor.picture_bad');
  };
  createEffect(() => [image(), zoom(), across(), down(), props.width, props.height] as const, ([picture, size, x, y, width, height]) => {
    if (!picture) return;
    canvas.width = width;
    canvas.height = height;
    const scale = Math.max(width / picture.width, height / picture.height) * size;
    const [drawnWidth, drawnHeight] = [picture.width * scale, picture.height * scale];
    canvas.getContext('2d')!.drawImage(
      picture, (width - drawnWidth) * (1 + x / 100) / 2, (height - drawnHeight) * (1 + y / 100) / 2, drawnWidth, drawnHeight,
    );
  });
  const store = () => canvas.toBlob(blob => {
    if (blob) void session.song.setPicture(props.picture, blob).then(done => done && take(null));
  }, 'image/jpeg', 0.9);
  const slider = (name: string, min: number, max: number, step: number, value: () => number, set: (value: number) => void) => (
    <label class="uke-labelled">
      <span class="small muted">{name}</span>
      <input type="range" min={min} max={max} step={step} value={value()} onInput={event => set(event.currentTarget.valueAsNumber)} />
    </label>
  );
  return (
    <section class="uke-form uke-section">
      <span class="label">{props.name}</span>
      <Show
        when={image()}
        fallback={(
          <>
            <div class="uke-picture" style={{ 'aspect-ratio': `${props.width} / ${props.height}` }}>
              <Show when={address()}>{url => <img src={url()} alt={props.name} />}</Show>
            </div>
            <div class="uke-actions">
              <Show when={address()}>
                <Tool
                  name={`${props.name}: ${t('editor.delete')}`} icon="remove" disabled={state().busy}
                  onClick={() => void session.song.setPicture(props.picture, null)}
                />
              </Show>
              <label class="button uke-choose">
                {t('editor.picture_choose')}
                <input type="file" accept="image/*" disabled={state().busy} onChange={event => void choose(event.currentTarget)} />
              </label>
            </div>
          </>
        )}
      >
        <canvas class="uke-picture" ref={el => (canvas = el)} />
        {slider(t('editor.zoom'), 1, 4, 0.05, zoom, setZoom)}
        {slider(t('editor.picture_across'), -100, 100, 1, across, setAcross)}
        {slider(t('editor.picture_down'), -100, 100, 1, down, setDown)}
        <div class="uke-actions">
          <button type="button" class="button plain" disabled={state().busy} onClick={() => take(null)}>{t('editor.cancel')}</button>
          <button type="button" class="button go" disabled={state().busy} onClick={store}>{t('editor.picture_save')}</button>
        </div>
      </Show>
    </section>
  );
}
