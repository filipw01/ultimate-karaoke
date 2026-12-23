/** The place "Singing sessions" and the questions, in a box where the app has them: under the row, above the foot. */
import { render } from '@solidjs/web';
import { Show, createSignal } from 'solid-js';
import { FakeSessions, evening } from '../../demo/fake-sessions.ts';
import type { Sung } from '../../demo/fake-sessions.ts';
import { fill } from '../../demo/texts.ts';
import polish from '../../languages/pl.json?raw';
import type { Page, TextKey } from '../../src/texts.ts';
import type { SessionView } from '../../src/sessions-host.ts';
import { Question } from '../../src/ui/question.tsx';
import type { QuestionProps } from '../../src/ui/question.tsx';
import { SessionsPage } from '../../src/ui/sessions-page.tsx';
import type { Evening } from '../../src/ui/sessions-page.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

const pl: typeof TEXTS = JSON.parse(polish);
const [language, setLanguage] = createSignal('en');
const said: string[] = [];
const page: Page = {
  t: (key, ...args) => fill((language() === 'pl' ? pl : TEXTS)[key], args, language()), tip: text => text, failed: error => void said.push(String(error)),
};

const TITLES = [
  ['Halina Wrona i Nocna Zmiana', 'Zanim zgaśnie ostatnia lampa na Piotrkowskiej'], ['The Paper Lanterns', 'Neon River'], ['Stary Port', 'Ballada o kapitanie, który nie umiał pływać'],
  ['Mara Quill & Joe Tandy', 'Two Umbrellas'], ['Czerwone Tramwaje', 'Nie pytaj mnie o wczoraj, zapytaj mnie o jutro'],
] as const;
const PEOPLE = ['Ania', 'Tomek', 'Babcia Zosia', 'Kuba', 'Ola'];

/** `evenings` with so many songs each, the last one still open if `open`; `people` sing. */
class Evenings extends FakeSessions {
  #evenings: readonly SessionView[] = [];
  fillWith(counts: readonly number[], people: readonly string[], open: boolean) {
    const songs: Sung[] = [];
    this.#evenings = counts.map((count, i) => {
      const startedAtUtc = new Date(2026, 11, 19 - (counts.length - 1 - i) * 7, 18, 50).toISOString();
      songs.push(...evening(startedAtUtc, count, people, i + 1).map((song, n) => ({ ...song, artist: TITLES[n % 5]![0], title: TITLES[n % 5]![1] })));
      const isOpen = open && i === counts.length - 1;
      return { id: i + 1, name: null, startedAtUtc, endedAtUtc: isOpen ? null : new Date(Date.parse(startedAtUtc) + 5 * 3_600_000).toISOString(), songs: count };
    });
    this.history = songs;
  }
  override get view() {
    return {
      open: this.#evenings.find(one => one.endedAtUtc === null) ?? null, past: this.#evenings.filter(one => one.endedAtUtc !== null).reverse(),
      hasScores: this.history.length > 0, singers: [],
    };
  }
  remove(id: number) {
    this.#evenings = this.#evenings.filter(one => one.id !== id);
  }
}

const fake = new Evenings();
const [view, setView] = createSignal(fake.view);
const [chosen, choose] = createSignal<Evening | undefined>(undefined);
const [ended, setEnded] = createSignal<number | undefined>(undefined);
const [question, ask] = createSignal<Omit<QuestionProps, 'close' | 'act'> | undefined>(undefined);
const tell = (what: string) => () => void said.push(what);

render(() => (
  <div style={{ position: 'fixed', inset: '0', background: '#0d0b1a', 'font-size': 'min(1.5vw, 2.667vh)' }}>
    <div id="place" style={{ position: 'absolute', left: '3em', right: '3em', top: '5em', bottom: '4.5em' }}>
      <SessionsPage
        page={page} view={view()} host={fake} evening={chosen()} choose={now => (said.push(`choose ${now}`), void choose(now))} ended={ended()}
        done={tell('done')} askEnd={tell('askEnd')} askRemove={id => void said.push(`askRemove ${id}`)} toSongs={tell('songs')}
      />
    </div>
    <Show when={question()}>{asked => <Question {...asked()} close={() => (said.push('no'), void ask(undefined))} act={tell('yes')} />}</Show>
  </div>
), document.getElementById('app')!);

globalThis.test = {
  PEOPLE, setLanguage, setEnded, choose, ask, said: () => said.splice(0),
  fill: (counts: readonly number[], people: readonly string[], open: boolean) => {
    fake.fillWith(counts, people, open);
    setView(() => fake.view);
  },
  remove: (id: number) => {
    fake.remove(id);
    setView(() => fake.view);
  },
};
globalThis.ready = true;
