/** Opens a page of a package's `test/browser/` in a Chromium without a window, with a real mouse and keyboard: only they move the focus as a hand does. */
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';

/** `CHROMIUM`, or one that Playwright has left. undefined: there is none, and these tests are skipped. */
export function findChromium(): string | undefined {
  const cache = join(homedir(), '.cache/ms-playwright');
  const left = existsSync(cache) ? readdirSync(cache).filter(name => name.startsWith('chromium_headless_shell-')).sort().reverse() : [];
  const chrome = process.platform === 'darwin' ? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' : undefined;
  return [process.env['CHROMIUM'], chrome, ...left.map(name => join(cache, name, 'chrome-linux/headless_shell'))].find(path => path && existsSync(path));
}

const HELD = { Alt: 1, Control: 2, Meta: 4, Shift: 8 } as const;
export type Held = keyof typeof HELD;

export interface OpenPage {
  /** What the expression gives, as JSON. */
  js<T>(expression: string): Promise<T>;
  /** A press on the middle of the first element, with the mouse. */
  click(selector: string): Promise<void>;
  /** From its middle, so many pixels to the right. */
  drag(selector: string, byX: number): Promise<void>;
  /** `held`: the other keys held down with it. */
  key(key: string, held?: readonly Held[]): Promise<void>;
  /** One step of a mouse whose left button is down between `press` and `release`. */
  mouse(step: 'move' | 'press' | 'release', x: number, y: number): Promise<void>;
  /** Letter after letter, as fast as it goes. */
  type(text: string): Promise<void>;
  /** The window's inner size from now on. */
  size(width: number, height: number): Promise<void>;
  /** What the window shows, as a PNG. */
  picture(): Promise<Buffer>;
  /** Errors and Solid's warnings since the page was opened. */
  readonly complaints: readonly string[];
  close(): Promise<void>;
}

const wait = (ms: number) => new Promise(done => setTimeout(done, ms));
async function until<T>(look: () => T | undefined | Promise<T | undefined>, what: string): Promise<T> {
  for (let i = 0; i < 200; i++) {
    const found = await look();
    if (found !== undefined) return found;
    await wait(50);
  }
  throw new Error(`${what}: not within 10 s`);
}

/** `page`: the path of its `.tsx`. */
export function openPage(chromium: string, page: string): Promise<OpenPage> {
  const build = ['--conditions=browser', '--conditions=development', join(import.meta.dirname, 'build.ts'), page];
  return openHtml(chromium, execFileSync(process.execPath, build, { maxBuffer: 64 * 1024 * 1024 }));
}

/** A whole page as one text. It says `ready = true` when it can be used. */
export async function openHtml(chromium: string, html: string | Buffer): Promise<OpenPage> {
  const folder = mkdtempSync(join(tmpdir(), 'sofa-'));
  writeFileSync(join(folder, 'page.html'), html);
  const flags = process.platform === 'darwin' ? ['--headless', '--mute-audio', '--no-first-run'] : ['--no-sandbox'];
  const child = spawn(chromium, [...flags, '--disable-gpu', '--window-size=1200,900', '--remote-debugging-port=0', `--user-data-dir=${join(folder, 'profile')}`, 'about:blank'], { stdio: 'ignore' });
  const ended = new Promise<void>(done => child.once('exit', () => done()));
  const close = async () => {
    child.kill();
    await ended;
    rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
  };
  try {
    const portFile = join(folder, 'profile/DevToolsActivePort');
    const port = await until(() => (existsSync(portFile) ? readFileSync(portFile, 'utf8').split('\n')[0] || undefined : undefined), 'Chromium');
    const address = await until(async () => {
      const list = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json() as Promise<{ type: string; webSocketDebuggerUrl: string }[]>).catch(() => []);
      return list.find(one => one.type === 'page')?.webSocketDebuggerUrl;
    }, 'its page');
    const socket = new WebSocket(address);
    await new Promise(done => socket.addEventListener('open', done));

    const complaints: string[] = [];
    const asked = new Map<number, (answer: { result?: any; error?: { message: string } }) => void>();
    socket.addEventListener('message', ({ data }) => {
      const message = JSON.parse(String(data));
      if (message.id) asked.get(message.id)?.(message);
      else if (message.method === 'Runtime.exceptionThrown') complaints.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
      else if (message.method === 'Runtime.consoleAPICalled') complaints.push(message.params.args.map((arg: { value?: unknown; description?: string }) => arg.value ?? arg.description).join(' '));
    });
    let last = 0;
    const send = (method: string, params: object = {}) => new Promise<any>((done, failed) => {
      asked.set(++last, ({ result, error }) => (error ? failed(new Error(`${method}: ${error.message}`)) : done(result)));
      socket.send(JSON.stringify({ id: last, method, params }));
    });
    const js = async <T>(expression: string): Promise<T> => {
      const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    let isDown = false;
    const mouse = (type: string, x: number, y: number) => send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', clickCount: 1 });
    /** What was answered and drawn after it. */
    const settled = () => js('new Promise(done => requestAnimationFrame(() => setTimeout(done, 20)))');
    const middleOf = async (selector: string) => {
      const place = await js<[number, number] | null>(`(() => {
        const box = document.querySelector(${JSON.stringify(selector)})?.getBoundingClientRect();
        return box && [box.x + box.width / 2, box.y + box.height / 2];
      })()`);
      if (!place) throw new Error(`there is no ${selector}`);
      return place;
    };

    await send('Runtime.enable');
    await send('Page.enable');
    await send('Page.navigate', { url: `file://${folder}/page.html` });
    await until(() => js<true | null>('globalThis.ready ?? null').then(ready => ready ?? (complaints.length ? Promise.reject(new Error(complaints.join('\n'))) : undefined)), 'the page');
    return {
      js, complaints, close,
      async size(width, height) {
        await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
        await settled();
      },
      picture: async () => Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'),
      async click(selector) {
        const [x, y] = await middleOf(selector);
        await mouse('mouseMoved', x, y);
        await mouse('mousePressed', x, y);
        await mouse('mouseReleased', x, y);
        await settled();
      },
      async drag(selector, byX) {
        const [x, y] = await middleOf(selector);
        await mouse('mouseMoved', x, y);
        await mouse('mousePressed', x, y);
        for (let i = 1; i <= 4; i++) await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x + (byX * i) / 4, y, button: 'left', buttons: 1 });
        await mouse('mouseReleased', x + byX, y);
        await settled();
      },
      async type(text) {
        for (const key of text) {
          await send('Input.dispatchKeyEvent', { type: 'keyDown', key, text: key });
          await send('Input.dispatchKeyEvent', { type: 'keyUp', key });
        }
        await settled();
      },
      async mouse(step, x, y) {
        if (step !== 'move') isDown = step === 'press';
        const type = { move: 'mouseMoved', press: 'mousePressed', release: 'mouseReleased' }[step];
        await send('Input.dispatchMouseEvent', { type, x, y, button: step === 'move' && !isDown ? 'none' : 'left', buttons: isDown ? 1 : 0, clickCount: step === 'move' ? 0 : 1 });
      },
      async key(key, held = []) {
        const modifiers = held.reduce((sum, one) => sum | HELD[one], 0);
        // A key with a text presses a button, as the space bar does
        const text = key === ' ' ? ' ' : key === 'Enter' ? '\r' : undefined;
        const windowsVirtualKeyCode = ({ ' ': 32, Tab: 9, Enter: 13, Escape: 27, ArrowLeft: 37, ArrowRight: 39 } as Record<string, number>)[key] ?? 0;
        await send('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', key, code: key === ' ' ? 'Space' : key, text, windowsVirtualKeyCode, modifiers });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code: key === ' ' ? 'Space' : key, windowsVirtualKeyCode, modifiers });
        await settled();
      },
    };
  } catch (error) {
    await close();
    throw error;
  }
}
