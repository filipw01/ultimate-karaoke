// Opens the page as a phone would show it, presses the button, hides it and brings it back, and prints what it says.
//   HEAVY_NO_LOCK=1 HEAVY_MEM=2G tools/heavy.sh tools/own-sound.sh node spikes/phone-mic/page-check.mjs [--refuse-socket] [--worklet]
// With both it goes the way expected of an iPhone.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const here = import.meta.dirname;
const refuse = process.argv.includes('--refuse-socket'), asIphone = process.argv.includes('--worklet');
const folder = join(here, 'local', `page-${process.pid}`), port = 4849 + refuse + 2 * asIphone;
mkdirSync(folder, { recursive: true });
const cache = join(homedir(), '.cache/ms-playwright');
const chromium = process.env.CHROMIUM ?? join(cache, readdirSync(cache).filter(n => n.startsWith('chromium_headless_shell-')).sort().at(-1), 'chrome-linux/headless_shell');
const wait = ms => new Promise(done => setTimeout(done, ms));
const server = spawn(join(here, 'target/release/phone-mic'), ['serve', '--port', port, '--refuse-socket', refuse], { stdio: 'inherit' }); // --refuse-socket: an iPhone that takes the page but not the socket
const browser = spawn(chromium, ['--no-sandbox', '--disable-gpu', '--ignore-certificate-errors', '--use-fake-ui-for-media-stream', '--use-fake-device-for-media-stream', '--remote-debugging-port=0', `--user-data-dir=${join(folder, 'profile')}`, 'about:blank'], { stdio: 'ignore' });
try {
  const file = join(folder, 'profile/DevToolsActivePort');
  while (!existsSync(file) || !readFileSync(file, 'utf8').includes('\n')) await wait(100);
  const [debug] = readFileSync(file, 'utf8').split('\n');
  const { webSocketDebuggerUrl } = (await (await fetch(`http://127.0.0.1:${debug}/json`)).json()).find(t => t.type === 'page');
  const socket = new WebSocket(webSocketDebuggerUrl);
  await new Promise(done => { socket.onopen = done; });
  let id = 0;
  const asked = new Map();
  socket.onmessage = ({ data }) => { const m = JSON.parse(data); if (m.id) asked.get(m.id)(m); else if (m.method === 'Runtime.exceptionThrown') console.log('ERROR', m.params.exceptionDetails.exception?.description); };
  const send = (method, params = {}) => new Promise(done => { asked.set(++id, done); socket.send(JSON.stringify({ id, method, params })); });
  const js = async expression => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true, userGesture: true })).result?.result?.value;
  const picture = async name => { const { result } = await send('Page.captureScreenshot', { captureBeyondViewport: true, format: 'png' }); writeFileSync(join(here, 'local', name), Buffer.from(result.data, 'base64')); };
  await send('Runtime.enable');
  await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
  await send('Page.navigate', { url: `https://127.0.0.1:${port}/${asIphone ? '?mic=worklet' : ''}` });
  await wait(800);
  await picture('page-before.png');
  await js(`document.getElementById('start').click()`);
  await wait(4000);
  await js(`Object.defineProperty(document, 'hidden', { value: true, configurable: true }); document.dispatchEvent(new Event('visibilitychange')); 0`);
  await wait(500);
  await js(`track.stop(); Object.defineProperty(document, 'hidden', { value: false, configurable: true }); document.dispatchEvent(new Event('visibilitychange')); 0`);
  await wait(4000);
  await picture(refuse ? 'page-refused.png' : 'page-after.png');
  console.log(await js(`document.getElementById('works').innerText + '\\n---\\n' + document.getElementById('numbers').innerText + '\\n---\\n' + document.getElementById('log').innerText`));
} finally {
  browser.kill(); server.kill();
  await wait(300);
  rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
}
