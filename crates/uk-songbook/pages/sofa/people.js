// ── Microphones: who holds which; Take for me, Give or Pass to anybody, a name for a voice. ──
function micOf(slot) { return (state.mics || []).find(mic => mic.mic === slot); }
function micName(mic) { return mic.name || t('sofa.mic_n', mic.mic); }
/** A microphone's colour with its mark: small in a line of text, `l` and `xl` beside one. */
function badge(mic, size = '') { return h('span.mb', { class:[mic?.color, mic?.mark, size].filter(Boolean).join(' ') }); }

function showMics() {
  renew(el('mics'), (state.mics || []).map(mic => {
    const holder = mic.holder ? (mic.holder === state.me ? t('sofa.me', mic.holder) : mic.holder) : mic.unnamedVoice ? t('sofa.mic_unnamed') : '';
    const about = !mic.usable ? t('sofa.mic_off') : !holder ? t('sofa.mic_free') : mic.singing ? t('sofa.mic_singing', holder) : holder;
    const button = (text, press) => h('button.x', { class:holder ? '' : 'w', data:{ key:'do', mic:mic.mic }, onclick:press }, t(text));
    return h('div.mr', { data:{ key:mic.mic, slot:mic.mic, holder:mic.holder || '', unnamed:mic.unnamedVoice }, class:mic.usable ? '' : 'off' },
      badge(mic, 'l'), h('div.who', null, h('b', null, micName(mic)), h('small', null, about)),
      mic.usable && (mic.unnamedVoice ? button('sofa.name_it', () => openMic(mic, 'name')) : mic.holder ? button('sofa.pass', () => openMic(mic, 'pass'))
        : button('sofa.take', () => micCommand({ action:'take', mic:mic.mic, name:state.me }))),
      mic.usable && !holder && h('button.x', { data:{ key:'give', give:mic.mic }, onclick:() => openMic(mic, 'give') }, t('sofa.give')));
  }));
  const mine = myTake(state.next);
  el('myPlan').hidden = !mine;
  if (mine) {
    const label = mine.mic ? micName(micOf(mine.mic)) : '';
    renew(el('myPlan'), !mine.mic ? t('sofa.next_none') : mine.keeps ? t('sofa.next_keep', label) : mine.from ? t('sofa.next_take', label, mine.from) : t('sofa.next_table', label),
      mine.voice != null && partLine(t('sofa.duet_line', mine.name, mine.voiceName || t('sofa.voice', mine.voice + 1))));
  }
  if (!el('micSheet').hidden && micOpen) showMic();
}
/** From the stage: to the microphones, to take or give one. */
function openMics() {
  closeSheets();
  openTab('homeView');
  scrollTo({ top:el('micsHead').getBoundingClientRect().top + scrollY - 16, behavior:'instant' });
}

// `what`: 'give' a free one, 'pass' a held one, 'name' the voice that holds it.
let micOpen = null;
function openMic(mic, what) {
  if (!mic?.usable) return;
  micOpen = { mic:mic.mic, what, isNew:false };
  el('micError').textContent = '';
  el('micName').value = '';
  showSheet('micSheet');
  showMic();
}
function showMic() {
  const { what, isNew } = micOpen, mic = micOf(micOpen.mic), isNaming = what === 'name';
  if (!mic?.usable) return closeMic();
  say(el('micTitle'), isNaming ? t('sofa.who_is_that') : t('sofa.pass_title', micName(mic)));
  el('micNaming').hidden = el('micSave').hidden = !isNaming && !isNew;
  say(el('micSave'), t(isNaming ? 'sofa.save_name' : 'sofa.give_new'));
  say(el('micClose'), isNaming ? t('sofa.leave_as', micName(mic)) : t('sofa.cancel'));
  let moves = false;
  const people = state.singers.filter(singer => singer.name !== mic.holder).map(({ name }) => {
    const has = !isNaming && state.mics.find(other => other.holder === name);
    moves ||= Boolean(has);
    return h('button.chip', { data:{ key:'n' + name, singer:name }, onclick:() => isNaming ? micNamed(name) : micCommand({ action:'pass', mic:mic.mic, to:{ name } }) },
      name === state.me ? (isNaming ? t('sofa.its_me') : t('sofa.me', name)) : name, has && h('small', null, micName(has)));
  });
  el('micMoves').hidden = !moves;
  renew(el('micPeople'), people, !isNaming && !isNew && h('button.chip', { id:'micOther', data:{ key:'other' }, onclick() {
    micOpen.isNew = true;
    showMic();
    el('micName').focus();
  } }, t('sofa.add_someone')));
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
async function micCommand(body, about) {
  try {
    const answer = await call('/api/mics', body);
    if (!answer.ok) {
      const text = micRefusal(await codeOf(answer), about || body.name || '');
      if (el('micSheet').hidden) toast(text); else el('micError').textContent = text;
    } else closeMic();
    await refresh();
  } catch { toast(t('sofa.offline')); }
}
/** "Is this yours?" */
function answerMine(action) { return micCommand({ action, name:state.me }); }

/** A refusal arrives as a code: "taken", "empty", "mic_name", "unknown", "later". */
async function refusal(answer, name) { return t('sofa.refused_' + await codeOf(answer), name); }

async function join() {
  const name = el('joinName').value;
  el('joinSend').disabled = true;
  try {
    const answer = await call('/api/singers', { action:'join', client, name });
    el('joinError').textContent = answer.ok ? '' : await refusal(answer, name.trim());
    const same = state?.singers.find(one => one.name.toLowerCase() === name.trim().toLowerCase());
    if (!answer.ok && same) askClaim(same);
    if (answer.ok) await refresh();
  } catch { el('joinError').textContent = t('sofa.offline'); }
  finally { el('joinSend').disabled = false; }
}

// ── This phone has no name (yet, or any more): a new one, or one of tonight's. ──
let was = null, claiming = null;
function showJoin() {
  if (el('joinView').hidden) {
    const isSummary = !el('eveningSummary').hidden;
    for (const sheet of openSheets()) if (sheet.id !== 'eveningSheet' || !isSummary) closeOne(sheet);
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
  }
  el('joinTonight').hidden = !state.singers.length;
  renew(el('joinNames'), state.singers.map(singer => h('button.it', { data:{ key:singer.name, claim:singer.name },
    onclick:() => singer.hasPhone ? askClaim(singer) : claim(singer.name, false) }, h('span.t', null, singer.name), h('span.x', null, t('sofa.thats_me')))));
}
function askClaim(singer) {
  claiming = singer.name;
  el('claimTitle').textContent = t('sofa.claim_title', singer.name);
  el('claimHint').textContent = t(singer.hasPhone ? 'sofa.claim_phone' : 'sofa.claim_listed', singer.name);
  el('claimError').textContent = '';
  showSheet('claimSheet');
}
function closeClaim() { hideSheet('claimSheet'); }
async function claim(name, fromPhone) {
  const error = el(el('claimSheet').hidden ? 'joinError' : 'claimError');
  try {
    const answer = await call('/api/singers', { action:'claim', client, name, fromPhone });
    if (answer.ok) { closeClaim(); el('joinError').textContent = ''; return await refresh(); }
    const code = await codeOf(answer);
    // It got a phone since the list was drawn
    if (code === 'has_phone') return askClaim({ name, hasPhone:true });
    error.textContent = t('sofa.refused_' + code, name);
  } catch { error.textContent = t('sofa.offline'); }
}

// ── One name: add somebody without a phone, or rename or remove anybody. The phone's own name changes by joining
// again. ──
let editing = null;
function showSingers() {
  el('nobody').hidden = state.singers.length > 0;
  el('singersHint').hidden = !state.singers.length;
  renew(el('singers'), state.singers.map(singer => h('button.it', { data:{ key:singer.name, singer:singer.name, phone:singer.hasPhone },
    class:singer.name === state.me ? 'me' : '', onclick:() => openSheet(singer) },
  h('span.t', null, singer.name === state.me ? t('sofa.me', singer.name) : singer.name), !singer.hasPhone && h('span.a', null, t('sofa.no_phone')))));
}
function openSheet(singer) {
  editing = singer;
  const isMe = Boolean(singer) && singer.name === state.me;
  el('sheetTitle').textContent = !singer ? t('sofa.add_someone_title') : isMe ? t('sofa.change_my_name') : singer.name;
  el('sheetName').value = singer?.name || '';
  el('sheetError').dataset.code = '';
  el('sheetError').textContent = '';
  el('sheetRemove').hidden = el('sheetNote').hidden = !singer || isMe;
  showSheet('sheet');
  el('sheetName').focus();
}
function closeSheet() {
  hideSheet('sheet');
  editing = null;
}
async function changeSheet(body, name) {
  try {
    const answer = await call('/api/singers', body);
    if (!answer.ok) {
      const code = el('sheetError').dataset.code = await codeOf(answer);
      el('sheetError').textContent = t('sofa.refused_' + code, name);
      return;
    }
    closeSheet();
    await refresh();
  } catch { el('sheetError').textContent = t('sofa.offline'); }
}
function saveSheet() {
  const name = el('sheetName').value;
  if (!editing) return changeSheet({ action:'add', name }, name.trim());
  if (editing.name === state.me) return changeSheet({ action:'join', client, name }, name.trim());
  return changeSheet({ action:'rename', name:editing.name, new:name }, name.trim());
}
function removeSheet() { return changeSheet({ action:'remove', name:editing.name }, editing.name); }

