import type { ChartNote } from '@uk/chart';
import { cleanSyllable } from '@uk/chart';
import { pitchName } from '@uk/editor-view';
import { For, Match, Show, Switch, createEffect, createMemo, createSignal, onSettled } from 'solid-js';
import { keyLabel } from '../help.ts';
import { NOTE_TYPES, setType } from '../menus.ts';
import type { MenuEntry, MenuPart } from '../menus.ts';
import { say } from '../texts.ts';
import { useEditor } from './context.ts';

const MARGIN = 8;

/** The menu of what was clicked: what is in it comes from `menus.ts`. */
export function ContextMenu() {
  const { session, state, t, focusCanvas } = useEditor();
  let box!: HTMLDivElement;
  const menu = createMemo(() => (state().menu, state().editor, session.menu()));
  // Beside the pointer, but inside the canvas
  createEffect(() => [state().menu?.at, menu()?.parts.length] as const, ([at]) => {
    if (!at) return;
    const { clientWidth, clientHeight } = box.offsetParent ?? box;
    box.style.left = `${Math.max(MARGIN, Math.min(at.x + 4, clientWidth - box.offsetWidth - MARGIN))}px`;
    box.style.top = `${Math.max(MARGIN, Math.min(at.y + 12, clientHeight - box.offsetHeight - MARGIN))}px`;
  });
  onSettled(() => focusCanvas);
  return (
    <div ref={el => (box = el)} class="menu uke-menu" role="menu">
      <Show when={menu()?.title}>{title => <div class="uke-menu-title small muted">{say(t, title())}</div>}</Show>
      <For each={menu()?.parts ?? []} keyed={false}>
        {(part, i) => (
          <>
            <Show when={i > 0}><hr /></Show>
            <Part part={part()} />
          </>
        )}
      </For>
    </div>
  );
}

const partOf = <K extends MenuPart['kind']>(part: MenuPart, kind: K) =>
  (part.kind === kind ? part as Extract<MenuPart, { kind: K }> : undefined);

function Part(props: { part: MenuPart }) {
  const { session, t } = useEditor();
  return (
    <Switch>
      <Match when={partOf(props.part, 'entries')}>
        {part => <For each={part().entries} keyed={false}>{entry => <Entry entry={entry()} />}</For>}
      </Match>
      <Match when={partOf(props.part, 'hint')}>{part => <div class="uke-menu-hint small muted">{say(t, part().text)}</div>}</Match>
      <Match when={partOf(props.part, 'text')}>{part => <Syllable note={part().note} />}</Match>
      <Match when={partOf(props.part, 'types')}>
        {part => (
          <div class="segments uke-types" role="group" aria-label={t('editor.note_type')}>
            <For each={NOTE_TYPES}>
              {({ type, sign, name }) => (
                <button
                  type="button" title={t(name)} aria-label={t(name)} aria-pressed={part().type === type ? 'true' : 'false'}
                  onClick={() => session.act(setType(type))}
                >
                  {sign}
                </button>
              )}
            </For>
          </div>
        )}
      </Match>
    </Switch>
  );
}

function Entry(props: { entry: MenuEntry }) {
  const { session, t, mac } = useEditor();
  return (
    <button
      type="button" role="menuitem" class={{ 'uke-danger': !!props.entry.danger }} disabled={props.entry.disabled}
      onClick={() => session.act(props.entry.action)}
    >
      {say(t, props.entry.text)}
      <Show when={props.entry.hint}>{hint => <span class="small muted">{say(t, hint())}</span>}</Show>
      <Show when={props.entry.keys}>{keys => <kbd>{keyLabel(keys(), t, mac)}</kbd>}</Show>
    </button>
  );
}

/** The note's text. A space shows as a dot: at the end it ends the word. */
function Syllable(props: { note: ChartNote }) {
  const { session, state, t } = useEditor();
  let field!: HTMLInputElement;
  const [text, setText] = createSignal(() => props.note.syllable);
  onSettled(() => {
    if (!state().menu?.typing) return;
    field.focus();
    field.select();
  });
  return (
    <div class="uke-syllable">
      <div class="uke-field">
        <div aria-hidden="true">{[...text()].map(c => (c === ' ' ? <span class="uke-space">·</span> : c))}</div>
        <input
          ref={el => (field = el)}
          class="text"
          type="text"
          data-keys="menuText"
          aria-label={t('editor.syllable')}
          placeholder={t('editor.syllable')}
          value={text()}
          onInput={event => {
            setText(cleanSyllable(event.currentTarget.value));
            session.typeText(event.currentTarget.value);
          }}
        />
      </div>
      <span class="muted">{pitchName(props.note.pitch)}</span>
      <label class="uke-check small">
        <input type="checkbox" checked={props.note.syllable.endsWith(' ')} onChange={event => session.setWordEnd(event.currentTarget.checked)} />
        {t('editor.word_end')}
      </label>
    </div>
  );
}
