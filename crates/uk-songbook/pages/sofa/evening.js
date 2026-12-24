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

// ── Settings: the TV's own pages, row by row. ──
let roomPage = null, roomSections = [], roomBusy = false;
function readRoom() {
  roomPage = null;
  roomRequest({ action:'read' });
}
async function roomRequest(body) {
  if (roomBusy) return;
  roomBusy = true;
  el('roomBody').inert = true;
  el('roomError').dataset.code = '';
  el('roomError').textContent = '';
  try {
    const answer = await call('/api/room', body), data = await answer.json();
    if (answer.ok) roomSections = data;
    else showRefusal('room', data.code);
  } catch { el('roomError').textContent = t('sofa.offline'); }
  finally {
    roomBusy = false;
    el('roomBody').inert = false;
    drawRoom();
  }
}
/** Drawn after an answer only, never by a refresh: nothing is taken from under a finger. */
function drawRoom() {
  const body = el('roomBody'), section = roomSections.find(part => part.page === roomPage);
  if (!section) {
    body.replaceChildren(...roomSections.map(part => h('button.it', { data:{ page:part.page }, onclick() { roomPage = part.page; drawRoom(); scrollTo(0, 0); } },
      t('sofa.room_' + part.page), icon('next'))),
    h('button.btn', { id:'roomTv', style:{ 'margin-top':'12px' }, onclick:() => roomRequest({ action:'openTv' }) }, icon('tv'), t('sofa.room_tv')));
    return;
  }
  const groups = new Map(), made = [];
  for (const row of section.rows) {
    const slot = row.id.match(/^([1-4])[.]/)?.[1], box = roomRow(row, slot);
    if (!slot) { made.push(box); continue; }
    if (!groups.has(slot)) {
      const mic = micOf(Number(slot));
      const group = h('details', null, h('summary.mr', null, mic && badge(mic, 'l'), h('b.tx', null, mic ? micName(mic) : t('sofa.mic_n', slot)), icon('down')));
      group.open = body.dataset.slot === slot;
      group.ontoggle = () => {
        if (group.open) body.dataset.slot = slot;
        else if (body.dataset.slot === slot) delete body.dataset.slot;
      };
      groups.set(slot, group);
      made.push(group);
    }
    groups.get(slot).append(box);
  }
  body.replaceChildren(h('button.btn', { id:'roomBack', onclick:readRoom }, icon('back'), t('sofa.room_' + section.page)), ...made);
  for (const range of body.querySelectorAll('input[type=range]')) range.oninput();
}
function roomRow(row, slot) {
  const title = (slot ? t('sofa.mic_n', slot) + ' · ' : '') + t(row.label);
  const save = value => roomRequest({ action:'change', page:roomPage, id:row.id, value });
  const box = h('div.card', { data:{ setting:row.id } });
  if (row.kind === 'slider') {
    const step = (text, by, name) => h('button.step', { 'aria-label':t(name), onclick:() => save(row.value + by) }, text);
    const value = h('small'), less = step('−', -1, 'sofa.room_less'), more = step('+', 1, 'sofa.room_more');
    const range = h('input', { type:'range', min:0, max:row.steps.length - 1, value:row.value, 'aria-label':title, onchange:() => save(Number(range.value)), oninput() {
      const is = row.steps[range.value];
      value.textContent = T[is] || is;
      range.setAttribute('aria-valuetext', value.textContent);
      filled(range);
      if (row.disabled) return;
      less.disabled = range.value === range.min;
      more.disabled = range.value === range.max;
    } });
    box.append(title + '  ', value, h('div.row', null, less, range, more));
  } else if (row.kind === 'select') {
    const pick = h('select.level', { 'aria-label':title, onchange:() => save(pick.value) });
    for (const option of row.choices) pick.add(new Option(option.key ? t(option.key) : option.value, option.value));
    pick.value = row.value;
    box.append(title, document.createElement('br'), pick);
  } else if (row.kind === 'text') {
    const input = h('input', { type:'text', value:row.value, 'aria-label':title });
    box.append(title, input, h('button.btn', { onclick:() => save(input.value) }, t('sofa.save')));
  } else if (row.kind === 'switch') {
    box.append(h('div.row', null, h('span.tx', null, title), h('button.sw', { 'aria-label':title, 'aria-pressed':row.value, onclick:() => save(!row.value) })));
  } else if (row.kind === 'button') {
    let isAsked = false;
    box.append(h('button.btn', { onclick(event) {
      if (!row.confirm || isAsked) return save(null);
      isAsked = true;
      event.currentTarget.textContent = t('sofa.room_confirm');
    } }, title));
  } else box.append(title + ' · ' + row.text);
  if (row.disabled) for (const node of box.querySelectorAll('button, input, select')) node.disabled = true;
  return box;
}
function showRefusal(feature, code = 'failed') {
  const error = el(feature + 'Error');
  error.dataset.code = code;
  error.textContent = t(`sofa.${feature}_${code}`);
}

// ── Making a song that is not here. ──
let source = null, jobId = inTab.get('sofa_job'), makingRequest = false;
// The last job that failed: its video is still known
let failedJob = null;
function makeButtons(isOff) {
  for (const id of ['makeFind', 'makeStart', 'makeStop', 'makeAgain']) el(id).disabled = isOff || id === 'makeStart' && !chosen.length;
}
/** In the phone's language; where only the engine knows, its own sentence. */
function whyNot({ reason, said }) {
  if (reason !== 'other') return t('sofa.make_why_' + reason);
  return said ? t('sofa.make_failed_because', said) : t('sofa.make_failed');
}
async function make(body, receive) {
  if (makingRequest) return;
  makingRequest = true;
  el('makeError').dataset.code = '';
  el('makeError').textContent = '';
  makeButtons(true);
  try {
    const answer = await call('/api/make', body), data = await answer.json();
    if (answer.ok) receive(data);
    else if (data.code === 'singers') {
      await singersRefused(data.message);
      el('makeError').textContent = el('whoError').textContent;
    } else {
      if (data.code === 'gone') rememberJob(null);
      showRefusal('make', data.code);
      if (data.failure) el('makeError').textContent = whyNot(data.failure);
    }
  } catch { el('makeError').textContent = t('sofa.offline'); }
  finally {
    makingRequest = false;
    makeButtons(false);
  }
}
/** What can be done now: with a video chosen it can be made, one being made can be stopped; for both somebody sings. */
function showMaking() {
  const isChosen = !jobId && !el('makeOptions').hidden;
  el('makeForm').hidden = Boolean(jobId);
  el('makeStop').hidden = !jobId;
  el('makeWho').hidden = !jobId && !isChosen;
  el('makeStart').hidden = el('makeHint').hidden = !isChosen;
}
function openMake() {
  showSheet('makeSheet');
  showMaking();
  if (jobId) return checkJob();
  el('makeQuery').value ||= el('search').value;
  pickSingers(state.soloDefaults);
}
function findVideo() {
  const query = el('makeQuery').value.trim();
  if (!query) return el('makeQuery').focus();
  el('videos').replaceChildren();
  el('makeOptions').hidden = true;
  el('makeProgress').replaceChildren();
  el('makeProgress').dataset.step = '';
  showFailure(null);
  showMaking();
  make({ action:'search', query }, results => {
    if (!results.length) return el('makeError').textContent = t('sofa.make_empty');
    const pick = (video, button) => {
      source = video.source;
      for (const other of el('videos').children) { other.classList.toggle('on', other === button); other.setAttribute('aria-pressed', other === button); }
      el('makeOptions').hidden = false;
      showMaking();
    };
    el('videos').replaceChildren(...results.map(video => h('button.chip', { onclick:event => pick(video, event.currentTarget) }, video.title, h('small', null, clock(video.durationSec)))));
    pick(results[0], el('videos').firstChild);
  });
}
function pasteWords(on) {
  el('makeWords').hidden = !on;
  el('wordsFrom').querySelectorAll('button').forEach((button, i) => { button.classList.toggle('on', Boolean(i) === on); button.setAttribute('aria-pressed', Boolean(i) === on); });
}
function startMaking() {
  const words = el('makeWords').hidden ? null : el('makeWords').value.trim();
  if (words === '') return el('makeWords').focus();
  make({ action:'start', client, source, words, singers:sentSingers() }, showJob);
}
/** Who sings the song being made, kept at once, after what is just asked. */
async function keepMakers(id, singers) {
  while (makingRequest) await new Promise(later => setTimeout(later, 100));
  await make({ action:'singers', id, singers }, job => {
    showJob(job);
    if (job.step === 'queued') toast(t('sofa.singers_in_queue'));
  });
}
function checkJob() { return make({ action:'status', id:jobId }, showJob); }
function stopMaking() { return make({ action:'stop', id:jobId }, showJob); }
function showFailure(job) {
  const failure = job?.failure;
  failedJob = failure?.retry ? job.id : null;
  el('makeWhy').dataset.reason = failure?.reason || '';
  say(el('makeWhy'), failure ? whyNot(failure) : '');
  el('makeAgain').hidden = !failedJob;
  el('againWords').hidden = !failedJob || !['no_words', 'lyrics_service'].includes(failure.reason);
  if (!failure) el('againWords').value = '';
}
function makeAgain() {
  const words = el('againWords').hidden ? '' : el('againWords').value.trim();
  // Looked up once more, the same words are not there either
  if (!words && el('makeWhy').dataset.reason === 'no_words') return el('againWords').focus();
  make({ action:'retry', id:failedJob, words:words || null }, showJob);
}
function rememberJob(id) {
  jobId = id;
  if (id) inTab.set('sofa_job', id); else inTab.drop('sofa_job');
  showMaking();
}
const STEPS = ['download', 'split', 'words', 'notes', 'check'];
function showJob(job) {
  const current = STEPS.indexOf(job.step), waits = job.step === 'waiting', progress = el('makeProgress');
  rememberJob(current < 0 && !waits ? null : job.id);
  showFailure(job);
  progress.dataset.step = job.step;
  if (!jobId) {
    renew(progress, h('b', null, job.title), !job.failure && ' · ' + t('sofa.make_' + job.step));
    el('makeOptions').hidden = true;
    el('videos').replaceChildren();
    el('makeWords').value = '';
    showMaking();
    if (!el('makeSheet').hidden && el('whoSheet').hidden) pickSingers(state.soloDefaults);
    return;
  }
  // What somebody is just choosing stays
  const isOther = picking?.job !== job.id || picking.from !== JSON.stringify(job.singers) && el('whoSheet').hidden;
  if (isOther && !sendingSingers && !el('makeSheet').hidden) {
    pickSingers(job.singers, { send:singers => keepMakers(job.id, singers) });
    picking.job = job.id;
  }
  if (waits) {
    const at = new Date(Date.now() + job.waitSec * 1000).toLocaleTimeString(language(), { hour:'2-digit', minute:'2-digit' });
    say(el('makeWhy'), t('sofa.make_waiting', at));
  }
  const stepIcon = i => i < current ? icon('check') : i === current ? icon('loader', 'spin') : h('span.i');
  renew(progress, h('b', null, job.title),
    !waits && STEPS.map((step, i) => h('div.mr', { data:{ key:step }, class:i > current ? 'off' : '' }, stepIcon(i), t('sofa.make_' + step))),
    !waits && job.remainingSec > 0 && h('div.m', { data:{ key:'eta' } }, t('sofa.make_eta', Math.ceil(job.remainingSec / 60))));
}

// ── Tonight: who sang how much, and what I sang, to sing it again. ──
let tonight = null;
async function refreshTonight() {
  try {
    const answer = await call('/api/tonight');
    if (!answer.ok) return;
    tonight = await answer.json();
    showTonight();
  } catch { /* the line at the top says it */ }
}
/** A singer of a score: their name, or the microphone that sang without one. */
function scorer(one) {
  const slot = one.mic || one.playerId, mic = one.name ? null : micOf(slot);
  return one.name ? [one.name === state.me ? t('sofa.me', one.name) : one.name] : [badge(mic), ' ', mic ? micName(mic) : t('sofa.mic_n', slot)];
}
function showTonight() {
  if (!tonight || !state) return;
  renew(el('scores'), tonight.singers.map(ranked => h('div.it', { data:{ key:ranked.name || 'm' + (ranked.mic || ranked.playerId) },
    class:ranked.name && ranked.name === state.me ? 'me' : '' }, h('span.t', null, scorer(ranked)), h('span.score', null, number(ranked.score)))));
  el('noScores').hidden = tonight.singers.length > 0;
  const mySung = tonight.songs.flatMap(song => song.singers.filter(one => one.name === state.me).map(one => ({ song, one })));
  el('mySongsBox').hidden = !mySung.length;
  renew(el('mySongs'), mySung.map(({ song, one }) => {
    const again = charts.get(song.songId) || library?.find(found => found[1] === song.title && found[2] === song.artist);
    const share = one.share === null ? '–' : Math.round(one.share * 100), parts = !again?.[9] ? [] : one.voice === -1 ? [0, 1] : [one.voice];
    return h('div.it', null, h('span.meta', null, h('span.t', null, song.title), h('small', null, song.artist + ' · ' + t('sofa.song_points', number(one.score), share)),
      parts.map(voice => partLine(partName(again[8], voice)))), again && h('button.x', { onclick:() => openSong(again) }, t('sofa.again')));
  }));
}

// ── The end of the evening: a question, then its summary, as on the TV. ──
function askEvening() {
  el('eveningError').textContent = '';
  el('eveningAsk').hidden = false;
  el('eveningSummary').hidden = true;
  showSheet('eveningSheet');
}
function closeEvening() { hideSheet('eveningSheet'); }
async function endEvening() {
  const error = el('eveningError');
  error.textContent = '';
  el('eveningEnd').disabled = true;
  try {
    const answer = await call('/api/evening', { action:'end' }), found = await answer.json();
    if (answer.ok) {
      if (found) showEvening(found);
      else { closeEvening(); toast(t('sofa.evening_cleared')); }
      refreshTonight();
      refresh();
    } else error.textContent = t('sofa.evening_' + found.code);
  } catch { error.textContent = t('sofa.offline'); }
  finally { el('eveningEnd').disabled = false; }
}
function percent(share) { return share === null ? '–' : Math.round(share * 100) + ' %'; }
function summaryRow(big, small, right) {
  return h('div.it', null, h('span.meta', null, h('span.t', null, big), h('small', null, small)), h('span.score', null, right));
}
function showEvening(over) {
  el('eveningCount').textContent = counted('sofa.evening_songs', over.songs.length);
  renew(el('eveningBest'), over.best && [h('div.lbl', null, t('sofa.evening_best')),
    summaryRow(scorer(over.best), over.bestTitle + ' · ' + over.bestArtist, number(over.best.score))]);
  renew(el('eveningSingers'), over.singers.map(who => summaryRow(scorer(who), counted('sofa.evening_songs', who.songs), percent(who.average))));
  renew(el('eveningSongs'), over.songs.map(sung => summaryRow(sung.title, [sung.artist, sung.singers.map(one => [' · ', scorer(one), ' ' + number(one.score)])], '')));
  el('eveningAsk').hidden = true;
  el('eveningSummary').hidden = false;
  // The state may have come first and closed it: nobody has a name any more
  showSheet('eveningSheet');
  el('eveningSheet').firstElementChild.scrollTop = 0;
}
