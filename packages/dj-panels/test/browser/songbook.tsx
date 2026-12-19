import { render } from '@solidjs/web';
import { createSignal } from 'solid-js';
import { FakeSongbook } from '../../demo/fake-songbook.ts';
import { fill } from '../../demo/texts.ts';
import type { Page, TextKey } from '../../src/texts.ts';
import { Songbook } from '../../src/ui/songbook.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

const said: string[] = [];
const page: Page = { t: (key, ...args) => fill(TEXTS[key], args, 'en'), tip: text => text, failed: error => said.push(String(error)) };
const book = new FakeSongbook(() => Promise.resolve());
const [guests, setGuests] = createSignal(book.view);
book.onView(next => setGuests(() => next));
const songbook = () => <Songbook page={page} view={guests()} host={book} />;

render(songbook, document.getElementById('app')!);
globalThis.test = { book };
globalThis.ready = true;
