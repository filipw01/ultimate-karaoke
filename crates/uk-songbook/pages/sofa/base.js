'use strict';
// ── What the phone keeps. Where storage is blocked (a strict browser, some private windows) even naming `localStorage` throws
// a SecurityError, and a full one throws when written: the page then remembers for as long as it is open. ──
function keeper(kind) {
  const here = new Map();
  let store = null;
  try { store = window[kind]; } catch { /* blocked */ }
  return {
    get(key) {
      if (here.has(key)) return here.get(key);
      try { return store.getItem(key); } catch { return null; }
    },
    set(key, value) {
      try { store.setItem(key, value); here.delete(key); } catch { here.set(key, String(value)); }
    },
    drop(key) {
      here.delete(key);
      try { store.removeItem(key); } catch { /* blocked */ }
    },
  };
}
const onPhone = keeper('localStorage'), inTab = keeper('sessionStorage');

const randomId = bytes => Array.from(crypto.getRandomValues(new Uint8Array(bytes)), b => b.toString(16).padStart(2, '0')).join('');
// The phone's random id: which singer is this phone. Never shown, not tied to the name.
let client = onPhone.get('sofa_client');
if (!client) onPhone.set('sofa_client', client = randomId(12));
const el = id => document.getElementById(id);
let pin = inTab.get('sofa_pin') || '';
let state = null, controls = null;

// ── Making and renewing parts of the page. ──
/** An element: `h('button.btn.go#start', { onclick, data:{ id } }, …what is in it)`. */
function h(what, set, ...inside) {
  const [tag, ...more] = what.split(/(?=[.#])/);
  const made = document.createElement(tag);
  for (const part of more) if (part[0] === '#') made.id = part.slice(1); else made.classList.add(part.slice(1));
  for (const [name, value] of Object.entries(set || {})) {
    if (value === null || value === undefined) continue;
    if (name.startsWith('on')) made[name] = value;
    else if (name === 'data') Object.assign(made.dataset, value);
    else if (name === 'style') for (const [one, is] of Object.entries(value)) made.style.setProperty(one, is);
    else if (name === 'class') made.className += ' ' + value;
    else if (name === 'disabled') made.disabled = value;
    else made.setAttribute(name, value);
  }
  made.append(...inside.flat(9).filter(one => one !== null && one !== undefined && one !== false));
  return made;
}
const SVG = document.querySelector('svg').namespaceURI;
function icon(name, size = '') {
  const made = document.createElementNS(SVG, 'svg'), use = document.createElementNS(SVG, 'use');
  made.setAttribute('class', 'i ' + size);
  use.setAttribute('href', '#i-' + name);
  made.append(use);
  return made;
}

const HANDLERS = ['onclick', 'onchange', 'oninput', 'onkeydown', 'onpointerdown', 'onpointerup', 'onpointercancel', 'oncontextmenu'];
const keyOf = node => node.dataset?.key;
const isSame = (old, node) => old.nodeType === node.nodeType && old.nodeName === node.nodeName && old.id === node.id
  && keyOf(old) === keyOf(node) && old.dataset?.cover === node.dataset?.cover;
/** Makes what is in `box` like `nodes` by changing what is there: a refresh takes away neither the finger's button, nor the
    focus, a place in a list or a cover that is there already. `data-live` belongs to the element, not to the refresh. */
function renew(box, ...nodes) {
  nodes = nodes.flat(9).filter(one => one !== null && one !== undefined && one !== false)
    .map(one => one instanceof Node ? one : document.createTextNode(one));
  const keyed = new Map();
  for (const child of box.children) if (keyOf(child)) keyed.set(keyOf(child), child);
  let at = box.firstChild;
  for (const node of nodes) {
    const key = keyOf(node), old = key ? keyed.get(key) : at && !keyOf(at) ? at : null;
    if (!old || !isSame(old, node)) { box.insertBefore(node, at); continue; }
    if (old === at) at = at.nextSibling; else box.insertBefore(old, at);
    likeThat(old, node);
  }
  while (at) { const after = at.nextSibling; at.remove(); at = after; }
  watchCovers(box);
}
function likeThat(old, node) {
  if (old.nodeType !== Node.ELEMENT_NODE) { if (old.data !== node.data) old.data = node.data; return; }
  for (const name of HANDLERS) if (old[name] !== node[name]) old[name] = node[name];
  if (node.dataset?.cover) return;
  for (const { name } of [...old.attributes]) if (name !== 'data-live' && !node.hasAttribute(name)) old.removeAttribute(name);
  for (const { name, value } of node.attributes) if (old.getAttribute(name) !== value) old.setAttribute(name, value);
  renew(old, ...node.childNodes);
}
/** Only what changed: writing the same again would tell a screen reader twice. */
function say(where, text) { if (where.textContent !== text) where.textContent = text; }
function aloud(text) { el('said').textContent = ''; setTimeout(() => el('said').textContent = text, 50); }

// ── Words in the phone's language: the first the phone lists that the app has, unless one was picked here. ──
let T = {};
function t(key, ...values) {
  // Never the bare key, whatever code the TV answers with
  let text = T[key] || T['sofa.not_done'] || '';
  values.forEach((value, i) => { text = text.split('{' + i + '}').join(value); });
  return text;
}
const language = () => document.documentElement.lang || 'en';
/** A text with a count, in the language's plural form: `key_one`, `key_few` where they exist, else `key`. */
function counted(key, count) {
  const form = key + '_' + new Intl.PluralRules(language()).select(count);
  return t(T[form] ? form : key, count);
}
/** "Ania, Ola and Kuba" */
const listed = names => new Intl.ListFormat(language(), { type:'conjunction' }).format(names);

/** The page brings the words of the phone's own language. They stay until those of the picked one are here. */
async function loadTexts() {
  const picked = onPhone.get('sofa_lang');
  if (!Object.keys(T).length) useTexts(OPENED.texts);
  if (picked === OPENED.texts.lang) return useTexts(OPENED.texts);
  if (!picked || picked === language()) return;
  try {
    const answer = await fetch('/api/texts?lang=' + encodeURIComponent(picked));
    const found = answer.ok ? await answer.json() : null;
    if (found?.texts && found.lang) return useTexts(found);
  } catch { /* the words that are here stay */ }
  el('langPick').value = language();
}
function useTexts(found) {
  T = found.texts;
  document.documentElement.lang = found.lang;
  el('langPick').replaceChildren(...found.languages.map(one => new Option(one.name, one.code, false, one.code === found.lang)));
  el('langName').textContent = found.languages.find(one => one.code === found.lang)?.name || '';
  for (const one of document.querySelectorAll('[data-t]')) if (T[one.dataset.t]) one.textContent = T[one.dataset.t];
  for (const one of document.querySelectorAll('[data-tp]')) if (T[one.dataset.tp]) one.placeholder = T[one.dataset.tp];
  for (const one of document.querySelectorAll('[data-ta]')) if (T[one.dataset.ta]) one.setAttribute('aria-label', T[one.dataset.ta]);
}

async function pickLanguage(code) {
  onPhone.set('sofa_lang', code);
  await loadTexts();
  forgetRows();
  show();
  showSongs(false);
  if (tab === 'roomView') drawRoom();
}

// ── Talking to the TV. Every call carries the PIN; 401 and 429 open the PIN view. ──
// A connection can go silent without an end: a computer with two addresses in one network, a phone that slept. The browser
// would wait for minutes. So what may be asked twice is given up when nothing came for so long, and asked again: the
// browser drops that connection and takes another. A slow answer that keeps coming is left alone.
const PATIENCE_MS = [2000, 2000, 4000, 8000];
let openingTold = false, openingTries = 1;
/** The line at the top: null, or why the TV is not there. It pushes the page down and covers nothing. */
function trying(why) {
  el('trying').hidden = !why;
  if (why) say(el('tryingText'), t(why));
}
/** One question and its whole answer. Throws when nothing came for `patience` ms, or when `giveUp` ends it. */
async function askOnce(path, sent, patience, giveUp = new AbortController()) {
  let silence;
  const heard = () => { clearTimeout(silence); silence = setTimeout(() => giveUp.abort(), patience); };
  try {
    heard();
    const answer = await fetch(path, { ...sent, signal:giveUp.signal });
    const parts = [], reader = answer.body?.getReader();
    while (reader) {
      heard();
      const { done, value } = await reader.read();
      if (done) break;
      parts.push(value);
    }
    return new Response(parts.length ? new Blob(parts) : null, { status:answer.status, headers:answer.headers });
  } finally { clearTimeout(silence); }
}
async function ask(path, sent) {
  for (let attempt = 0; ; attempt++) {
    if (!openingTold) openingTries = Math.max(openingTries, attempt + 1);
    if (attempt) trying('sofa.trying');
    try {
      // Asked again, it goes past the browser's cache: that may still be writing down the answer given up a moment ago, and
      // would let this question wait for the rest of it, on the silent connection
      const answer = await askOnce(path, attempt ? { ...sent, cache:'reload' } : sent, PATIENCE_MS[attempt]);
      trying(null);
      return answer;
    } catch (error) {
      if (attempt === PATIENCE_MS.length - 1) { trying('sofa.offline'); throw error; }
      // Refused or broken off at once
      if (error.name !== 'AbortError') await new Promise(later => setTimeout(later, 300 * (attempt + 1)));
    }
  }
}

// A change that is not answered may have been made or not, so it is given up and never sent again; `noAnswer` says what is
// known then. A song that is looked up and loaded, a folder that is read or a song that is made takes the TV longer: that
// waits on while the TV answers other questions, for a minute at most. A search on YouTube takes up to 150 s.
let changeMs = 10000, slowMs = 60000;
const SEARCH_MS = 155000, THERE_MS = 4000;
const isSlow = (path, body) => ['/api/make', '/api/room', '/api/mic-check'].includes(path) || STARTS.includes(body.action);
/** Whether the TV answers at all; what it shows now is asked for and seen with that. */
const isThere = () => Promise.race([Promise.all([refresh(), refreshControls()]).then(([isHere]) => isHere),
  new Promise(done => setTimeout(done, THERE_MS, false))]);
/** What only reads is asked again when no answer comes; what changes something is sent once. Both throw in the end. `busy`:
    called while the TV is long at it; false: what it shows says the end already. */
async function call(path, body, busy = () => {}) {
  // In the language picked here, which need not be the browser's: the TV words some answers itself
  const sent = body === undefined ? {} : { method:'POST', headers:{ 'Content-Type':'application/json', 'Accept-Language':language() }, body:JSON.stringify(body) };
  sent.headers = Object.assign(sent.headers || {}, { 'X-Pin':pin });
  const reads = body === undefined || ['status', 'read'].includes(body.action);
  const answer = await (reads ? ask(path, sent) : isSlow(path, body) ? askSlowly(path, sent, body.action === 'search' ? SEARCH_MS : slowMs, busy)
    : askOnce(path, sent, changeMs));
  if (answer.status === 401 || answer.status === 429) askPin(answer);
  return answer;
}
async function askSlowly(path, sent, patience, busy) {
  const giveUp = new AbortController();
  let isOver = false, timer = null;
  const look = async () => {
    const isHere = await isThere();
    if (isOver) return;
    if (!isHere || busy() === false) giveUp.abort(); else timer = setTimeout(look, changeMs);
  };
  timer = setTimeout(look, changeMs);
  try { return await askOnce(path, sent, patience, giveUp); }
  finally { isOver = true; clearTimeout(timer); }
}

/** The code a refusal carries. */
async function codeOf(answer, otherwise = 'later') {
  try { return (await answer.json()).message || otherwise; } catch { return otherwise; }
}

let toastTimer = null;
/** The room a message takes over the sheets: they get that much shorter, and what is in them stays where it was. */
function makeRoom(height) {
  const inside = openSheets().map(sheet => [sheet.firstElementChild, sheet.firstElementChild.clientHeight]);
  document.documentElement.style.setProperty('--msg', height + 'px');
  for (const [box, was] of inside) box.scrollTop += was - box.clientHeight;
}
/** A message just above the stage, or at the top while something is open: it lies over no button of a sheet. `also`: a button in
    it, { label, act }. */
function toast(text, also = null) {
  el('toastText').textContent = text;
  const button = el('toastDo');
  button.hidden = !also;
  button.textContent = also?.label || '';
  button.onclick = () => { hideToast(); also.act(); };
  el('toast').classList.add('show');
  makeRoom(openSheets().length ? el('toast').offsetHeight + 8 : 0);
  clearTimeout(toastTimer);
  // A long one takes longer to read
  toastTimer = setTimeout(hideToast, Math.min(12000, Math.max(also ? 6000 : 3500, text.length * 85)));
}
function hideToast() {
  el('toast').classList.remove('show');
  makeRoom(0);
  toastHidden();
}
/** Whoever goes on has read it; one with a button stays for its time. */
function passToast() { if (el('toastDo').hidden) hideToast(); }

// ── Sheets. What lies under one cannot be reached; the stage and the tabs stay. ──
const focusBefore = new Map();
const openSheets = () => [...document.querySelectorAll('.sheet:not([hidden])')];
function showSheet(id) {
  const sheet = el(id);
  if (!sheet.hidden) return;
  // A message would lie over the sheet's buttons; whoever goes on has read it
  hideToast();
  focusBefore.set(id, document.activeElement);
  sheet.hidden = false;
  sheet.firstElementChild.scrollTop = 0;
  sheet.firstElementChild.focus({ preventScroll:true });
  sheetsChanged();
}
function hideSheet(id) {
  const sheet = el(id);
  if (sheet.hidden) return;
  sheet.hidden = true;
  sheetsChanged();
  let before = focusBefore.get(id);
  focusBefore.delete(id);
  // The stage may have drawn its button anew
  if (before?.id && !before.isConnected) before = el(before.id);
  if (before?.isConnected && before !== document.body) before.focus({ preventScroll:true });
}
function sheetsChanged() {
  isUnfolded = false;
  const open = openSheets();
  el('main').inert = open.length > 0 || !el('opened').hidden;
  el('opened').inert = open.length > 0;
  document.documentElement.style.overflow = open.length || !el('opened').hidden ? 'hidden' : '';
  el('dock').classList.toggle('flat', open.length > 0 || !el('opened').hidden);
  const over = open.filter(sheet => ['whoSheet', 'micSheet'].includes(sheet.id)).pop();
  for (const sheet of open) sheet.inert = Boolean(over) && sheet !== over;
  showStage();
}
const CLOSE = { songSheet:() => closeSong(), whoSheet:() => closeWho(), sheet:() => closeSheet(), micSheet:() => closeMic() };
const closeOne = sheet => (CLOSE[sheet.id] || (() => hideSheet(sheet.id)))();
const closeSheets = () => openSheets().forEach(closeOne);
addEventListener('keydown', event => {
  if (event.key !== 'Escape') return;
  const top = openSheets().find(sheet => !sheet.inert);
  if (top) closeOne(top);
  else closeOpened();
});

// ── How the opening went, for the app's log: a slow phone or Wi-Fi, a slow page, a kept list and a load that never
// finished can then be told apart. ──
let openingSince = 0;
function openingWent(from) {
  return JSON.stringify({ ms:Math.round(performance.now() - openingSince), tries:openingTries, from });
}
let openingWas = null;
function tellOpening(from) {
  if (openingTold || openingWas) return;
  const body = openingWas = openingWent(from);
  // Told a little later: what the songs still load comes first.
  setTimeout(() => {
    openingWas = null;
    if (openingTold) return;
    openingTold = from !== 'nowhere';
    ask('/api/opened', { method:'POST', headers:{ 'Content-Type':'application/json', 'X-Pin':pin }, body }).catch(() => {});
  }, 500);
}
function songsCameFrom() {
  const loads = performance.getEntriesByType('resource').filter(one => one.name.includes('/api/library'));
  const size = loads.at(-1)?.transferSize;
  return size === undefined ? 'unknown' : size ? 'sent' : 'kept';
}
addEventListener('pagehide', () => {
  if (openingTold) return;
  openingTold = true;
  navigator.sendBeacon('/api/opened?pin=' + encodeURIComponent(pin), new Blob([openingWas || openingWent('left')], { type:'application/json' }));
});

/** Again and again, but never a second time beside one that still waits, and not while nobody looks at the page. */
function every(ms, work) {
  let busy = false;
  setInterval(async () => {
    if (busy || document.hidden) return;
    busy = true;
    try { await work(); } finally { busy = false; }
  }, ms);
}

// ── The state, every three seconds. ──
/** Whether the TV answered. */
async function refresh() {
  try {
    const answer = await call('/api/state?client=' + client);
    if (answer.ok) {
      state = await answer.json();
      show();
    }
    return true;
  } catch { return false; /* the line at the top says it */ }
}

// The pages of the three tabs, and those that open from Tonight: each keeps the tabs and the stage.
const SUBPAGES = ['peopleView', 'sungView', 'makeView', 'roomView'];
const TABS = ['songsView', 'queueView', 'homeView', ...SUBPAGES];
/** What a page does each time it is opened: `PAGE_OPENS.roomView = readRoom`. */
const PAGE_OPENS = {};
let tab = inTab.get('sofa_tab');
if (!TABS.includes(tab)) tab = 'songsView';
const isJoined = () => !el('tabs').hidden;
function showOnly(view) {
  for (const id of ['pinView', 'joinView', 'overView', ...TABS]) el(id).hidden = id !== view;
  el('tabs').hidden = !TABS.includes(view);
  el('dock').classList.toggle('bare', el('tabs').hidden);
  el('langRow').hidden = !['pinView', 'joinView', 'roomView'].includes(view);
  const lit = SUBPAGES.includes(view) ? 'homeView' : view;
  for (const button of document.querySelectorAll('nav.tabs button')) {
    button.classList.toggle('on', button.dataset.tab === lit);
    if (button.dataset.tab === lit) button.setAttribute('aria-current', 'page'); else button.removeAttribute('aria-current');
  }
  showStage();
}

// Where each page was left
const places = {};
function openTab(view) {
  if (tab === 'roomView') leaveMicCheck();
  if (!el(tab).hidden) places[tab] = scrollY;
  const isAgain = tab === view && !el(view).hidden;
  tab = view;
  inTab.set('sofa_tab', view);
  closeOpened();
  passToast();
  showOnly(view);
  scrollTo({ top:isAgain ? 0 : places[view] || 0, behavior:'instant' });
  PAGE_OPENS[view]?.();
}
/** A tab also closes what lies over the page. */
function tapTab(view) {
  closeSheets();
  openTab(view);
}

function show() {
  // The summary of an evening stays until it is closed
  if (!state || !el('overView').hidden) return;
  if (!state.me) return showJoin();
  // Offered at the next evening
  onPhone.set('sofa_name', state.me);
  was = state.me;
  showHome();
  if (!TABS.some(view => !el(view).hidden)) openTab(tab);
  if (library === null || libraryVersion !== state.libraryVersion) loadLibrary(state.libraryVersion);
  if (numbersVersion !== state.numbersVersion) loadNumbers(state.numbersVersion);
  showStage();
  showSound();
  showWho();
  showSingers();
  showMics();
  // What only more than four microphones need is a script of its own (eight.js). Without it all of them can be chosen too. It
  // has my place on the TV too, which a duet of both voices needs
  if (!eight && (state.mics.length > 4 || state.next?.takes.some(take => take.voice))) document.head.append(eight = h('script', { src:'/sofa-eight.js', onload:show, onerror() { eight = eight.remove(); } }));
  // The phone as a microphone is a script too (phone.js): here once a phone may be wanted
  if (state.phoneMics && (tab === 'peopleView' || !state.mics.some(isFreeReal) || state.mics.some(mic => mic.phone) || inTab.get('sofa_warned'))) loadPhone();
}
let eight;
/** A real microphone I could sing into. */
const isFreeReal = mic => !mic.phone && mic.usable && (mic.holder ? mic.holder === state.me : !mic.unnamedVoice);
let phoneLoad, entering;
const loadPhone = () => phoneLoad ||= new Promise(done => document.head.append(h('script', { src:'/sofa-phone.js',
  onload() { done(); show(); }, onerror() { this.remove(); phoneLoad = null; done(); } })));
PAGE_OPENS.peopleView = () => state?.phoneMics && loadPhone();

/** "0:42" */
function clock(sec) {
  const whole = Math.max(0, Math.floor(sec));
  return Math.floor(whole / 60) + ':' + String(whole % 60).padStart(2, '0');
}
function number(value) { return Number(value).toLocaleString(language()); }

// ── The room the stage and the tabs take, and the on-screen keyboard: the stage's line comes up with it, the tabs do not. ──
let dockWas = '';
function measureDock() {
  const dock = el('dock').getBoundingClientRect(), root = document.documentElement;
  const view = window.visualViewport, isTyping = document.activeElement?.matches('input:not([type=range]), textarea');
  const hiddenBelow = view && isTyping ? root.clientHeight - view.height - view.offsetTop : 0;
  const up = hiddenBelow > 120 ? hiddenBelow - (isJoined() ? 60 : 0) : 0;
  const isGrown = isJoined() && (isBrief || !el('stage').classList.contains('small'));
  const now = [dock.height, up, isGrown].join();
  if (now === dockWas) return;
  dockWas = now;
  root.style.setProperty('--dock', dock.height + 'px');
  if (isGrown || !isJoined()) root.style.setProperty('--tall', dock.height + 'px');
  root.style.setProperty('--kb', up + 'px');
}
new ResizeObserver(measureDock).observe(el('dock'));
window.visualViewport?.addEventListener('resize', measureDock);
window.visualViewport?.addEventListener('scroll', measureDock);
