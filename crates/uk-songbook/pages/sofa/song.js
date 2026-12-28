// ── Who sings: names of tonight or a microphone's unnamed voice, one or more, as many as there are microphones (four with
// fewer); in a duet each in a voice. A chosen singer is { name } or { mic }, with its voice. ──
let song = null, chosen = [], whoLeft = null;
// Songs on their way into the queue, from their sheet or by the + beside them: one tap counts until its answer is there
const adding = new Set();
// What is chosen for: `duet`, the names of its `parts`; `send`: keeps a choice at once (a song in the queue or being made) and
// says whether it did, null for a song that is not added yet; `isLate`: said when it is too late.
let picking = null;
function pickSingers(singers, { duet = false, parts = null, send = null } = {}) {
  chosen = singers.map(one => ({ ...one, voice:one.voice ?? null }));
  picking = { duet, parts, send, from:JSON.stringify(singers) };
  whoLeft = null;
  forgetGone();
  whoError('');
  showWho();
}
function whoError(text) {
  say(el('whoError'), text);
  say(el('songError'), text);
}
/** As the server takes them. */
function sentSingers() {
  return chosen.map(pick => Object.assign(pick.mic ? { mic:pick.mic } : { name:pick.name }, pick.voice === null ? {} : { voice:pick.voice }));
}
/** Whoever left meanwhile drops out; `name`: the TV says so, the state here may not know it yet. */
function forgetGone(name) {
  const isHere = pick => pick.mic || pick.name !== name && state.singers.some(one => one.name === pick.name);
  whoLeft = chosen.find(pick => !isHere(pick))?.name || whoLeft;
  chosen = chosen.filter(isHere);
}
/** For what comes late: at the list or the sheet it was asked from if that is still open, else as a message. */
const sayTo = of => text => (picking === of && !(el('whoSheet').hidden && el('songSheet').hidden) ? whoError : toast)(text);
function singersRefused(code, say = whoError) {
  const [kind, value] = String(code).split('|');
  if (kind === 'unknown_singer') {
    forgetGone(value);
    showWho();
    refresh();
  }
  say(t('sofa.queue_' + kind, value));
}

function nameOf(one) { return one.name ? (one.name === state.me ? t('sofa.you') : one.name) : micOf(one.mic) ? micName(micOf(one.mic)) : t('sofa.mic_n', one.mic); }
/** "you and Kuba": me first. */
function namesOf(singers) {
  const isMe = one => Boolean(one.name) && one.name === state.me;
  return listed([...singers.filter(isMe), ...singers.filter(one => !isMe(one))].map(nameOf));
}
function whoLabel(singers) { return singers.length ? t('sofa.sings', namesOf(singers)) : t('sofa.who_sings'); }

/** The list, and the buttons that say who is chosen. */
function showWho() {
  if (!picking) return;
  forgetGone();
  say(el('whoSings').lastElementChild, whoLabel(chosen));
  const isAdding = adding.has(song?.[0]);
  el('singNext').disabled = el('singLater').disabled = isAdding;
  el('whoAdd').disabled = isAdding || !chosen.length;
  if (!el('whoSheet').hidden) showVoices();
}
function openWho() {
  el('whoFoot').hidden = el('songSheet').hidden;
  showSheet('whoSheet');
  showVoices();
}
function closeWho() {
  hideSheet('whoSheet');
  if (picking?.isAlone) picking = null;
}

function showVoices() {
  forgetGone();
  const people = state.singers.map(singer => ({ name:singer.name, level:singer.difficulty || '' }))
    .concat((state.mics || []).filter(mic => mic.usable && mic.unnamedVoice || chosen.some(pick => pick.mic === mic.mic)).map(mic => ({ mic:mic.mic })));
  renew(el('voices'), people.map(voiceRow));
  for (const level of el('voices').querySelectorAll('.level'))
    if (document.activeElement !== level && !level.disabled) level.value = level.dataset.level;
  el('swapVoices').hidden = !picking.duet || !chosen.length;
}
/** Somebody to choose, with their voice, how hard it is for them and their microphone. */
function voiceRow(one) {
  const pick = chosen.find(other => isOne(other, one)), key = one.name ? 'n' + one.name : 'm' + one.mic;
  const held = one.mic ? micOf(one.mic) : state.mics.find(mic => mic.usable && mic.holder === one.name);
  const label = one.mic ? [badge(held), ' ', micName(held), ' ', h('small', null, t('sofa.no_name'))] : one.name === state.me ? t('sofa.me', one.name) : one.name;
  return h('div', { data:{ key, person:one.name || '', slot:one.mic || '' } },
    h('div.person', null,
      h('button.pick', { role:'checkbox', 'aria-checked':Boolean(pick), onclick:() => choose(one) }, h('span.ck', null, icon('check')), h('span', null, label)),
      one.name && held && h('button.mp', { 'aria-label':t('sofa.pass_title', micName(held)), onclick:() => openMic(held, 'pass') }, badge(held), h('span', null, micName(held)))),
    pick && (picking.duet || one.name) && h('div.how', null,
      picking.duet && h('div.seg', { role:'group', 'aria-label':nameOf(one) }, [0, 1].map(voice => h('button', { data:{ voice }, class:pick.voice === voice ? 'on' : '',
        'aria-pressed':pick.voice === voice, title:partName(picking.parts, voice), onclick:() => chooseVoice(one, voice) }, partName(picking.parts, voice)))),
      one.name && levelPick(one)));
}
/** How hard it is for this person, tonight; the first choice is the app's own. */
function levelPick({ name, level }) {
  const pick = h('select.level', { 'aria-label':name + ' · ' + t('difficulty.title'), data:{ level }, onchange:event => changeLevel(name, event.target) },
    h('option', { value:'' }, t('sofa.default_level', t('difficulty.' + state.difficulty))),
    ['Easy', 'Medium', 'Hard'].map(value => h('option', { value }, t('difficulty.' + value))));
  pick.value = level;
  return pick;
}
async function changeLevel(name, pick) {
  const of = picking;
  pick.disabled = true;
  whoError('');
  try {
    const answer = await call('/api/singers', { action:'difficulty', name, difficulty:pick.value || null });
    if (!answer.ok) whoError(await refusal(answer, name));
    pick.blur();
    await refresh();
  } catch { noAnswer(sayTo(of)); }
  finally { pick.disabled = false; showVoices(); }
}

function isOne(a, b) { return a.mic ? a.mic === b.mic : a.name === b.name; }
function choose({ name, mic }) {
  const one = mic ? { mic } : { name }, at = chosen.findIndex(pick => isOne(pick, one));
  // A song that has its singers keeps at least one
  if (at >= 0 && chosen.length === 1 && picking.send) return whoError(t('sofa.queue_singers'));
  if (at >= 0) chosen.splice(at, 1);
  else if (chosen.length >= Math.max(4, state.mics.length)) return whoError(t('sofa.most_singers', chosen.length));
  else chosen.push({ ...one, voice:picking.duet ? fewerIn() : null });
  singersChanged();
}
/** The voice with fewer singers. */
function fewerIn() {
  const inFirst = chosen.filter(pick => pick.voice === 0).length;
  return inFirst > chosen.length - inFirst ? 1 : 0;
}
function chooseVoice(one, voice) {
  chosen.find(pick => isOne(pick, one)).voice = voice;
  singersChanged();
}
function swapChosen() {
  for (const pick of chosen) pick.voice = 1 - pick.voice;
  singersChanged();
}
/** A song that waits somewhere already has the choice at once: one after another, the last one counts, also when the list was
    closed or opened for another song meanwhile. */
async function singersChanged() {
  whoError('');
  showWho();
  const of = picking;
  if (!of.send || !chosen.length) return;
  of.wanted = sentSingers();
  if (of.isSending) return;
  of.isSending = true;
  let isKept = false;
  try {
    while (of.wanted) {
      const singers = of.wanted;
      of.wanted = null;
      isKept = await of.send(singers);
    }
    if (isKept && picking === of) aloud(t('sofa.saved'));
  } catch {
    noAnswer(sayTo(of));
  } finally { of.isSending = false; }
}

async function addSomeone() {
  const name = el('someoneName').value, of = picking;
  try {
    const answer = await call('/api/singers', { action:'add', name });
    if (!answer.ok) return whoError(await refusal(answer, name.trim()));
    const added = (await answer.json()).name;
    el('someoneName').value = '';
    await refresh();
    if (picking === of && !chosen.some(pick => pick.name === added)) choose({ name:added });
  } catch { noAnswer(sayTo(of)); }
}

// ── One song. ──
function openSong(picked, surprise = false) {
  stopListening();
  song = picked;
  el('another').hidden = !surprise;
  el('another').disabled = surprise && foundSongs().length < 2;
  closeWords();
  showSongHead();
  showFacts();
  pickSingers(picked[9] ? state.duetDefaults : state.soloDefaults, { duet:Boolean(picked[9]), parts:picked[8] });
  showSheet('songSheet');
  el('songSheet').firstElementChild.scrollTop = 0;
  if (!surprise) findChorus(picked[0]);
}
function showSongHead() {
  el('songTitle').textContent = song[1];
  el('songArtist').textContent = song[2] + (song[9] ? ' · ' + t('sofa.duet') : '');
  el('songSheet').style.setProperty('--t', colourOf(song));
  renew(el('songCover'), cover(song));
  renew(el('songBack'), cover(song));
}
function closeSong() {
  stopListening();
  hideSheet('whoSheet');
  hideSheet('songSheet');
  song = null;
}

/** What the phones thought of it, and how often it was sung. */
function showFacts() {
  const [plays, , liked, accuracy] = numbersOf(song[0]);
  const fact = (key, name, text, spoken) => h('span', { data:{ key }, title:spoken }, icon(name, 'xs'), h('span.sr', null, spoken), h('span', { 'aria-hidden':'true' }, text));
  renew(el('songFacts'),
    liked !== null && fact('liked', 'heart', decimal(liked), t('sofa.fact_liked', decimal(liked))),
    accuracy !== null && fact('accuracy', 'letters', decimal(accuracy), t('sofa.fact_accuracy', decimal(accuracy))),
    plays ? fact('plays', 'mic', plays + '×', counted('sofa.sung', plays)) : h('span', { data:{ key:'plays' } }, t('sofa.never_sung')),
    liked === null && accuracy === null && h('span', { data:{ key:'rated' } }, t('sofa.not_rated')));
}

// ── "Surprise me": a random song of the list as it is searched and filtered now. None comes again before all were shown. ──
const surprised = new Set();
function surpriseMe() {
  if (!library) return;
  const found = foundSongs();
  if (!found.length) return;
  let left = found.filter(row => !surprised.has(row[0]));
  if (!left.length) {
    for (const row of found) surprised.delete(row[0]);
    // A new round does not begin with the song that ended the last one.
    left = found.length > 1 && song ? found.filter(row => row[0] !== song[0]) : found;
  }
  const picked = left[Math.floor(Math.random() * left.length)];
  surprised.add(picked[0]);
  openSong(picked, true);
}

// ── The words, to read before choosing. A line is [text, voice]; no voice: both sing it. ──
function closeWords() {
  el('words').hidden = true;
  el('readWords').classList.remove('on');
  el('readWords').setAttribute('aria-pressed', false);
  el('songSheet').classList.remove('reading');
}
async function readWords() {
  const box = el('words'), picked = song;
  if (!box.hidden) return closeWords();
  box.replaceChildren('…');
  box.hidden = false;
  box.scrollTop = 0;
  el('readWords').classList.add('on');
  el('readWords').setAttribute('aria-pressed', true);
  el('songSheet').classList.add('reading');
  let said;
  try {
    const answer = await call('/api/words?id=' + encodeURIComponent(picked[0]));
    if (answer.ok) said = wordLines((await answer.json()).lines, picked);
    else said = [t(answer.status === 503 ? 'sofa.words_later' : 'sofa.words_none')];
  } catch { said = [t('sofa.offline')]; }
  if (song === picked) box.replaceChildren(...said);
}
/** In a duet each voice has its colour, both together are white. */
function wordLines(lines, picked) {
  let before;
  return lines.flatMap(([text, voice]) => {
    const colour = !picked[9] || voice === null ? '' : 'v' + voice, line = h('div', { class:colour }, text);
    if (!picked[9] || voice === before) return [line];
    before = voice;
    return [h('div.whose', { class:colour }, voice === null ? t('sofa.words_both') : partName(picked[8], voice)), line];
  });
}

// ── Listening on this phone: the whole song as a file with a length, so it plays from anywhere. One sound at a time; it ends
// with the sheet. ──
const listening = new Audio();
const listenerId = randomId(8);
// `jumpTo`: where to go once the length is known, in seconds, or as a part of the whole
let draggingSong = false, chorusSec = null, jumpTo = null;

function stopListening() {
  if (listening.hasAttribute('src')) {
    listening.pause();
    listening.removeAttribute('src');
    listening.load();
  }
  draggingSong = false;
  chorusSec = jumpTo = null;
  el('chorus').hidden = true;
  cannotListen(null);
  showListening();
}
/** Why there is nothing to hear, in the slider's place. */
function cannotListen(why) {
  el('listenError').hidden = !why;
  el('listenTime').hidden = Boolean(why);
  el('listenError').textContent = why ? t(why) : '';
}

function listen() {
  const url = '/api/audio?' + new URLSearchParams({ id:song[0], pin, player:listenerId });
  cannotListen(null);
  // At once, in the tap itself: an iPhone plays nothing otherwise.
  listening.src = url;
  listening.play().catch(error => { if (error.name !== 'AbortError') listeningFailed(url); });
  showListening();
  if (chorusSec === null) findChorus(song[0]);
}

async function findChorus(id) {
  try {
    const answer = await call('/api/chorus?id=' + encodeURIComponent(id));
    if (!answer.ok || song?.[0] !== id) return;
    const { sec } = await answer.json();
    if (song?.[0] !== id) return;
    chorusSec = sec;
    el('chorus').hidden = sec === null;
  } catch { /* it plays without the button */ }
}

// The element does not say why it failed: the answer's status does.
async function listeningFailed(url) {
  const current = () => listening.getAttribute('src') === url;
  if (!current()) return;
  let why = 'sofa.offline';
  try {
    const { status } = await fetch(url, { method:'HEAD' });
    why = status === 503 ? 'sofa.listen_later' : 'sofa.listen_none';
  } catch { /* the TV does not answer */ }
  if (!current()) return;
  stopListening();
  cannotListen(why);
}

function filled(range) { range.style.setProperty('--at', 100 * (range.value - range.min) / (range.max - range.min || 1) + '%'); }
function showListening() {
  const total = Number.isFinite(listening.duration) ? listening.duration : 0, seek = el('listenSeek');
  seek.max = total || 1;
  const goesOn = jumpTo?.part !== undefined ? jumpTo.part * total : jumpTo ?? listening.currentTime;
  if (!draggingSong) seek.value = total ? goesOn : jumpTo?.part ?? 0;
  filled(seek);
  say(el('listenAt'), total ? clock(Number(seek.value)) : '0:00');
  say(el('listenTotal'), total ? clock(total) : '–:––');
  seek.setAttribute('aria-valuetext', el('listenAt').textContent);
  const isWaiting = !listening.paused && listening.readyState < 3;
  renew(el('listen'), isWaiting ? icon('loader', 'spin') : icon(!listening.hasAttribute('src') ? 'headphones' : listening.paused ? 'play' : 'pause'));
}

function toggleListening() {
  if (!listening.hasAttribute('src')) return listen();
  if (listening.paused) listening.play().catch(() => {}); else listening.pause();
}

// Before the length is known a jump would be forgotten: it waits.
function jump(sec) {
  if (listening.readyState < 1) jumpTo = sec;
  else { jumpTo = null; listening.currentTime = sec; }
  showListening();
}
listening.addEventListener('loadedmetadata', () => { if (jumpTo !== null) jump(jumpTo.part !== undefined ? jumpTo.part * listening.duration : jumpTo); });

function toChorus() {
  if (!listening.hasAttribute('src')) listen();
  else if (listening.paused) listening.play().catch(() => {});
  jump(chorusSec);
}

// The thumb shows where the song will go on; it goes there when let go, so a drag is one request. Moved before anything
// plays, the song starts from there.
el('listenSeek').addEventListener('input', () => { draggingSong = true; if (listening.duration) showListening(); else filled(el('listenSeek')); });
el('listenSeek').addEventListener('change', event => {
  const to = Number(event.target.value);
  draggingSong = false;
  if (listening.hasAttribute('src') && listening.readyState > 0) return jump(to);
  if (!listening.hasAttribute('src')) listen();
  jumpTo = { part:to };
});
for (const type of ['timeupdate', 'durationchange', 'play', 'pause', 'playing', 'waiting', 'seeking', 'seeked', 'ended'])
  listening.addEventListener(type, showListening);
// Broken off while it played; before that, play() reports it.
listening.addEventListener('error', () => { if (listening.currentTime > 0) listeningFailed(listening.getAttribute('src')); });

// ── Into the queue. ──
/** Throws { refused }, the TV's code, or { why }, a text, when no answer came and the queue does not have it. */
async function enqueue(row, singers, next) {
  const before = (controls?.queue || []).map(one => one.id);
  let id;
  try {
    const answer = await call('/api/queue', { action:'add', songId:row[0], singers, next, client });
    if (!answer.ok) throw { refused:answer.status === 404 ? 'gone' : await codeOf(answer) };
    ({ id } = await answer.json());
  } catch (error) {
    if (error.refused) throw error;
    if (!await isThere()) throw { why:'sofa.offline' };
    const isIt = ({ id, songId }) => songId === row[0] && !before.includes(id) && singers.every(one => controls.singers[id]?.some(other => isOne(one, other)));
    id = controls?.queue.find(isIt)?.id;
    if (!id) throw { why:'sofa.add_unknown' };
  }
  toast(t(next ? 'sofa.added_next' : 'sofa.added', row[1]), id && { label:t('sofa.undo'), act:() => undoAdding(id) });
  refresh();
  refreshControls();
}
/** Why it is not in the queue: in its own sheet if that is still open, else as a message with its name. */
function notAdded(row, { refused, why = 'sofa.not_known' }) {
  const say = text => song === row && !el('songSheet').hidden ? whoError(text) : toast(row[1] + ': ' + text);
  if (refused) singersRefused(refused, say); else say(t(why));
}
async function undoAdding(id) {
  try {
    const answer = await call('/api/queue', { action:'remove', songId:id, client });
    const isGone = answer.ok && (await answer.json()).removed;
    toast(t(isGone ? 'sofa.undone' : 'sofa.undo_late'));
    refresh();
    refreshControls();
  } catch { noAnswer(); }
}
async function addSong(next) {
  if (adding.has(song[0])) return;
  if (!chosen.length) {
    openWho();
    return whoError(whoLeft ? t('sofa.queue_unknown_singer', whoLeft) : t('sofa.queue_singers'));
  }
  const picked = song;
  adding.add(picked[0]);
  showWho();
  try {
    await enqueue(picked, sentSingers(), next);
    if (song === picked) closeSong();
  } catch (error) {
    notAdded(picked, error);
  } finally {
    adding.delete(picked[0]);
    showWho();
  }
}
let doneButton = null;
/** The + beside a song: to the end of the queue, for whom the app proposes. */
async function quickAdd(row, button) {
  const singers = row[9] ? state.duetDefaults : state.soloDefaults;
  if (!singers.length) return openSong(row);
  if (adding.has(row[0])) return;
  adding.add(row[0]);
  button.disabled = true;
  try {
    await enqueue(row, singers, false);
    toastHidden();
    doneButton = button;
    button.classList.add('done');
    button.replaceChildren(icon('check'));
  } catch (error) {
    notAdded(row, error);
    refresh();
  } finally {
    adding.delete(row[0]);
    button.disabled = false;
  }
}
/** With the message the tick goes: the same song may be added again. */
function toastHidden() {
  if (!doneButton) return;
  doneButton.classList.remove('done');
  doneButton.replaceChildren(icon('plus'));
  doneButton = null;
}
