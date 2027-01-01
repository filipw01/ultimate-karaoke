import { DEFAULT_THEME, LIGHT_THEME } from '@uk/editor-view';
import type { Theme } from '@uk/editor-view';
import { Show, createSignal, onSettled, untrack } from 'solid-js';
import type { EditorSound } from '../audio.ts';
import type { EditorEngine } from '../engine.ts';
import type { Direction, EditorHost } from '../host.ts';
import { errorText } from '../desk.ts';
import { openSession } from '../session.ts';
import type { Focus, Session } from '../session.ts';
import type { Translate } from '../texts.ts';
import { Context } from './context.ts';
import type { EditorContext } from './context.ts';
import { DownloadDialog } from './downloads.tsx';
import { Roll } from './roll.tsx';
import { Toast } from './toast.tsx';
import { Inspector } from './inspector.tsx';
import { Preview } from './preview.tsx';
import { UsdbOffer } from './song.tsx';
import { Toolbar } from './toolbar.tsx';
import { Windows } from './windows.tsx';

export interface EditorProps {
  /** The engine's id of the song. Another one opens the other song; save the first before (`EditorHandle`). */
  readonly session: string;
  readonly engine: EditorEngine;
  readonly audio: EditorSound;
  readonly host: EditorHost;
  readonly t: Translate;
  /** The language `t` answers in, as "de": for dates and the names of languages. Left out: the system's. */
  readonly language?: string;
  /** The colours and fonts of the piano roll. */
  readonly theme?: Theme;
  /** Gets the open song, and null when it is closed. */
  readonly handle?: (handle: EditorHandle | null) => void;
}

export interface EditorHandle {
  /** Saves what isn't saved, before the app quits. false: that failed, the user has been told. */
  save(): Promise<boolean>;
  /** The engine changed the song: it is read again. Save before. false: that failed, the user has been told. */
  reload(): Promise<boolean>;
}

/** The whole editor for one song. It fills its parent. */
export function Editor(props: EditorProps) {
  return <Show when={props.session} keyed>{id => <Song {...props} session={id} />}</Show>;
}

function Song(props: EditorProps) {
  const [session, setSession] = createSignal<Session | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  let closed = false;
  let opened: Session | null = null;

  const load = async () => {
    setError(null);
    try {
      opened = await openSession({ id: props.session, engine: props.engine, audio: props.audio, host: props.host });
      if (closed) return void opened.close({ anyway: true });
      setSession(() => opened);
      props.handle?.({ save: () => (opened!.endLyric(), opened!.save()), reload: () => opened!.reload() });
    } catch (reason) {
      if (!closed) setError(errorText(reason));
    }
  };
  onSettled(() => {
    void load();
    return () => {
      closed = true;
      props.handle?.(null);
      void opened?.close({ anyway: true });
    };
  });
  return (
    <div class="uk-editor">
      <Show
        when={session()}
        fallback={(
          <div class="uke-waiting">
            <Show when={error()} fallback={<p class="muted">{props.t('editor.loading')}</p>}>
              {text => (
                <>
                  <p>{props.t('editor.load_failed', text())}</p>
                  <div class="uke-actions">
                    <button type="button" class="button plain" onClick={() => props.host.close()}>{props.t('editor.back')}</button>
                    <button type="button" class="button" onClick={() => void load()}>{props.t('editor.try_again')}</button>
                  </div>
                </>
              )}
            </Show>
          </div>
        )}
        keyed
      >
        {open => <Open {...props} open={open} />}
      </Show>
    </div>
  );
}

function Open(props: EditorProps & { open: Session }) {
  // The component is made anew for another one
  const session = untrackedSession(props);
  // A page that is dark around a light editor says so in data-work-theme
  const palette = () => {
    const { theme, workTheme } = document.documentElement.dataset;
    return (workTheme ?? theme) === 'light' ? LIGHT_THEME : DEFAULT_THEME;
  };
  const [colors, setColors] = createSignal(palette());
  onSettled(() => {
    const observer = new MutationObserver(() => setColors(palette()));
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'data-work-theme'] });
    return () => observer.disconnect();
  });
  const [state, setState] = createSignal(session.state);
  const frames = new Set<() => void>();
  let canvas!: HTMLCanvasElement;
  const focusCanvas = () => canvas.focus({ preventScroll: true });

  let leaveTo: Direction | undefined;
  const gone = () => (leaveTo ? props.host.openSong!(leaveTo) : props.host.close());

  const context: EditorContext = {
    session, state, t: (key, ...args) => props.t(key, ...args), theme: () => props.theme ?? colors(),
    locale: () => props.language ?? navigator.language,
    mac: /mac/i.test(navigator.platform), focusCanvas,
    leave: to => {
      leaveTo = to;
      void session.close().then(closed => (closed ? gone() : session.openWindow('notSaved')));
    },
    neighbours: () => (props.host.openSong && props.host.neighbours?.()) || null,
    processAgain: untrack(() => props.host.processAgain) ? () => void session.save().then(saved => saved && props.host.processAgain!()) : null,
    videoPreview: untrack(() => props.host.videoPreview) ?? null,
    songVideo: () => props.host.songVideo?.() ?? [],
    onFrame: listener => {
      frames.add(listener);
      return () => frames.delete(listener);
    },
  };

  onSettled(() => {
    const end = session.onState(() => setState(() => session.state));
    setState(() => session.state);
    const keys = (event: KeyboardEvent) => {
      // A window of the app is over the editor
      if (event.defaultPrevented || (!session.state.window && document.querySelector('dialog[open]'))) return;
      if (session.keyDown(event, focusOf(event.target))) event.preventDefault();
    };
    addEventListener('keydown', keys);
    focusCanvas();
    return () => {
      end();
      removeEventListener('keydown', keys);
    };
  });
  return (
    <Context value={context}>
      {/* A tool pressed with the pointer gives the keyboard back, so Space plays and doesn't press it again */}
      <div
        class="uke-top"
        inert={state().record?.phase === 'recording'}
        onClick={event => event.detail > 0 && event.target instanceof Element && event.target.closest('button') && !session.state.window
          && !session.state.find && focusCanvas()}
        onPointerUp={event => event.target instanceof HTMLInputElement && event.target.type === 'range' && focusCanvas()}
      >
        <Toolbar />
      </div>
      <Roll canvas={element => (canvas = element)} onFrame={() => frames.forEach(run => run())} />
      {/* What USDB has asks for an answer, also where the inspector is closed */}
      <Show when={state().panels.preview || state().panels.inspector || state().offered.length > 0}>
        <div class="uke-side">
          <Show when={state().panels.preview}><Preview /></Show>
          <Show when={state().offered.length}><UsdbOffer /></Show>
          <Show when={state().panels.inspector}><Inspector /></Show>
        </div>
      </Show>
      <Windows leaveAnyway={() => void session.close({ anyway: true }).then(gone)} />
      <DownloadDialog downloads={session.downloads} t={context.t} language={props.language} />
      <Show when={!state().window}><Toast /></Show>
    </Context>
  );
}

const untrackedSession = (props: { open: Session }): Session => props.open;

/** What has the keyboard. */
function focusOf(target: EventTarget | null): Focus {
  if (!(target instanceof HTMLElement)) return 'page';
  const { keys } = target.dataset;
  if (keys === 'find' || keys === 'menuText' || keys === 'lyric') return keys;
  if (target instanceof HTMLInputElement) return target.type === 'range' ? 'slider' : target.type === 'checkbox' ? 'button' : 'text';
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement || target.isContentEditable) return 'text';
  return target instanceof HTMLButtonElement ? 'button' : 'page';
}
