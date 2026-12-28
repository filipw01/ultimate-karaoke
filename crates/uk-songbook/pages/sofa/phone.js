// ── The phone as a microphone: the offer, the way to the secure page and the sound. It comes once a phone may be wanted
// (base.js: loadPhone), with `PHONE_TEXTS` before it, and takes the place of some functions of the page. ──
(() => {
document.head.append(h('style', null, PHONE_STYLE));
el('i-mic').parentNode.insertAdjacentHTML('beforeend', '<symbol id="i-phone" viewBox="0 0 24 24"><rect x="6" y="2" width="12" height="20" rx="3"/><path d="M11 18h2"/></symbol>'
  + '<symbol id="i-lock" viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/></symbol>'
  + '<symbol id="i-wifi" viewBox="0 0 24 24"><path d="M2 9a15 15 0 0 1 20 0M5 12.5a10.5 10.5 0 0 1 14 0M8.5 16a5.5 5.5 0 0 1 7 0M12 20h0"/></symbol>');

const plain = { useTexts, micName, micDisc, mineLine, showMic, showMics, showStage, next:STAGE.next, singing:STAGE.singing, paused:STAGE.paused, starting:STAGE.starting };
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
const useButton = (look, sign) => h(look, { id:'usePhone', onclick:usePhone }, sign && icon(sign), t('phone.use'));
const isWanted = () => state.phoneMics && !state.mics.some(isFreeReal);
STAGE.next = (about, isSmall) => {
  const made = plain.next(about, isSmall);
  if (!isSmall && isWanted()) made.querySelector('#takeOne')?.replaceWith(useButton('button.btn', 'phone'));
  // Another evening it is one tap, and this says that it took
  if (!isSmall && sound?.flags & 4) made.querySelector('.top').after(h('p.ph-heard', { id:'phoneHeard' }, icon('check', 's'), t('phone.of', state.me) + '. ' + t('phone.we_hear')));
  // Between songs there is still time to plug it in. Only Android tells; a level of nothing is a browser that does not know
  if (!isSmall && sound && battery && !battery.charging && battery.level > 0 && battery.level < .15) made.querySelector('.top').after(h('p.ph-warn', { id:'lowBattery' }, t('phone.battery', Math.round(battery.level * 100))));
  return made;
};
/** While the song before still runs is the best time to see to it. */
STAGE.singing = about => {
  const made = plain.singing(about), mine = myTake(planOf(state.afterThis, songToCome()));
  if (mine && !mine.mic && isWanted() && !controls.time?.canSkipToLyrics) {
    made[0].querySelector('#playPause')?.before(useButton('button.btn.sm'));
    // As beside "Skip the intro": on a narrow phone the cover makes room for the words
    made[0].classList.add('intro');
  }
  if (sound?.isUnlocked) made[0].querySelector('.tx > small, .tx > .you')?.replaceWith(h('small.wraps', null, t('phone.still')));
  return withLock(made);
};
// The song's line stays below the locked screen: a lock where its buttons are, and one line also while it is paused
STAGE.paused = (about, isSmall) => withLock(plain.paused(about, isSmall || isLocked()));
STAGE.starting = about => withLock([plain.starting(about)])[0];
const isLocked = () => Boolean(sound && sound.flags & 2 && !sound.isUnlocked);
function withLock(made) {
  if (!isLocked()) return made;
  made[0].querySelector('#skipIntro')?.remove();
  // Without that button there is room for the cover on a narrow phone too
  made[0].classList.remove('intro');
  made[0].querySelector('#playPause, #cancelStart')?.replaceWith(h('span.ib.ph-locked', null, icon('lock')));
  return made;
}

// ── Among the microphones: a phone's row, and under them this phone, quietly. ──
phoneSlot = mic => h('div.pp-slot', { data:{ key:mic.mic, slot:mic.mic, holder:mic.holder || '' } }, micDisc(mic),
  h('span.tx', null, h('b', null, micName(mic)), h('small', null, mic.mine ? t('phone.on_this') : mic.holder || '')),
  // This phone: somebody else may sing into it, or it is none any more. Not listening yet: that first
  mic.mine && [h('button.btn.sm', { data:{ key:'do' }, onclick:() => sound ? openMic(mic, 'pass') : usePhone() }, t(sound ? 'sofa.pass' : 'phone.use_it')),
    h('button.btn.sm', { id:'stopPhone', data:{ key:'stop' }, onclick:without }, t('phone.stop'))]);
const row = h('div#phoneRow');
el('mics').after(row);
let isOffered = false;
showMics = () => {
  plain.showMics();
  const isMine = state.mics.some(mic => mic.mine);
  renew(row, isMine ? h('p.m.pp-hint', null, t('phone.pass_note'))
    : state.phoneMics && h('div.pp-slot', { data:{ key:'phone' } }, h('span.pp-disc.ph-none', null, icon('phone')),
      h('span.tx', null, h('b', null, t('phone.this')), h('small', null, t('phone.can'))), h('button.btn.sm', { id:'useIt', onclick:usePhone }, t('phone.use_it'))));
  // Opened again as the microphone it is: one tap and it listens
  if (location.protocol === 'https:' && isMine && !sound && !isOffered && onPhone.get('sofa_mic')) offerTurnOn();
  // All are taken: said once, on coming in, and over nothing
  const isComingIn = performance.now() < 60000 && tab === 'songsView' && !openSheets().length && !el('toast').classList.contains('show');
  if (isComingIn && !isMine && !inTab.get('sofa_taken') && isWanted() && state.mics.some(mic => !mic.phone && mic.usable)) {
    inTab.set('sofa_taken', '1');
    toast(t('phone.taken'), { label:t('phone.use'), act:usePhone });
  }
};
// Where I choose what I sing into, the last and small choice
const other = h('button.lrow', { id:'micPhone', onclick() { closeMic(); usePhone(); } }, h('span.pp-av', null, icon('phone')), h('span.tx'));
el('micPeople').after(other);
showMic = () => {
  plain.showMic();
  if (!micOpen) return;
  const isMine = micOf(micOpen.mic)?.holder === state.me || myTake(state.next)?.mic === micOpen.mic;
  say(other.lastChild, t('phone.use'));
  other.hidden = !state.phoneMics || !isMine || micOpen.what === 'name' || state.mics.some(mic => mic.mine);
};
/** No microphone any more. */
async function without() {
  hideSheet('phoneSheet');
  try { await tell({ action:'stop' }); } catch { return toast(t('sofa.offline')); }
  stop();
  await refresh();
}

// ── How loud I am in the speakers, under the voices of all: whoever sings into this phone needs no Settings for it. ──
ownVolume = () => {
  const mine = state.mics.find(mic => mic.mine), player = mine && controls.players.find(one => one.id === mine.mic);
  return player && slider('phone.mix', 'phone', player.mixKnob, value => control({ action:'mic-mix', playerId:player.id, value }));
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
  // The bar under it is small now: the sheet takes its place at once, not a frame later
  measureDock();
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
    h('p.ph-note', null, t('phone.must_say', way.address)),
    h('div.stk', null, h('button.btn.go', { id:'goOn', onclick:() => goOn(way) }, t('phone.go_on'))));
}
async function goOn(way) {
  await tell({ action:'warning', browser:IS_APPLE ? 'iphone' : 'android' }).catch(() => {});
  // Whoever comes back from the warning is asked about it
  inTab.set('sofa_warned', JSON.stringify(way));
  location.assign(way.url);
}
async function cameBack() {
  let way = null;
  try { way = JSON.parse(inTab.get('sofa_warned')); } catch { /* nothing kept */ }
  if (!way || location.protocol === 'https:') return;
  inTab.drop('sofa_warned');
  tell({ action:'back' }).catch(() => {});
  // It did open, and this is the way back from there
  try { return await fetch(way.ready, { mode:'no-cors', cache:'no-store', signal:AbortSignal.timeout(3000) }); } catch { /* it did not */ }
  showPhone('back', t('phone.not_open'), h('p', null, t('phone.no_harm')),
    h('div.stk', null, h('button.btn.go', { id:'tryAgain', onclick:() => goOn(way) }, t('phone.try_again')),
      h('button.btn', { id:'stepsAgain', onclick:() => showSteps(way) }, t('phone.again_steps'))),
    h('p.m', null, t('phone.closed_way')));
}
addEventListener('pageshow', event => event.persisted && cameBack());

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
  await offerTurnOn();
}
/** The bar under the sheet comes with the controls and pushes it up: on a slow phone a tap meant for the button then lands
    on the bar. So the bar is drawn first, then the sheet. */
async function offerTurnOn() {
  isOffered = true;
  await refresh();
  await refreshControls();
  if (!sound) showTurnOn();
}

/** Only the person can take a "no" back: where that is done. */
const refused = why => [h('p', { role:'status' }, t(why)),
  h('ol.ph-steps', null, h('li', null, h('span', null, t(why + '_1'), ' ', h('span.ph-at', null, location.hostname))), h('li', null, t(why + '_2')))];

function showTurnOn(why) {
  showPhone('turnOn', t(!why ? 'phone.title' : 'phone.refused'),
    !why ? [h('h3', null, t('phone.odd_over')), h('p', null, t('phone.asks'))] : why === 'phone.failed' ? h('p', { role:'status' }, t(why)) : refused(why),
    h('div.stk', null, h('button.btn.go', { id:'turnOn', onclick:turnOn }, icon('mic'), t(why ? 'phone.try_again' : 'phone.turn_on')),
      why && h('button.btn', { id:'withoutPhone', onclick:without }, t('phone.without'))));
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
/** What the phone really does to the voice, which is all asked off: it is heard now, and only the log can tell. */
function given(track) {
  const has = track.getSettings(), is = value => value === undefined ? 'unsaid' : value ? 'on' : 'off';
  return `echo ${is(has.echoCancellation)} noise ${is(has.noiseSuppression)} gain ${is(has.autoGainControl)} ${has.sampleRate || 0} Hz`;
}
async function openStream() {
  const stream = await navigator.mediaDevices.getUserMedia({ audio:RAW }), track = stream.getAudioTracks()[0];
  track.onended = () => { report('sound_ended'); again().then(showLock); };
  // A call, or another app
  track.onmute = track.onunmute = () => showLock();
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
    const made = { stream, context, sender, frames:Math.round(rate / 50), isDirect:direct, flags:0, isHeard:false, isMuted:false, isUnlocked:false, lock:null };
    if (!direct) {
      await context.audioWorklet.addModule('/sofa-phone-worklet.js');
      rate = context.sampleRate;
      made.node = new AudioWorkletNode(context, 'mic', { numberOfInputs:1, numberOfOutputs:1, channelCount:1, channelCountMode:'explicit',
        processorOptions:{ frames:Math.round(rate / 50) } });
    }
    sound = made;
    sender.onmessage = fromSender;
    report('mic_ok', given(stream.getAudioTracks()[0]));
    report(direct ? 'direct' : 'worklet');
    if (direct) begin(rate, { pieces }, [pieces]);
    else {
      // Too little time would be left for the Wi-Fi: a new store begins empty
      sound.node.port.onmessage = ({ data }) => { if (data.behindMs > 30) { sound.node.port.postMessage({ fresh:true }); connect(); } };
      connect();
      // Safari runs only what leads to the speaker. What the worklet writes there cannot be heard
      sound.node.connect(context.destination);
      context.onstatechange = () => { if (context.state !== 'running' && !document.hidden) context.resume().catch(() => {}); showLock(); };
      const channel = new MessageChannel();
      sound.node.port.postMessage({ to:channel.port1 }, [channel.port1]);
      begin(rate, { blocks:channel.port2 }, [channel.port2]);
    }
    showHearing();
    stayAwake();
  } catch (e) {
    stream?.getTracks().forEach(track => track.stop());
    context?.close();
    sound = null;
    const isRefused = e.name === 'NotAllowedError';
    report(isRefused ? 'mic_refused' : 'mic_failed', e.name);
    showTurnOn(isRefused ? 'phone.refused_' + (IS_APPLE ? 'iphone' : 'android') : 'phone.failed');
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
  showLock();
}

function fromSender({ data }) {
  if (!sound) return;
  if (data.socket === 'open') report('socket_ok');
  if (data.socket === 'refused') report('socket_refused', data.why);
  if (data.way === 'post' && !sound.isPosting) { sound.isPosting = true; report('post'); }
  if (data.slippedMs && sound.node) { sound.node.port.postMessage({ fresh:true }); connect(); }
  if (data.flags !== undefined && data.flags !== sound.flags) {
    sound.flags = data.flags;
    // The song is over: the next one begins locked and heard
    if (!(data.flags & 2)) { if (sound.isMuted) mute(false); sound.isUnlocked = false; }
    if (data.flags & 4 && !sound.isHeard) {
      sound.isHeard = true;
      if (shows === 'hearing' && !sheet.hidden) showHearing();
    }
    showStage();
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
  showLock();
});

// ── While I sing the page is dark and locked: a phone before the mouth is touched by accident. ──
const lock = h('div#phoneLock', { hidden:'', role:'dialog', 'aria-modal':'true', 'aria-labelledby':'lockSays' });
document.body.append(lock);
let battery = null, relock = null;
navigator.getBattery?.().then(found => {
  battery = found;
  found.onlevelchange = found.onchargingchange = () => showStage();
});

/** The phone took the sound away, and only a tap gets it back. */
function isStalled() {
  const track = sound.stream.getAudioTracks()[0];
  return track.readyState === 'ended' || track.muted || sound.context && sound.context.state !== 'running';
}
async function singOn() {
  sound.context?.resume().catch(() => {});
  await again();
  await stayAwake();
  showLock();
}
function mute(isMuted) {
  sound.isMuted = isMuted;
  sound.sender.postMessage({ muted:isMuted });
  showLock();
}
/** Locked again after a while without a touch. */
function unlock() {
  sound.isUnlocked = true;
  showStage();
  toast(t('phone.unlocked'), { label:t('phone.lock'), act:lockNow });
  relockLater();
}
function relockLater() {
  clearTimeout(relock);
  relock = setTimeout(lockNow, 15000);
}
function lockNow() {
  clearTimeout(relock);
  if (sound) sound.isUnlocked = false;
  showStage();
}
addEventListener('pointerdown', () => sound?.isUnlocked && relockLater(), true);
HOLDS.phoneMute = { hold:'phone.hold_mute', again:'phone.tap_mute', act:() => mute(true) };
HOLDS.phoneSing = { hold:'phone.hold_sing', again:'phone.tap_sing', act:() => mute(false) };
HOLDS.phoneUnlock = { hold:'phone.hold_unlock', again:'phone.tap_unlock', act:unlock };

function showLock() {
  document.body.classList.toggle('ph-lock', isLocked());
  if (!isLocked()) {
    if (lock.hidden) return;
    lock.hidden = true;
    el('dock').inert = false;
    return sheetsChanged();
  }
  if (lock.hidden) {
    lock.hidden = false;
    closeSheets();
    closeOpened();
    hideToast();
    document.activeElement?.blur();
    // Drawn anew: the line was drawn before it was known to be locked
    plain.showStage();
  }
  el('stage').classList.add('small');
  for (const id of ['main', 'opened', 'dock']) el(id).inert = true;
  const stalled = isStalled(), heard = sound.flags & 4 && !sound.isMuted, isWeak = !stalled && !sound.isMuted && Boolean(sound.flags & 8);
  const [says, sign] = stalled ? ['phone.not_heard', 'mic-off'] : sound.isMuted ? ['phone.muted', 'mic-off'] : isWeak ? ['phone.weak', 'wifi'] : heard ? ['phone.hears'] : ['phone.listens'];
  const mic = state.mics.find(one => one.mine);
  renew(lock, h('p.ph-says', { id:'lockSays', role:'status', class:sign ? 'wn' : heard ? 'heard' : '', data:{ key:'says' } }, sign && icon(sign, 's'), t(says)),
    stalled ? [h('button.ph-big.stalled', { id:'singOn', data:{ key:'big' }, onclick:singOn, 'aria-label':t('phone.tap_on') }, icon('mic')),
      h('h2', { data:{ key:'on' } }, t('phone.tap_on')), h('p', { data:{ key:'why' } }, t('phone.locked_why'))]
      : [h('div.ph-big', { class:sound.isMuted ? 'muted' : heard ? 'heard' : '', data:{ key:'big' } }, icon('phone')),
        h('h2', { data:{ key:'on' } }, state.me), h('p', { data:{ key:'why' } }, mic ? micName(mic) : '')],
    isWeak && h('p', { id:'weakWhy', data:{ key:'weak' } }, t('phone.weak_why')),
    h('div.ctl', { data:{ key:'keys' } }, !stalled && holdButton(sound.isMuted ? 'phoneSing' : 'phoneMute', '', ring(sound.isMuted ? 'mic' : 'mic-off')), holdButton('phoneUnlock', '', ring('lock'))));
}
showStage = () => {
  plain.showStage();
  showLock();
};

// The words that are there get those of this script
useTexts(Object.keys(T).length ? { lang:language(), texts:T, languages:OPENED.texts.languages } : OPENED.texts);
const token = location.protocol === 'https:' && location.hash.split('#mic=')[1];
if (token) entering = enter(token).catch(() => toast(t('phone.again')));
cameBack();
})();
