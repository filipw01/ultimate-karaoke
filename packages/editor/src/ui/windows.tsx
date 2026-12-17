/** The windows over the editor. */
import { chartText, fixSpaces, namesOf, noteCounts } from '@uk/editor-model';
import type { WhoseNotes } from '@uk/editor-model';
import type { LyricsMatch } from '@uk/engine-client';
import { For, Match, Show, Switch, createSignal, onSettled } from 'solid-js';
import { HELP, LEGEND, keyLabel, lookOf } from '../help.ts';
import { nameOf } from '../notices.ts';
import { say } from '../texts.ts';
import { TOOL_GROUPS } from '../tools.ts';
import { useEditor } from './context.ts';
import { Dialog } from './controls.tsx';
import { FilesWindow } from './files.tsx';
import { BackupsWindow, DuetWindow, TagsWindow, UsdbWindow } from './song.tsx';
import { LowBpmWindow, TapWindow } from './timing.tsx';

export function Windows(props: { leaveAnyway: () => void }) {
  const { state } = useEditor();
  return (
    <Switch>
      <Match when={state().window === 'text'}><TextWindow /></Match>
      <Match when={state().window === 'notes'}><NotesWindow /></Match>
      <Match when={state().window === 'selectAll'}><SelectAllWindow /></Match>
      <Match when={state().window === 'fixSpaces'}><FixSpacesWindow /></Match>
      <Match when={state().window === 'help'}><HelpWindow /></Match>
      <Match when={state().window === 'layout'}><LayoutWindow /></Match>
      <Match when={state().window === 'tap'}><TapWindow /></Match>
      <Match when={state().window === 'lowBpm'}><LowBpmWindow /></Match>
      <Match when={state().window === 'duet'}><DuetWindow /></Match>
      <Match when={state().window === 'tags'}><TagsWindow /></Match>
      <Match when={state().window === 'backups'}><BackupsWindow /></Match>
      <Match when={state().window === 'files'}><FilesWindow /></Match>
      <Match when={state().window === 'usdb'}><UsdbWindow /></Match>
      <Match when={state().window === 'notSaved'}><NotSavedWindow leave={() => props.leaveAnyway()} /></Match>
    </Switch>
  );
}

/** Asked for and found, if LRCLIB has the lyrics under another name. */
const otherLyrics = (match: LyricsMatch | null): [string, string] | null =>
  (match && !(match.same_artist && match.same_title) ? [`${match.asked.artist} – ${match.asked.title}`, `${match.found.artist} – ${match.found.title}`] : null);

function TextWindow() {
  const { session, state, t } = useEditor();
  const before = chartText(session.stage.editor);
  const [text, setText] = createSignal(before);
  const [busy, setBusy] = createSignal(false);
  let field!: HTMLTextAreaElement;
  onSettled(() => field.setSelectionRange(0, 0));
  const apply = async () => {
    setBusy(true);
    await session.applyText(text());
    setBusy(false);
  };
  return (
    <Dialog title={t('editor.text')} class="uke-wide" keep={text() !== before} close={() => session.openWindow(null)}>
      <p class="small muted">{t('editor.text_hint')}</p>
      <Show when={otherLyrics(state().lyrics)}>{names => <p class="small uke-doubt">{t('editor.lyrics_match', ...names())}</p>}</Show>
      <textarea
        ref={el => (field = el)} class="text uke-code" data-first spellcheck={false} aria-label={t('editor.text')} value={text()}
        onInput={event => setText(event.currentTarget.value)}
      />
      <div class="uke-actions">
        <button type="button" class="button plain" onClick={() => session.openWindow(null)}>{t('editor.cancel')}</button>
        <button type="button" class="button go" disabled={busy()} onClick={() => void apply()}>{t('editor.apply')}</button>
      </div>
    </Dialog>
  );
}

function NotesWindow() {
  const { session, t } = useEditor();
  const [text, setText] = createSignal(session.stage.editor.sessionNotes);
  return (
    <Dialog title={t('editor.notes')} close={() => session.openWindow(null)}>
      <p class="small muted">{t('editor.notes_hint')}</p>
      <textarea
        class="text uke-notes" data-first aria-label={t('editor.notes')} value={text()}
        onInput={event => {
          setText(event.currentTarget.value);
          session.writeNotes(event.currentTarget.value);
        }}
      />
    </Dialog>
  );
}

function SelectAllWindow() {
  const { session, state, t } = useEditor();
  const names = () => namesOf(state().editor);
  const active = () => state().editor.activeSinger;
  const other = () => (active() === 1 ? 2 : 1);
  const counts = () => noteCounts(state().editor);
  const choices = () => [
    ['active', say(t, nameOf(names(), active())), counts()[active()]], ['other', say(t, nameOf(names(), other())), counts()[other()]],
    ['linked', t('editor.select_all_linked'), counts().both],
  ] as const satisfies readonly (readonly [keyof WhoseNotes, string, number])[];
  const nothing = () => !Object.values(state().whose).includes(true);
  return (
    <Dialog title={t('editor.select_all')} close={() => session.openWindow(null)}>
      <p class="small muted">{t('editor.select_all_hint')}</p>
      <For each={choices()} keyed={false}>
        {choice => (
          <label class="uke-check">
            <input
              type="checkbox" checked={state().whose[choice()[0]]}
              onChange={event => session.setWhose({ ...state().whose, [choice()[0]]: event.currentTarget.checked })}
            />
            {choice()[1]} <span class="muted">{choice()[2]}</span>
          </label>
        )}
      </For>
      <div class="uke-actions">
        <button type="button" class="button plain" onClick={() => session.openWindow(null)}>{t('editor.cancel')}</button>
        <button type="button" class="button go" disabled={nothing()} onClick={() => session.applySelectAll(state().whose)}>{t('editor.select_all')}</button>
      </div>
    </Dialog>
  );
}

const EXAMPLE = { before: ['You', ' make', ' me', ' feel'], after: ['You ', 'make ', 'me ', 'feel'] } as const;

function FixSpacesWindow() {
  const { session, t } = useEditor();
  const row = (title: string, syllables: readonly string[]) => (
    <div class="uke-example">
      <span class="small muted">{title}</span>
      <For each={syllables}>{text => <code>{text.replace(' ', '·')}</code>}</For>
    </div>
  );
  return (
    <Dialog title={t('editor.fix_spaces')} close={() => session.openWindow(null)}>
      <p>{t('editor.fix_spaces_hint')}</p>
      {row(t('editor.fix_spaces_before'), EXAMPLE.before)}
      {row(t('editor.fix_spaces_after'), EXAMPLE.after)}
      <div class="uke-actions">
        <button type="button" class="button plain" onClick={() => session.openWindow(null)}>{t('editor.cancel')}</button>
        <button
          type="button" class="button go" data-first
          onClick={() => {
            session.openWindow(null);
            session.change(fixSpaces);
          }}
        >
          {t('editor.fix_spaces')}
        </button>
      </div>
    </Dialog>
  );
}

function HelpWindow() {
  const { session, t, mac, theme } = useEditor();
  const keys = (names: readonly string[], mouse: string) =>
    names.map(name => keyLabel(name, t, mac)).join(' ') + (mouse && names.length ? ' + ' : '') + mouse;
  return (
    <Dialog title={t('editor.help')} class="uke-wide" close={() => session.openWindow(null)}>
      <div class="uke-help">
        <For each={HELP}>
          {group => (
            <section>
              <h2 class="label">{t(group.title)}</h2>
              <For each={group.rows}>
                {row => <div class="uke-help-row"><span>{t(row.text)}</span><kbd>{keys(row.keys, row.mouse ? t(row.mouse) : '')}</kbd></div>}
              </For>
            </section>
          )}
        </For>
        <section>
          <h2 class="label">{t('editor.help_colours')}</h2>
          <For each={LEGEND}>
            {({ look, text }) => (
              <div class="uke-legend">
                <i style={{ background: lookOf(look, theme()).inside, 'border-color': lookOf(look, theme()).around }} />{t(text)}
              </div>
            )}
          </For>
        </section>
      </div>
    </Dialog>
  );
}

function LayoutWindow() {
  const { session, state, t } = useEditor();
  return (
    <Dialog title={t('editor.layout')} class="uke-narrow" close={() => session.openWindow(null)}>
      <p class="small muted">{t('editor.layout_hint')}</p>
      <For each={TOOL_GROUPS}>
        {group => (
          <section>
            <h2 class="label">{t(group.title)}</h2>
            <For each={group.tools}>
              {tool => (
                <div class="setting">
                  <span>{t(tool.name)}</span>
                  <button
                    type="button" class="toggle" role="switch" aria-label={t(tool.name)} aria-checked={state().hidden.has(tool.id) ? 'false' : 'true'}
                    onClick={() => session.toggleTool(tool.id)}
                  />
                </div>
              )}
            </For>
          </section>
        )}
      </For>
      <div class="uke-actions">
        <button type="button" class="button" disabled={!state().hidden.size} onClick={() => session.showAllTools()}>{t('editor.layout_all')}</button>
      </div>
    </Dialog>
  );
}

function NotSavedWindow(props: { leave: () => void }) {
  const { session, t } = useEditor();
  return (
    <Dialog title={t('editor.leave_title')} close={() => session.openWindow(null)}>
      <p>{t('editor.leave_text')}</p>
      <div class="uke-actions">
        <button type="button" class="button stop" onClick={() => props.leave()}>{t('editor.leave')}</button>
        <button type="button" class="button" data-first onClick={() => session.openWindow(null)}>{t('editor.cancel')}</button>
      </div>
    </Dialog>
  );
}
