// ── Microphones: who holds which; Take for me, Give or Pass to anybody, a name for a voice. ──
function micOf(slot) { return (state.mics || []).find(mic => mic.mic === slot); }
function micName(mic) { return mic.name || t('sofa.mic_n', mic.mic); }
/** A microphone's colour with its mark: small in a line of text, `l` and `xl` beside one. */
function badge(mic, size = '') { return h('span.mb', { class:[mic?.color, mic?.mark, size].filter(Boolean).join(' ') }); }
/** The same, large enough for a picture of a microphone in it. */
function micDisc(mic, size = '') { return h('span.pp-disc', { class:size + (mic.usable ? '' : ' idle') }, badge(mic), icon(mic.usable ? 'mic' : 'mic-off')); }
/** Somebody in a list: the first letter of the name. */
const initial = name => h('span.pp-av', { 'aria-hidden':'true' }, [...name][0]?.toUpperCase());

/** A phone's row, once phone.js is there. */
let phoneSlot;
function showMics() {
  renew(el('mics'), (state.mics || []).map(mic => {
    if (mic.phone && phoneSlot) return phoneSlot(mic);
    const holder = mic.holder ? (mic.holder === state.me ? t('sofa.me', mic.holder) : mic.holder) : mic.unnamedVoice ? t('sofa.mic_unnamed') : '';
    const about = !mic.usable ? t('sofa.mic_off') : !holder ? t('sofa.mic_free') : mic.singing ? t('sofa.mic_singing', holder) : holder;
    const button = (text, data, press) => h('button.btn.sm', { data, 'aria-label':t(text) + ': ' + micName(mic), onclick:press }, t(text));
    const main = (text, press) => button(text, { key:'do', mic:mic.mic }, press);
    return h('div.pp-slot', { data:{ key:mic.mic, slot:mic.mic, holder:mic.holder || '', unnamed:mic.unnamedVoice }, class:mic.usable ? '' : 'idle' },
      micDisc(mic), h('span.tx', null, h('b', null, micName(mic)), h('small', null, about)),
      mic.usable && !holder && button('sofa.give', { key:'give', give:mic.mic }, () => openMic(mic, 'give')),
      mic.usable && (mic.unnamedVoice ? main('sofa.name_it', () => openMic(mic, 'name')) : mic.holder ? main('sofa.pass', () => openMic(mic, 'pass'))
        : main('sofa.take', () => micCommand({ action:'take', mic:mic.mic, name:state.me }))));
  }));
  if (!el('micSheet').hidden && micOpen) showMic();
}
/** From the stage: to the microphones, to take or give one. */
function openMics() {
  closeSheets();
  openTab('peopleView');
  scrollTo({ top:0, behavior:'instant' });
}

// `what`: 'give' a free one, 'pass' a held one, 'name' the voice that holds it.
let micOpen = null, micBusy = false;
function openMic(mic, what) {
  if (!mic?.usable) return;
  micOpen = { mic:mic.mic, what, isNew:false };
  el('micError').textContent = '';
  el('micName').value = '';
  showSheet('micSheet');
  showMic();
  if (state.phoneMics) loadPhone();
}
/** Drawn again with every state: the sheet follows what others do, and goes when the microphone is switched off. */
function showMic() {
  const { what, isNew } = micOpen, mic = micOf(micOpen.mic), isNaming = what === 'name';
  if (!mic?.usable) return closeMic();
  say(el('micTitle'), isNaming ? t('sofa.who_is_that') : t('sofa.pass_title', micName(mic)));
  renew(el('micDisc'), micDisc(mic, 'xl'));
  say(el('micAbout'), isNaming ? t('sofa.voice_heard', micName(mic)) : '');
  el('micName').hidden = el('micDo').hidden = !isNaming && !isNew;
  say(el('micSave'), t(isNaming ? 'sofa.save_name' : 'sofa.give_new'));
  say(el('micClose'), isNaming ? t('sofa.leave_as', micName(mic)) : t('sofa.cancel'));
  const people = isNew ? [] : state.singers.filter(singer => singer.name !== mic.holder);
  el('micPeople').className = isNaming ? 'wrap pp-chips' : '';
  if (isNaming) return renew(el('micPeople'), people.map(({ name }) => h('button.chip', { data:{ key:'n' + name, singer:name }, onclick:() => micNamed(name) },
    name === state.me ? t('sofa.its_me') : name)));
  renew(el('micPeople'), people.map(({ name }) => {
    // One microphone each: whoever has another one puts it down
    const has = state.mics.find(other => other.holder === name);
    return h('button.lrow.pp-who', { data:{ key:'n' + name, singer:name, moves:Boolean(has) }, onclick:() => micCommand({ action:'pass', mic:mic.mic, to:{ name } }) },
      initial(name), h('span.tx', null, h('b', null, name === state.me ? t('sofa.me', name) : name), has && h('small', null, t('sofa.puts_down', micName(has)))));
  }), !isNew && h('button.lrow.pp-who', { id:'micOther', data:{ key:'other' }, onclick() {
    micOpen.isNew = true;
    showMic();
    el('micName').focus();
  } }, h('span.pp-av', null, icon('plus')), h('span.tx', null, h('b', null, t('sofa.add_someone')), h('small', null, t('sofa.new_name')))));
}
function closeMic() {
  hideSheet('micSheet');
  micOpen = null;
}
/** A typed name: the voice is called so, or the microphone goes to them (somebody new needs no phone). */
function micNamed(name) {
  const { mic, what } = micOpen;
  if (!name.trim()) return el('micError').textContent = micRefusal('empty');
  return micCommand(what === 'name' ? { action:'name', mic, name } : { action:'give', mic, name }, name.trim());
}
/** A refusal is a code; "unknown_mic|4" carries what it is about. */
function micRefusal(code, about) {
  const [kind, value] = String(code).split('|');
  if (['empty', 'taken', 'mic_name'].includes(kind)) return t('sofa.refused_' + kind, about);
  if (['unknown_mic', 'unknown_singer'].includes(kind)) return t('sofa.queue_' + kind, value);
  return t('sofa.mic_' + kind);
}
/** Said where it was tapped: in the open sheet, else as a message. A change is sent once, so a second tap waits for the first. */
async function micCommand(body, about) {
  if (micBusy) return;
  micBusy = true;
  const wrong = text => { if (el('micSheet').hidden) toast(text); else el('micError').textContent = text; };
  try {
    const answer = await call('/api/mics', body);
    if (answer.ok) closeMic();
    else if (![401, 429].includes(answer.status)) wrong(micRefusal(await codeOf(answer), about || body.name || ''));
  } catch { return noAnswer(wrong); }
  finally { micBusy = false; }
  await refresh();
}
/** "Is this yours?" */
function answerMine(action) { return micCommand({ action, name:state.me }); }

// ── The PIN (D23): asked for by any answer that wants one, also in the middle of the evening. ──
let pinTimer = null, pinBusy = false;
function askPin(answer) {
  stopListening();
  for (const sheet of openSheets()) sheet.hidden = true;
  closeOpened();
  sheetsChanged();
  showOnly('pinView');
  showWall();
  const until = Date.now() + (answer.status === 429 ? 1000 * Number(answer.headers.get('Retry-After')) : 0);
  const tick = () => {
    const left = Math.ceil((until - Date.now()) / 1000);
    el('pinSend').disabled = left > 0;
    if (left > 0) say(el('pinError'), t('sofa.pin_wait', Math.floor(left / 60) + ':' + String(left % 60).padStart(2, '0')));
    else { clearInterval(pinTimer); say(el('pinError'), answer.status === 401 && pin ? t('sofa.pin_wrong') : ''); }
  };
  clearInterval(pinTimer);
  pinTimer = setInterval(tick, 500);
  tick();
}
async function sendPin() {
  // A second tap would count as a second wrong one
  if (el('pinSend').disabled || pinBusy) return;
  pinBusy = true;
  pin = el('pinInput').value.trim();
  try { if (!(await call('/api/verify-pin')).ok) return; } catch { return say(el('pinError'), t('sofa.offline')); }
  finally { pinBusy = false; }
  inTab.set('sofa_pin', pin);
  // The time spent on the PIN is not the page's
  if (!openingTold) openingSince = performance.now();
  // The songs come while the name is typed
  if (!library) songsAhead = ask('/api/library?v=' + OPENED.library, { headers:{ 'X-Pin':pin } }).catch(() => null);
  refresh();
}

/** A refusal arrives as a code: "taken", "empty", "mic_name", "unknown", "later". */
async function refusal(answer, name) { return t('sofa.refused_' + await codeOf(answer), name); }

async function join() {
  const name = el('joinName').value;
  if (el('joinSend').disabled) return;
  el('joinSend').disabled = true;
  try {
    const answer = await call('/api/singers', { action:'join', client, name });
    el('joinError').textContent = answer.ok ? '' : await refusal(answer, name.trim());
    const sameNow = () => state?.singers.find(one => one.name.toLowerCase() === name.trim().toLowerCase());
    // Taken a moment ago, the list here does not have it yet
    if (!answer.ok && !sameNow()) await refresh();
    if (!answer.ok && sameNow()) askClaim(sameNow());
    if (answer.ok) refresh();
  } catch { noAnswer(text => el('joinError').textContent = text); }
  finally { el('joinSend').disabled = false; }
}

// ── The covers behind the first page. Drawn ones at once; the songs' own only when the list is here anyway, one of an artist. ──
const WALL = 12;
let wallSongs = null;
async function showWall() {
  const box = el('ppWall'), put = covers => renew(box, h('div', null, covers));
  if (!box.firstChild) put(Array.from({ length:WALL }, (_, i) => cover(null, { title:'a'.repeat(i + 1), artist:'a' + String.fromCharCode(97 + i) })));
  if (!state || wallSongs) return;
  wallSongs = library || [];
  // The list the page asked for ahead: a copy, as the songs read it too
  if (!library) try { wallSongs = (await (await songsAhead).clone().json()).songs; } catch { /* the drawn ones stay */ }
  const artists = new Map(wallSongs.filter(row => row[10]).map(row => [row[2], row]));
  const found = [...artists.values()];
  if (found.length >= WALL / 2) put(Array.from({ length:WALL }, (_, i) => cover(found[i % found.length])));
}

// ── This phone has no name (yet, or any more): a new one, or one of tonight's. ──
let was = null, claiming = null;
function showJoin() {
  if (el('joinView').hidden) {
    closeSheets();
    closeOpened();
    el('joinName').value = onPhone.get('sofa_name') || '';
    const isElsewhere = was && state.singers.some(singer => singer.name === was);
    el('joinError').textContent = isElsewhere ? t('sofa.name_moved', was) : '';
    was = null;
    // Whoever joins now begins with the songs
    tab = 'songsView';
    inTab.set('sofa_tab', tab);
    showOnly('joinView');
    scrollTo(0, 0);
    showWall();
  }
  el('joinTonight').hidden = !state.singers.length;
  renew(el('joinNames'), state.singers.map(singer => {
    const held = (state.mics || []).find(mic => mic.usable && mic.holder === singer.name);
    return h('button.chip', { data:{ key:singer.name, claim:singer.name }, onclick:() => singer.hasPhone ? askClaim(singer) : claim(singer.name, false) },
      held && badge(held), singer.name);
  }));
}
function askClaim(singer) {
  claiming = singer.name;
  el('claimTitle').textContent = t('sofa.claim_title', singer.name);
  el('claimHint').textContent = t(singer.hasPhone ? 'sofa.claim_phone' : 'sofa.claim_listed', singer.name);
  el('claimError').textContent = '';
  showSheet('claimSheet');
  // Asked by "Come in", which is locked while it waits
  if (focusBefore.get('claimSheet') === document.body) focusBefore.set('claimSheet', el('joinSend'));
}
function closeClaim() { hideSheet('claimSheet'); }
let claimBusy = false;
async function claim(name, fromPhone) {
  if (claimBusy) return;
  claimBusy = true;
  const error = el(el('claimSheet').hidden ? 'joinError' : 'claimError');
  try {
    const answer = await call('/api/singers', { action:'claim', client, name, fromPhone });
    if (answer.ok) { closeClaim(); el('joinError').textContent = ''; return refresh(); }
    const code = await codeOf(answer);
    // It got a phone since the list was drawn
    if (code === 'has_phone') return askClaim({ name, hasPhone:true });
    error.textContent = t('sofa.refused_' + code, name);
  } catch { noAnswer(text => error.textContent = text); }
  finally { claimBusy = false; }
}

/** What was said about a name goes when another one is typed. */
addEventListener('input', event => { if (['joinName', 'micName', 'sheetName'].includes(event.target.id)) el(event.target.id.replace('Name', 'Error')).textContent = ''; }, true);

// ── One name: add somebody without a phone, or rename or remove anybody. The phone's own name changes by joining
// again. ──
let editing = null;
function showSingers() {
  // A name was taken, though its answer never came: nothing left to ask
  closeClaim();
  renew(el('singers'), state.singers.map(singer => h('button.lrow', { data:{ key:singer.name, singer:singer.name, phone:singer.hasPhone },
    'aria-description':t('sofa.singers_hint'), class:singer.name === state.me ? 'me' : '', onclick:() => openSheet(singer) },
  initial(singer.name), h('span.tx', null, h('b', null, singer.name === state.me ? t('sofa.me', singer.name) : singer.name), !singer.hasPhone && h('small', null, t('sofa.no_phone'))), icon('pencil'))));
}
function openSheet(singer) {
  editing = singer;
  const isMe = Boolean(singer) && singer.name === state.me;
  el('sheetTitle').textContent = !singer ? t('sofa.add_someone_title') : isMe ? t('sofa.change_my_name') : singer.name;
  el('sheetName').value = singer?.name || '';
  el('sheetError').dataset.code = '';
  el('sheetError').textContent = '';
  el('sheetSave').textContent = t(singer ? 'sofa.save_name' : 'sofa.add');
  el('sheetAdd').hidden = Boolean(singer);
  el('sheetOut').hidden = !singer || isMe;
  if (singer) {
    el('sheetRemove').querySelector('b').textContent = t('sofa.remove_from', singer.name);
    el('sheetNote').textContent = t('sofa.remove_hint', singer.name);
  }
  showSheet('sheet');
  el('sheetName').focus();
}
function closeSheet() {
  hideSheet('sheet');
  editing = null;
}
async function changeSheet(body, name) {
  const of = editing, isOpen = () => editing === of && !el('sheet').hidden;
  const wrong = text => { if (isOpen()) el('sheetError').textContent = text; else toast(name + ': ' + text); };
  const buttons = [el('sheetSave'), el('sheetRemove')];
  if (buttons[0].disabled) return;
  buttons.forEach(button => button.disabled = true);
  try {
    const answer = await call('/api/singers', body);
    if (!answer.ok) {
      const code = await codeOf(answer);
      if (isOpen()) el('sheetError').dataset.code = code;
      return wrong(t('sofa.refused_' + code, name));
    }
    if (isOpen()) closeSheet();
    refresh();
  } catch { noAnswer(wrong); }
  finally { buttons.forEach(button => button.disabled = false); }
}
function saveSheet() {
  const name = el('sheetName').value;
  if (!editing) return changeSheet({ action:'add', name }, name.trim());
  if (editing.name === state.me) return changeSheet({ action:'join', client, name }, name.trim());
  return changeSheet({ action:'rename', name:editing.name, new:name }, name.trim());
}
function removeSheet() { return changeSheet({ action:'remove', name:editing.name }, editing.name); }
