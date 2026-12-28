const $ = id => document.getElementById(id);
const query = new URLSearchParams(location.search);
const phone = query.get('phone') ?? (localStorage.phone ??= `phone-${Math.random().toString(36).slice(2, 8)}`);
const report = { phone, browser: navigator.userAgent, works: {}, happened: [] };
const began = performance.now();
let context, sender, track, lock, looking;

/** `is`: 'yes', 'no', 'perhaps'. */
function tell(key, is, text) {
  report.works[key] = { is, text };
  let line = $(`w-${key}`);
  if (!line) { line = document.createElement('li'); line.id = `w-${key}`; $('works').append(line); }
  line.className = is;
  line.textContent = text;
}
function happened(text) {
  const line = document.createElement('li');
  line.className = 'perhaps';
  line.textContent = `${((performance.now() - began) / 1000).toFixed(1)} s: ${text}`;
  report.happened.push(line.textContent);
  if (report.happened.length > 200) report.happened.shift();
  $('log').prepend(line);
}
const ms = value => value == null ? '–' : `${value.toFixed(value < 10 ? 1 : 0)} ms`;
function numbers(rows) {
  report.numbers = rows;
  $('numbers').replaceChildren(...Object.entries(rows).flatMap(([name, value]) => ['dt', 'dd'].map((tag, n) => {
    const cell = document.createElement(tag);
    cell.textContent = n ? value : name;
    return cell;
  })));
}

async function look() {
  if (window.isSecureContext) tell('secure', 'yes', 'The browser treats this page as safe enough for a microphone.');
  else tell('secure', 'no', 'The browser does not treat this page as safe, so it gives no microphone.');
  if (navigator.mediaDevices?.getUserMedia) tell('mic', 'perhaps', 'It has a microphone for pages. Press the button to try it.');
  else tell('mic', 'no', 'This browser gives no microphone to this page.');
  if (!window.AudioWorkletNode && !direct) tell('worklet', 'no', 'It cannot read the microphone sample by sample (AudioWorklet).');
  if (!('wakeLock' in navigator)) tell('awake', 'no', 'The page cannot keep the screen on: the phone will lock while you sing.');
  if (!window.RTCPeerConnection) tell('rtc', 'no', 'No WebRTC (only a spare way).');
  if (localStorage.usedAt) tell('before', 'perhaps', `This phone was here before, on ${new Date(+localStorage.usedAt).toLocaleString()}: the browser kept the page's data.`);
  try {
    const { state } = await navigator.permissions.query({ name: 'microphone' });
    tell('remembered', state === 'granted' ? 'yes' : 'perhaps', { granted: 'The microphone is still allowed from before.', prompt: 'The browser will ask before it gives the microphone.', denied: 'The microphone was refused before. Allow it in the settings of the browser for this page.' }[state]);
  } catch { tell('remembered', 'perhaps', 'The browser does not say whether the microphone is still allowed.'); }
}

async function stayAwake() {
  try {
    lock = await navigator.wakeLock.request('screen');
    lock.addEventListener('release', () => happened('the screen may turn off again'));
    tell('awake', 'yes', 'The screen stays on while you sing.');
  } catch (e) { tell('awake', 'no', `The screen will turn off by itself (${e?.name ?? 'not offered'}).`); }
}

async function openMic() {
  // Everything a phone does for calls spoils singing.
  const audio = { echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: 1 };
  const stream = await navigator.mediaDevices.getUserMedia({ audio });
  track = stream.getAudioTracks()[0];
  track.onmute = () => happened('the phone took the microphone away');
  track.onunmute = () => happened('the microphone is back');
  track.onended = () => { happened('the microphone ended; opening it again'); again(); };
  const has = track.getSettings();
  report.settings = has;
  const on = [['echoCancellation', 'echo cancelling'], ['noiseSuppression', 'noise suppression'], ['autoGainControl', 'automatic loudness']];
  const still = on.filter(([key]) => has[key]).map(([, name]) => name), silent = on.filter(([key]) => has[key] === undefined).map(([, name]) => name);
  if (still.length) tell('raw', 'no', `The phone still changes the voice: ${still.join(', ')}.`);
  else if (silent.length) tell('raw', 'perhaps', `The browser does not say whether it changes the voice (${silent.join(', ')}).`);
  else tell('raw', 'yes', 'The voice comes unchanged: no echo cancelling, noise suppression or automatic loudness.');
  return stream;
}

// Chromium gives the microphone's own samples (MediaStreamTrackProcessor). Elsewhere, iPhones too, they come through WebAudio.
// That is Chrome's own, no standard for sound: if it is missing or refuses, WebAudio does it.
let direct = query.get('mic') !== 'worklet' && 'MediaStreamTrackProcessor' in window;
let source, node, frames, micStream;
const stalls = ['yes', 'ignored'].includes(query.get('stall')); // for the lab
function pieces() {
  // At most half a second waits in the browser.
  const { readable } = new MediaStreamTrackProcessor({ track, maxBufferSize: 50 });
  return readable;
}
function connect() {
  source?.disconnect();
  source = context.createMediaStreamSource(micStream);
  source.connect(node);
}

async function again() {
  try {
    micStream = await openMic();
    if (direct) { const readable = pieces(); sender.postMessage({ pieces: readable, frames }, [readable]); } else {
      node.port.postMessage({ fresh: true });
      connect();
      await context.resume();
    }
    happened('the microphone listens again');
  } catch (e) { happened(`the microphone does not open again: ${e.name}`); }
}

async function start() {
  $('start').disabled = true;
  try {
    // First, inside the press: Safari starts a context only there.
    const openContext = () => (context = new AudioContext({ latencyHint: 'interactive' })).resume();
    let resumed = direct ? undefined : openContext();
    micStream = await openMic();
    const rate = track.getSettings().sampleRate;
    let readable;
    if (direct) {
      try { if (rate) readable = pieces(); } catch (e) { happened(`the direct way is refused: ${e.name}`); }
      if (!readable) { direct = false; resumed = openContext(); }
    }
    tell('mic', 'yes', 'The microphone is open.');
    tell('remembered', 'perhaps', 'The microphone is allowed now. Come back after closing the browser to see if it stays so.');
    sender = new Worker('/sender.js');
    sender.onmessage = heardFromSender;
    const begin = (more, rate, handed) => {
      frames = Math.round(rate / 50);
      sender.postMessage({ start: { phone, rate, frames, way: query.get('way') ?? 'auto', ...more } }, handed);
    };
    if (direct) {
      tell('worklet', 'yes', `The browser gives the microphone's own samples, ${rate} in a second.`);
      begin({ pieces: readable }, rate, [readable]);
    } else {
      await resumed;
      await context.audioWorklet.addModule('/worklet.js');
      tell('worklet', 'yes', `It reads the microphone through WebAudio, ${context.sampleRate} samples in a second.`);
      node = new AudioWorkletNode(context, 'mic', { numberOfInputs: 1, numberOfOutputs: 1, channelCount: 1, channelCountMode: 'explicit', processorOptions: { frames: Math.round(context.sampleRate / 50) } });
      node.port.onmessage = ({ data }) => {
        report.holes = (report.holes ?? 0) + 1;
        happened(`the browser had no sound for a moment; it is ${data.behindMs.toFixed(0)} ms behind`);
        // Too little time would be left for the Wi-Fi: a new store begins empty.
        if (data.behindMs > 30) { node.port.postMessage({ fresh: true }); connect(); }
      };
      connect();
      // Safari runs only what leads to the speaker. What the worklet writes there cannot be heard.
      node.connect(context.destination);
      context.onstatechange = () => { happened(`sound: ${context.state}`); if (context.state !== 'running' && !document.hidden && !stalls) context.resume().catch(() => {}); };
      const channel = new MessageChannel();
      node.port.postMessage({ to: channel.port1 }, [channel.port1]);
      begin({ blocks: channel.port2 }, context.sampleRate, [channel.port2]);
    }
    // The sound's thread stands still for a moment, as on a busy phone.
    if (stalls && context) setInterval(async () => { await context.suspend(); setTimeout(() => context.resume(), 40); }, 15000);
    localStorage.usedAt = Date.now();
    await stayAwake();
    looking = setInterval(showState, 500);
    setInterval(sayReport, 2000);
    $('start').hidden = true;
    $('stop').hidden = false;
  } catch (e) {
    $('start').disabled = false;
    tell('mic', 'no', e.name === 'NotAllowedError' ? 'The microphone was refused. Allow it for this page and try again.' : `The microphone does not open: ${e.name}: ${e.message}`);
    happened(`${e.name}: ${e.message}`);
  }
}

const trips = [];
function heardFromSender({ data }) {
  if (data.socket === 'open') tell('socket', 'yes', 'The fast way to the computer is open (WebSocket).');
  if (data.socket === 'refused') { tell('socket', 'no', `The browser refuses the fast way (WebSocket, ${data.why}).`); happened(`WebSocket refused: ${data.why}`); }
  if (data.socket === 'lost') happened(`the connection was lost (${data.why}); trying again`);
  if (data.slippedMs) {
    report.slips = (report.slips ?? 0) + 1;
    happened(`the browser's sound stood still for ${data.slippedMs.toFixed(0)} ms; its store begins anew`);
    if (query.get('stall') !== 'ignored') { node.port.postMessage({ fresh: true }); connect(); }
  }
  if (data.way === 'post') tell('post', 'yes', 'The second way is used (short requests).');
  if (data.origin) report.senderOrigin = data.origin;
  if (data.count) report.count = data.count;
  if (data.roundTrip != null) { trips.push(data.roundTrip); if (trips.length > 60) trips.shift(); }
}

const NAMES = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];
async function showState() {
  try {
    const { placer, delayMs, heard } = await (await fetch(`/mic/state?phone=${encodeURIComponent(phone)}`, { cache: 'no-store' })).json();
    if (report.works.socket?.is === 'yes' && !report.works.post) tell('post', 'yes', 'The second way would work too (short requests).');
    const sorted = [...trips].sort((a, b) => a - b), at = share => sorted[Math.floor(share * (sorted.length - 1))];
    numbers({
      'To the computer and back, usually': ms(at(0.5)),
      'The slowest of the last minute': ms(at(1)),
      'Pieces of sound sent': String(placer.blocks),
      'Came too late to count': `${placer.lateBlocks} (${(100 * placer.lateBlocks / Math.max(1, placer.blocks)).toFixed(2)} %)`,
      'Thrown away on the phone': String(report.count?.dropped ?? 0),
      'Heard as silence': `${(placer.missingFrames / 48).toFixed(0)} ms of ${(placer.outFrames / 48000).toFixed(0)} s`,
      'The recording stood still': `${placer.steps} times`,
      'The browser had no sound for a moment': `${report.holes ?? 0} times`,
      'Clocks run apart by': `${placer.driftPpm.toFixed(0)} millionths`,
      'The computer waits for late pieces': ms(delayMs),
      'The phone itself says it needs': ms(((context?.baseLatency ?? 0) + (track.getSettings().latency ?? 0)) * 1000),
    });
    $('note').textContent = heard?.midi > 0 ? `${NAMES[heard.midi % 12]}${Math.floor(heard.midi / 12) - 1}` : '';
    $('level').firstElementChild.style.width = `${Math.min(100, Math.max(0, 100 + 1.7 * 20 * Math.log10(Math.max(1e-5, heard?.level ?? 0))))}%`;
  } catch { /* the next one */ }
}
function sayReport() {
  fetch(`/mic/says?phone=${encodeURIComponent(phone)}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(report) }).catch(() => {});
}

document.addEventListener('visibilitychange', async () => {
  happened(document.hidden ? 'the page is hidden' : 'the page is back');
  if (document.hidden || !track) return;
  await context?.resume().catch(() => {});
  if (track?.readyState === 'ended' || track?.muted) await again();
  await stayAwake();
});
$('start').onclick = start;
$('stop').onclick = () => { sender?.postMessage({ stop: true }); track?.stop(); context?.close(); lock?.release(); clearInterval(looking); location.reload(); };
$('report').onclick = () => { $('text').hidden = false; $('text').value = JSON.stringify(report, null, 1); $('text').select(); };
look().then(() => { if (query.has('auto')) start(); });
