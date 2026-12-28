// A Worker of its own, so that a busy page delays nothing: stamps every block, compares the clocks, and sends by
// WebSocket, or by POST where a WebSocket is refused. The records are described in src/phone_mic (little endian): from the
// phone 1 sound, 2 the clocks compared, 3 a question, 5 muted or not; from the TV 3 the answer and 4 what it wants.
const OLDEST_MS = 1000; // nobody can use an older block
const SOCKET_WAIT_MS = 4000; // an iPhone may leave a socket "connecting" for ever
const FULL = 32 * 1024; // so much may wait inside the socket: a third of a second

let address, wanted, way, socket, rate, stream = 0;
let flags = 0, isMuted = false; // what the TV wants: 1 it listens
let queue = [], posting = false, socketsLost = 0, answers = [], lastAnswer = 0, askTimer;
const count = { sent: 0, dropped: 0, posts: 0, posts_failed: 0, sockets_lost: 0 };

const record = (bytes, fill) => { const view = new DataView(new ArrayBuffer(bytes)); fill(view); return new Uint8Array(view.buffer); };

// Without WebAudio: the microphone's own pieces, counted one after the other.
async function readMicrophone(pieces, frames) {
  const reader = pieces.getReader();
  let first = 0, samples = new Float32Array(frames), filled = 0;
  for (;;) {
    const { value: piece, done } = await reader.read();
    if (done) return postMessage({ ended: true });
    const all = new Float32Array(piece.numberOfFrames);
    piece.copyTo(all, { planeIndex: 0, format: 'f32-planar' });
    piece.close();
    for (let at = 0; at < all.length;) {
      const some = all.subarray(at, at + frames - filled);
      samples.set(some, filled);
      at += some.length;
      filled += some.length;
      if (filled === frames) {
        // What is left of this piece was recorded after the block.
        block({ first, samples, behindMs: (all.length - at) / rate * 1000 });
        first += frames;
        filled = 0;
      }
    }
  }
}

// Only for WebAudio. When its thread stood still for a moment, the microphone went on filling the store before it: the count
// is late from then on, and so is the sound in it, and nobody can say by how much. A new store begins empty.
const SLIP_MS = 8, SLIP_BLOCKS = 15;
let usual = [], newest = [];
function lookForSlip(late) {
  newest.push(late);
  if (newest.length < SLIP_BLOCKS) return;
  const best = Math.min(...newest);
  newest = [];
  if (usual.length && best > Math.min(...usual) + SLIP_MS) {
    postMessage({ slippedMs: best - Math.min(...usual) });
    usual = [];
    return;
  }
  usual.push(best);
  if (usual.length > 20) usual.shift(); // 6 s: clocks that run apart are no slip
}

function block({ first, samples, behindMs, isWebAudio }) {
  // How late it comes out of the browser's store is known and not the microphone's fault.
  const stamp = performance.now() - behindMs;
  if (isWebAudio) lookForSlip(stamp - first / rate * 1000);
  // Nothing is sent that nobody asked for; the count goes on
  if (!(flags & 1) || isMuted) return;
  const bytes = record(24 + samples.length * 2, view => {
    view.setUint8(0, 1);
    view.setUint16(2, samples.length, true);
    view.setUint32(4, stream, true);
    view.setFloat64(8, first, true);
    view.setFloat64(16, stamp, true);
    for (let n = 0; n < samples.length; n++) view.setInt16(24 + n * 2, Math.max(-32768, Math.min(32767, Math.round(samples[n] * 32768))), true);
  });
  queue.push({ stamp, bytes });
  send();
}

function forgetOld() {
  const now = performance.now();
  while (queue.length && now - queue[0].stamp > OLDEST_MS) { queue.shift(); count.dropped++; }
}

function send() {
  forgetOld();
  if (way === 'socket') {
    while (queue.length && socket?.readyState === WebSocket.OPEN && socket.bufferedAmount < FULL) {
      socket.send(queue.shift().bytes);
      count.sent++;
    }
  } else if (way === 'post') post();
}

const joined = parts => {
  const all = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of parts) { all.set(part, at); at += part.length; }
  return all;
};

async function postBytes(bytes) {
  const stop = new AbortController();
  const timer = setTimeout(() => stop.abort(), 3000);
  try {
    const answer = await fetch(`/mic/post?${address}`, { method: 'POST', body: bytes, signal: stop.signal, cache: 'no-store' });
    if (!answer.ok) { ends(answer.status); throw new Error(String(answer.status)); }
    return await answer.arrayBuffer();
  } finally {
    clearTimeout(timer);
  }
}

// One at a time: what is recorded meanwhile goes with the next, so slow Wi-Fi makes them bigger, not more.
async function post() {
  if (posting || (!queue.length && !answers.length)) return;
  posting = true;
  const taken = queue, told = answers;
  queue = []; answers = [];
  try {
    answered(await postBytes(joined([...told, ...taken.map(one => one.bytes)])));
    count.sent += taken.length;
    count.posts++;
  } catch {
    count.posts_failed++;
    queue = [...taken, ...queue];
    answers = [...told, ...answers];
    await new Promise(done => setTimeout(done, 100));
  }
  posting = false;
  forgetOld();
  if (queue.length) post();
}

const question = () => record(16, view => { view.setUint8(0, 3); view.setFloat64(8, performance.now(), true); });
const says = () => record(8, view => { view.setUint8(0, 5); view.setUint8(1, isMuted ? 1 : 0); });
const tellNow = bytes => { if (way === 'socket' && socket?.readyState === WebSocket.OPEN) socket.send(bytes); else answers.push(bytes); };

function answered(bytes) {
  const had = performance.now();
  const view = new DataView(bytes);
  for (let at = 0, size; at < view.byteLength; at += size) {
    const kind = view.getUint8(at);
    size = kind === 3 ? 24 : 8;
    if (at + size > view.byteLength) return;
    if (kind === 4) {
      flags = view.getUint8(at + 1);
      // Not the old sound once it listens again
      if (!(flags & 1)) queue = [];
      postMessage({ flags });
    }
    if (kind !== 3) continue;
    const asked = view.getFloat64(at + 8, true);
    const answeredAt = view.getFloat64(at + 16, true);
    tellNow(record(32, out => {
      out.setUint8(0, 2);
      out.setFloat64(8, asked, true);
      out.setFloat64(16, answeredAt, true);
      out.setFloat64(24, had, true);
    }));
    lastAnswer = had;
    postMessage({ roundTrip: had - asked, way, count });
  }
}

// What the TV says about this phone itself ends it: 410 no microphone any more, 403 not let in
function ends(status) {
  if (status !== 410 && status !== 403) return;
  clearTimeout(askTimer);
  postMessage(status === 410 ? { gone: true } : { denied: true });
  close();
}

let asked = 0;
function ask() {
  asked++;
  askTimer = setTimeout(ask, asked < 12 ? 150 : 1000);
  if (way === 'socket') {
    if (socket?.readyState !== WebSocket.OPEN) return;
    // Open and yet nobody there: the Wi-Fi was away.
    if (performance.now() - lastAnswer > 3500) return socket.close();
    if (socket.bufferedAmount < FULL) { socket.send(question()); if (isMuted) socket.send(says()); }
  } else if (way === 'post') {
    // On a second connection: it does not wait behind the samples.
    postBytes(isMuted ? joined([says(), question()]) : question()).then(answered).catch(() => {});
  }
}

function openSocket() {
  way = 'socket';
  const mine = socket = new WebSocket(`wss://${location.host}/mic?${address}`);
  mine.binaryType = 'arraybuffer';
  let opened = false, over = false;
  const lost = why => {
    if (over || socket !== mine) return;
    over = true;
    clearTimeout(timer);
    try { mine.close(); } catch { /* it never was */ }
    count.sockets_lost++;
    socketsLost = opened ? 0 : socketsLost + 1;
    postMessage({ socket: opened ? 'lost' : 'refused', why });
    // One refusal is enough at the start; one that worked before gets another chance.
    if (wanted === 'auto' && socketsLost >= 1) { way = 'post'; asked = 0; postMessage({ way, count }); send(); } else setTimeout(openSocket, 300);
  };
  const timer = setTimeout(() => lost('no answer'), SOCKET_WAIT_MS);
  mine.onopen = () => { clearTimeout(timer); opened = true; lastAnswer = performance.now(); asked = 0; postMessage({ socket: 'open', way, count }); send(); };
  mine.onmessage = ({ data }) => answered(data);
  mine.onclose = ({ code }) => code === 4001 ? ends(410) : code === 4003 ? ends(403) : lost(`code ${code}`);
  mine.onerror = () => {};
}

onmessage = ({ data }) => {
  if (data.start) {
    const { client, key, pin } = data.start;
    address = new URLSearchParams({ client, key, rate: data.start.rate, ...pin && { pin } }).toString();
    wanted = data.start.way;
    rate = data.start.rate;
    // Higher than that of a page before this one, also after a reload.
    stream = Math.floor(Date.now() / 1000);
    if (data.start.blocks) data.start.blocks.onmessage = ({ data }) => block({ ...data, isWebAudio: true });
    if (data.start.pieces) readMicrophone(data.start.pieces, data.start.frames);
    if (wanted === 'post') way = 'post'; else openSocket();
    ask();
    postMessage({ origin: performance.timeOrigin });
    setInterval(send, 20);
  }
  if (data.muted !== undefined) {
    isMuted = data.muted;
    if (isMuted) queue = [];
    tellNow(says());
    send();
  }
  // Opened again after the phone took it away: a new count.
  if (data.pieces) { stream++; readMicrophone(data.pieces, data.frames); }
  if (data.stop) { clearTimeout(askTimer); close(); }
};
