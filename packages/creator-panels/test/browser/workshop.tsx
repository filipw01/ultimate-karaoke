/** The Workshop's page as the app would fill it. `test.show` puts it on the page, `test.said()` tells what was pressed. */
import { render } from '@solidjs/web';
import { createSignal } from 'solid-js';
import { fades } from '../../../sofa/src/ui/fades.ts';
import type { PageAction, PageGroup, PageJob, WorkshopPageProps } from '../../src/index.ts';
import { WorkshopPage } from '../../src/index.ts';

declare global {
  var ready: boolean;
  var test: unknown;
}

type Scene = 'busy' | 'empty' | 'many' | 'fixing';
const [scene, setScene] = createSignal<Scene>('busy', { ownedWrite: true });
const [language, setLanguage] = createSignal<'en' | 'pl'>('en', { ownedWrite: true });
const [light, setLight] = createSignal(false, { ownedWrite: true });
const [percent, setPercent] = createSignal(60, { ownedWrite: true });
const said: string[] = [];
const T = (en: string, pl: string) => (language() === 'en' ? en : pl);
const act = (id: string, label: string, more: Partial<PageAction> = {}): PageAction => ({ id, label, run: () => void said.push(id), ...more });
const out = (id: string) => act(`remove-${id}`, T('Remove from the list', 'Usuń z listy'), { round: true, icon: 'close' });

const jobs = (): Record<PageGroup['kind'], PageJob[]> => {
  const running: PageJob = {
    id: 'now', name: 'Zielone światło dla spóźnionych · Poranny Autobus', detail: T(`Melody · ${percent()} % · started by Kuba’s phone`, `Melodia · ${percent()} % · z telefonu: Kuba`), tag: '3 min',
    progress: { step: 3, count: 8, percent: percent() }, actions: [],
  };
  const refused: PageJob = {
    id: 'refused', name: 'Copper Sky · Glass Orchard', tone: 'wait',
    detail: T('YouTube is not letting songs through right now. Asking again by itself at 21:40.', 'YouTube na razie nie przepuszcza piosenek. Kolejna próba sama o 21:40.'),
    actions: [act('ask-now', T('Ask now', 'Spróbuj teraz')), out('refused')],
  };
  const bad = (id: string, name: string, detail: string, primary = false): PageJob => ({ id, name, detail, tone: 'bad', actions: [act(`fix-${id}`, T('Fix', 'Napraw'), { primary }), out(id)] });
  const next: PageJob = { id: 'next', name: 'Harbour Lights Again · Stary Port', detail: T('Next in line', 'Następna w kolejce'), actions: [out('next')] };
  const done: PageJob = {
    id: 'done', name: 'Two Umbrellas · Mara Quill & Joe Tandy', detail: T('Worth a look: lines 14 and 22', 'Do sprawdzenia: wersy 14 i 22'),
    actions: [act('edit-done', T('Open in the editor', 'Otwórz w edytorze')), out('done')],
  };
  const times = (job: PageJob, n: number) => Array.from({ length: n }, (_, i) => ({ ...job, id: job.id + i }));
  const attention = [
    bad('adults', 'Red Balcony · Saint Avenue', T('YouTube shows this video only to signed-in adults. Choose another one.', 'YouTube pokazuje ten film tylko zalogowanym dorosłym. Wybierz inny.'), true),
    bad('words', 'Kołysanka z trzeciego piętra · Kwartet Żółć', T('No lyrics were found.', 'Nie znaleziono tekstu.')),
  ];
  if (scene() === 'empty') return { running: [], attention: [], queued: [], done: [] };
  if (scene() !== 'many') return { running: [running, refused], attention, queued: [next], done: [done] };
  const long = 'Taki długi tytuł, że nie mieści się w jednym wierszu (wersja akustyczna z koncertu) · Maksymilian z Nowego Dworu i Orkiestra Dęta Ochotniczej Straży Pożarnej';
  return { running: [{ ...running, name: long }, refused], attention: [{ ...attention[0]!, name: long }, ...times(attention[1]!, 6)], queued: times(next, 9), done: [{ ...done, name: long }, ...times(done, 12)] };
};

const groups = (): PageGroup[] => {
  const { running, attention, queued, done } = jobs();
  const all: PageGroup[] = [
    {
      kind: 'running', title: T('Being made', 'W toku'), jobs: running, actions: running.length ? [act('pause', T('Pause', 'Wstrzymaj'))] : [],
      ...(!running.length && { notice: T('Nothing is being made.', 'Nic się teraz nie tworzy.') }),
    },
    { kind: 'attention', title: `${T('Needs you', 'Wymaga uwagi')} · ${attention.length}`, jobs: attention, actions: [act('fix-all', T('Fix all', 'Napraw wszystkie'))] },
    { kind: 'queued', title: `${T('Waiting', 'Czekają')} · ${queued.length}`, jobs: queued, actions: [] },
    { kind: 'done', title: `${T('Ready', 'Gotowe')} · ${done.length}`, jobs: done, actions: [act('clear', T('Clear', 'Wyczyść'))] },
  ];
  return all.filter(group => group.kind === 'running' || group.jobs.length);
};

const page = (): WorkshopPageProps => ({
  title: T('Workshop', 'Warsztat'),
  light: light(),
  groups: groups(),
  make: {
    title: T('Make a song', 'Stwórz piosenkę'),
    about: T('A YouTube link or search, audio files, or a song of the library once more. Files can be dropped on the window.', 'Link lub szukanie w YouTube, pliki audio albo ponownie piosenka z biblioteki. Pliki można upuścić na okno.'),
    actions: [act('add', T('Add songs', 'Dodaj piosenki'), { primary: true }), act('own', T('From my own files', 'Z moich plików'))],
  },
  lines: [
    { id: 'table', title: T('All songs, to edit', 'Wszystkie piosenki, do edycji'), about: T('671, of them 6 drafts', '671, w tym 6 szkiców'), actions: [act('table', `${T('Open', 'Otwórz')} ›`)] },
    {
      id: 'engine', title: T('Song engine', 'Silnik piosenek'), about: T('working · 4.1 GB', 'pracuje · 4,1 GB'), state: 'good',
      actions: [act('log', T('Log', 'Dziennik')), act('stop', T('Stop', 'Zatrzymaj'))],
    },
    { id: 'download', title: T('Downloading a voice model', 'Pobieranie modelu głosu'), about: '340 MB · 62 %', actions: [act('stop-download', T('Stop the download', 'Przerwij pobieranie'), { round: true, icon: 'close' })] },
    { id: 'how', title: T('How songs are made', 'Jak powstają piosenki'), about: T('steps, models, language', 'kroki, modele, język'), actions: [act('how', `${T('Settings', 'Ustawienia')} ›`)] },
    { id: 'setup', title: T('What is installed', 'Co jest zainstalowane'), actions: [act('setup', `${T('Set up', 'Skonfiguruj')} ›`)] },
  ],
});

// The app's frame: the row above and the foot below, 1em as on the TV
const frame = document.createElement('style');
frame.textContent = `body { margin: 0; background: #0d0b1a; font-family: Inter, system-ui, sans-serif; } #place { position: fixed; inset: 5em 3em 4.5em; font-size: min(1.5vw, 2.667vh); }`;
document.head.append(frame);
render(
  () => (
    <div id="place">
      <WorkshopPage {...page()} list={fades} beside={scene() === 'fixing' ? <p id="fix">Red Balcony, YouTube, other links</p> : undefined} />
    </div>
  ),
  document.getElementById('app')!,
);
globalThis.test = { setScene, setLanguage, setLight, setPercent, said: () => said.splice(0) };
globalThis.ready = true;
