// ── The phone as a microphone: the offer, the way to the secure page and the sound. It comes once a phone may be wanted
// (base.js: loadPhone), with `PHONE_TEXTS` before it, and takes the place of some functions of the page. ──
(() => {
document.head.append(h('style', null, PHONE_STYLE));
el('i-mic').parentNode.insertAdjacentHTML('beforeend', '<symbol id="i-phone" viewBox="0 0 24 24"><rect x="6" y="2" width="12" height="20" rx="3"/><path d="M11 18h2"/></symbol>');

const plain = { useTexts, micName, micDisc, mineLine, showMics, next:STAGE.next };
useTexts = found => {
  Object.assign(found.texts, PHONE_TEXTS[found.lang]);
  plain.useTexts(found);
};
micName = mic => mic.phone && mic.of ? t('phone.of', mic.of) : plain.micName(mic);
micDisc = (mic, size) => {
  const made = plain.micDisc(mic, size);
  if (mic.phone) made.lastChild.firstChild.setAttribute('href', '#i-phone');
  return made;
};
// Nothing is taken from the table: it is in my hand
mineLine = (mine, isAfter) => {
  const mic = mine.mic && micOf(mine.mic);
  return mic?.mine ? h('span.you', { data:{ take:'phone' } }, badge(mic), h('span', null, t(isAfter ? 'phone.after' : 'phone.next'))) : plain.mineLine(mine, isAfter);
};
/** "Take one" is "Use my phone" when there is no real one to take. */
STAGE.next = (about, isSmall) => {
  const made = plain.next(about, isSmall);
  if (!isSmall && state.phoneMics && !state.mics.some(isFreeReal))
    made.querySelector('#takeOne')?.replaceWith(h('button.btn', { id:'usePhone', onclick:usePhone }, icon('phone'), t('phone.use')));
  return made;
};

// ── Under the microphones, quietly. ──
const row = h('div#phoneRow');
el('mics').after(row);
let isOffered = false;
showMics = () => {
  plain.showMics();
  const isMine = state.mics.some(mic => mic.mine);
  renew(row, state.phoneMics && !isMine && h('div.pp-slot', { data:{ key:'phone' } }, h('span.pp-disc.ph-none', null, icon('phone')),
    h('span.tx', null, h('b', null, t('phone.this')), h('small', null, t('phone.can'))), h('button.btn.sm', { id:'useIt', onclick:usePhone }, t('phone.use_it'))));
  // Opened again as the microphone it is: one tap and it listens
  if (location.protocol === 'https:' && isMine && !sound && !isOffered && onPhone.get('sofa_mic')) {
    isOffered = true;
    showTurnOn();
  }
};

// ── The sheet of this way. ──
const box = h('div', { role:'dialog', 'aria-modal':'true', 'aria-labelledby':'phoneTitle', tabindex:'-1' });
const sheet = h('div.sheet#phoneSheet', { hidden:'', onclick:event => event.target === sheet && hideSheet('phoneSheet') }, box);
document.body.append(sheet);
let shows = '';
function showPhone(what, title, ...inside) {
  shows = what;
  renew(box, h('div.hd', { data:{ key:'hd' } }, h('h2#phoneTitle', null, title),
    h('button.ib', { 'aria-label':t('sofa.close'), onclick:() => hideSheet('phoneSheet') }, icon('x'))), ...inside);
  showSheet('phoneSheet');
}

// ── Asking the TV. ──
const tell = body => call('/api/phone-mic', { client, ...body });
/** For the app's log: what a phone refuses cannot be seen anywhere else. */
function report(what, detail) {
  tell({ action:'report', what, detail:detail && String(detail).replace(/[^\w .:-]/g, '').slice(0, 80) }).catch(() => {});
}

const IS_APPLE = /iP(hone|ad|od)/.test(navigator.userAgent) || navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1;
let isAsking = false;
async function usePhone() {
  if (isAsking) return;
  isAsking = true;
  try {
    const answer = await tell({ action:'use', lang:language() });
    if (!answer.ok) {
      // "phone_mic.full" is said by "phone.full"
      if (![401, 429].includes(answer.status)) toast(t('phone.' + (await codeOf(answer)).split('.')[1]));
      return;
    }
    const way = await answer.json();
    // Here already: no page to go to
    if (location.protocol === 'https:') { await enter(way.url.split('#mic=')[1]); return await refresh(); }
    try {
      // Answers only once the browser's warning is behind
      await fetch(way.ready, { mode:'no-cors', cache:'no-store', signal:AbortSignal.timeout(3000) });
      location.assign(way.url);
    } catch {
      report('ready_failed');
      showSteps(way);
    }
  } catch { toast(t('sofa.offline')); }
  finally { isAsking = false; }
}

/** Before the browser's warning, what it will show and what to tap. */
function showSteps(way) {
  const browser = IS_APPLE ? 'iphone' : 'android';
  const steps = Array.from({ length:IS_APPLE ? 3 : 2 }, (_, i) => h('li', null, t(`phone.${browser}_${i + 1}`, way.address)));
  showPhone('steps', t('phone.sing_title'), h('p', null, t('phone.warns', IS_APPLE ? 'Safari' : 'Chrome')), h('ol.ph-steps', null, steps),
    h('p.ph-note', null, icon('tv'), h('span', null, t('phone.must_say', way.address))),
    h('div.stk', null, h('button.btn.go', { id:'goOn', async onclick() {
      await tell({ action:'warning', browser }).catch(() => {});
      location.assign(way.url);
    } }, t('phone.go_on'))));
}

/** The secure page knows nothing of this phone yet: the token says who it is. */
async function enter(token) {
  history.replaceState(null, '', location.pathname + location.search);
  await loadTexts();
  const answer = await call('/api/phone-mic', { action:'enter', token });
  if (answer.ok) {
    const found = await answer.json();
    onPhone.set('sofa_client', client = found.client);
    onPhone.set('sofa_mic', found.key);
    if (found.pin) inTab.set('sofa_pin', pin = found.pin);
    onPhone.set('sofa_lang', found.lang);
    await loadTexts();
  // Used or too old: a page that was let in before goes on with what it kept
  } else if (!onPhone.get('sofa_mic')) return toast(t('phone.again'));
  isOffered = true;
  showTurnOn();
}

function showTurnOn(why) {
  showPhone('turnOn', t(why ? 'phone.refused' : 'phone.title'), why ? h('p', { role:'status' }, t(why)) : [h('h3', null, t('phone.odd_over')), h('p', null, t('phone.asks'))],
    h('div.stk', null, h('button.btn.go', { id:'turnOn', onclick:turnOn }, icon('mic'), t(why ? 'phone.try_again' : 'phone.turn_on'))));
}

function showHearing() {
  showPhone('hearing', t('phone.title'), h('div.ph-big', { class:sound.isHeard ? 'heard' : '' }, icon('mic')), h('h3.ph-mid', null, t('phone.sing')),
    h('p.ph-mid', { role:'status' }, sound.isHeard ? '✓ ' + t('phone.we_hear') : '\u00a0'), h('p.ph-mid.m', null, t('phone.hold')),
    h('div.stk', null, h('button.btn', { id:'phoneDone', onclick:() => hideSheet('phoneSheet') }, t('phone.done'))));
}

// ── The sound: the microphone, read here and sent by a worker (sofa-phone-sender.js). ──
// Everything a phone does for calls spoils singing.
const RAW = { echoCancellation:false, noiseSuppression:false, autoGainControl:false, channelCount:1 };
let sound = null, isOpening = false;

function openContext() {
  const context = new AudioContext({ latencyHint:'interactive' });
  context.resume().catch(() => {});
  return context;
}
async function openStream() {
  const stream = await navigator.mediaDevices.getUserMedia({ audio:RAW });
  stream.getAudioTracks()[0].onended = () => { report('sound_ended'); again(); };
  return stream;
}
/** Chromium gives the microphone's own samples; elsewhere, iPhones too, they come through WebAudio. */
const piecesOf = stream => new MediaStreamTrackProcessor({ track:stream.getAudioTracks()[0], maxBufferSize:50 }).readable;

function connect() {
  sound.source?.disconnect();
  sound.source = sound.context.createMediaStreamSource(sound.stream);
  sound.source.connect(sound.node);
}

async function turnOn() {
  if (sound) return showHearing();
  if (isOpening) return;
  if (!navigator.mediaDevices) {
    report('no_secure_context');
    return showTurnOn('phone.failed');
  }
  isOpening = true;
  let direct = 'MediaStreamTrackProcessor' in window;
  // Safari starts a context only inside the tap
  let context = direct ? null : openContext(), stream = null;
  try {
    stream = await openStream();
    let rate = stream.getAudioTracks()[0].getSettings().sampleRate, pieces = null;
    if (direct) {
      try { if (rate) pieces = piecesOf(stream); } catch (e) { report('direct', e.name); }
      if (!pieces) { direct = false; context = openContext(); }
    }
    const sender = new Worker('/sofa-phone-sender.js');
    const begin = (rate, more, handed) => sender.postMessage({ start:{ client, key:onPhone.get('sofa_mic'), pin, rate, frames:Math.round(rate / 50), way:'auto', ...more } }, handed);
    const made = { stream, context, sender, frames:Math.round(rate / 50), isDirect:direct, flags:0, isHeard:false, lock:null };
    if (!direct) {
      await context.audioWorklet.addModule('/sofa-phone-worklet.js');
      rate = context.sampleRate;
      made.node = new AudioWorkletNode(context, 'mic', { numberOfInputs:1, numberOfOutputs:1, channelCount:1, channelCountMode:'explicit',
        processorOptions:{ frames:Math.round(rate / 50) } });
    }
    sound = made;
    sender.onmessage = fromSender;
    report('mic_ok');
    report(direct ? 'direct' : 'worklet');
    if (direct) begin(rate, { pieces }, [pieces]);
    else {
      // Too little time would be left for the Wi-Fi: a new store begins empty
      sound.node.port.onmessage = ({ data }) => { if (data.behindMs > 30) { sound.node.port.postMessage({ fresh:true }); connect(); } };
      connect();
      // Safari runs only what leads to the speaker. What the worklet writes there cannot be heard
      sound.node.connect(context.destination);
      context.onstatechange = () => { if (context.state !== 'running' && !document.hidden) context.resume().catch(() => {}); };
      const channel = new MessageChannel();
      sound.node.port.postMessage({ to:channel.port1 }, [channel.port1]);
      begin(rate, { blocks:channel.port2 }, [channel.port2]);
    }
    await stayAwake();
    showHearing();
  } catch (e) {
    stream?.getTracks().forEach(track => track.stop());
    context?.close();
    sound = null;
    const isRefused = e.name === 'NotAllowedError';
    report(isRefused ? 'mic_refused' : 'mic_failed', e.name);
    showTurnOn(isRefused ? 'phone.refused_why' : 'phone.failed');
  } finally { isOpening = false; }
}

/** The phone took the microphone away: opened anew. */
async function again() {
  if (!sound || document.hidden) return;
  try {
    sound.stream = await openStream();
    if (sound.isDirect) {
      const pieces = piecesOf(sound.stream);
      sound.sender.postMessage({ pieces, frames:sound.frames }, [pieces]);
    } else {
      sound.node.port.postMessage({ fresh:true });
      connect();
      await sound.context.resume();
    }
  } catch (e) { report('mic_failed', e.name); }
}

async function stayAwake() {
  try { sound.lock = await navigator.wakeLock.request('screen'); } catch (e) { report('wake_lock_failed', e.name); }
}

/** No microphone any more, or not let in: nothing is heard or sent from here on. */
function stop() {
  if (!sound) return;
  sound.sender.postMessage({ stop:true });
  sound.stream.getTracks().forEach(track => track.stop());
  sound.context?.close();
  sound.lock?.release().catch(() => {});
  sound = null;
  if (shows === 'hearing') hideSheet('phoneSheet');
}

function fromSender({ data }) {
  if (!sound) return;
  if (data.socket === 'open') report('socket_ok');
  if (data.socket === 'refused') report('socket_refused', data.why);
  if (data.way === 'post' && !sound.isPosting) { sound.isPosting = true; report('post'); }
  if (data.slippedMs && sound.node) { sound.node.port.postMessage({ fresh:true }); connect(); }
  if (data.flags !== undefined) {
    sound.flags = data.flags;
    if (data.flags & 4 && !sound.isHeard) {
      sound.isHeard = true;
      if (shows === 'hearing' && !sheet.hidden) showHearing();
    }
  }
  if (data.gone) { stop(); toast(t('phone.gone')); }
  // The key or the PIN is not the one any more
  if (data.denied) { stop(); usePhone(); }
}

document.addEventListener('visibilitychange', async () => {
  if (!sound) return;
  report(document.hidden ? 'hidden' : 'shown');
  if (document.hidden) return;
  await sound.context?.resume().catch(() => {});
  const track = sound.stream.getAudioTracks()[0];
  if (track.readyState === 'ended' || track.muted) await again();
  await stayAwake();
});

// The words that are there get those of this script
useTexts(Object.keys(T).length ? { lang:language(), texts:T, languages:OPENED.texts.languages } : OPENED.texts);
const token = location.protocol === 'https:' && location.hash.split('#mic=')[1];
if (token) entering = enter(token).catch(() => toast(t('phone.again')));
})();
