/** The song's lines under the preview. The one being sung is marked and stays in view; a click takes the playhead there. */
import { namesOf } from '@uk/editor-model';
import { For, Show, createEffect, createMemo, createSignal, onSettled, untrack } from 'solid-js';
import { linesAt, songLines, sungOf } from '../lines.ts';
import { nameOf } from '../notices.ts';
import { say } from '../texts.ts';
import { useEditor } from './context.ts';
import { minutes } from './video-preview.tsx';

export function Lyrics() {
  const { session, state, t, theme, onFrame, focusCanvas } = useEditor();
  let list!: HTMLOListElement;
  const chart = createMemo(() => state().editor.chart);
  const lines = createMemo(() => (chart(), songLines(untrack(state).editor)));
  const [ms, setMs] = createSignal(session.playback.playheadMs);
  const now = createMemo(() => linesAt(lines(), ms()), { equals: (a, b) => a.join() === b.join() });
  const last = createMemo(() => now().at(-1) ?? -1);
  /** The one the Tab key comes to. */
  const reached = () => Math.max(0, last());
  onSettled(() => {
    const end = onFrame(() => setMs(session.playback.playheadMs));
    const resized = new ResizeObserver(() => show(untrack(last)));
    resized.observe(list);
    return () => {
      end();
      resized.disconnect();
    };
  });

  /** Only the list scrolls, and only if the line isn't wholly there. */
  function show(line: number): void {
    const row = list.children[line] as HTMLElement | undefined;
    if (!row) return void (line < 0 && (list.scrollTop = 0));
    const { offsetTop: top, offsetHeight: height } = row;
    if (top < list.scrollTop || top + height > list.scrollTop + list.clientHeight) list.scrollTop = top - (list.clientHeight - height) / 2;
  }
  createEffect(last, show);

  const names = createMemo(() => namesOf(state().editor));
  const walk = (event: KeyboardEvent) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (!step || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    const row = (event.target as HTMLElement).closest('li');
    const next = (step < 0 ? row?.previousElementSibling : row?.nextElementSibling)?.querySelector('button');
    // Not the editor's: there they move notes
    event.preventDefault();
    event.stopPropagation();
    next?.focus();
  };

  return (
    <ol
      class="uke-lyrics" aria-label={t('editor.lyrics')} ref={el => (list = el)} inert={state().record?.phase === 'recording'} onKeyDown={walk}
      onClick={event => event.detail > 0 && event.target instanceof Element && event.target.closest('button') && focusCanvas()}
    >
      <For each={lines()} keyed={false} fallback={<li class="muted">{t('editor.lyrics_none')}</li>}>
        {(line, i) => {
          const isNow = createMemo(() => now().includes(i));
          const sung = createMemo(() => (isNow() ? sungOf(line(), ms()) : 0));
          return (
            <li>
              <button
                type="button" aria-current={isNow() ? 'true' : undefined} tabindex={reached() === i ? 0 : -1}
                onClick={() => session.seek(line().startMs)}
              >
                <time>{minutes(Math.max(0, line().startMs) / 1000)}</time>
                <Show when={line().singer}>
                  {singer => (
                    <span class="uke-whose" title={singer() === 'both' ? t('editor.tones_both') : say(t, nameOf(names(), singer() === 2 ? 2 : 1))}>
                      <For each={singer() === 'both' ? [1, 2] as const : [singer() === 2 ? 2 : 1] as const}>
                        {one => <span class="uke-dot" role="img" aria-label={say(t, nameOf(names(), one))} style={{ background: theme().singers[one] }} />}
                      </For>
                    </span>
                  )}
                </Show>
                <span><i>{line().text.slice(0, sung())}</i>{line().text.slice(sung())}</span>
              </button>
            </li>
          );
        }}
      </For>
    </ol>
  );
}
