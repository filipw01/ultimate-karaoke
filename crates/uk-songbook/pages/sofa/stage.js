// ── What the TV does now, asked for every two seconds on every page. ──
let controlsAt = 0, cancelTimer = null;
async function refreshControls() {
  if (!isJoined()) return;
  try {
    const answer = await call('/api/controls?client=' + client);
    if (!answer.ok) return;
    controls = await answer.json();
    controlsAt = performance.now();
    // "Cancel" goes when it is too late for it
    clearTimeout(cancelTimer);
    if (controls.start) cancelTimer = setTimeout(refreshControls, Math.min(1000, Math.max(300, controls.start.cancelMs)));
    showStage();
    showQueue();
    showSound();
    showMore();
  } catch { /* the line at the top says it */ }
}

const REFUSED = { later:'sofa.control_later', in_song:'sofa.in_song', loading:'sofa.loading', other_song:'sofa.other_song', too_late:'sofa.too_late' };
// What the TV may take long for: the song is looked up and loaded first
const STARTS = ['play', 'sing-now'];
/** To a change without an answer: what the TV shows now decides. `isDone`: whether that tells the end of it, so that there is
    nothing more to say. */
async function noAnswer(say = toast, isDone = () => false) {
  if (!await isThere()) say(t('sofa.offline'));
  else if (!isDone()) say(t('sofa.not_known'));
}
/** Whether the TV did it. `isQuiet`: whoever asks says why not. */
async function control(body, isQuiet = false) {
  const starts = STARTS.includes(body.action);
  let isDone = false;
  try {
    const answer = await call('/api/control', body, () => {
      if (isRunning()) return false;
      aloud(t('sofa.loading_now'));
    });
    isDone = answer.ok;
    if (!isDone && !isQuiet && answer.status !== 401 && answer.status !== 429) {
      // A code the phone words in its own language; free text as it is.
      let code = 'later', message = '';
      try { ({ code, message } = await answer.json()); } catch { /* later */ }
      if (code === 'library.blacklisted_tip' && body.action === 'sing-now')
        toast(t(code), { label:t('sofa.anyway'), act:() => singNow(body.songId, true) });
      else toast(REFUSED[code] ? t(REFUSED[code]) : T[code] || message || t('sofa.not_done'));
    }
  } catch {
    await noAnswer(toast, () => {
      if (!starts || !controls || !isRunning()) return false;
      if (controls.onStage && controls.onStage.entryId !== startingEntry) toast(t('sofa.other_song'));
      return true;
    });
    return false;
  }
  await refreshControls();
  return isDone;
}

// ── Which song. ──
/** A song on the stage or in the queue: { row, title, artist, entry, singers }. The catalog may not have it (any more). */
function songOf(id, title, artist, entry) {
  const row = charts.get(id) || (id ? null : library?.find(found => found[1] === title && found[2] === artist)) || null;
  return { row, title, artist, entry, singers:controls.singers[entry] || [] };
}
function songOnStage() {
  const c = controls;
  // One that runs is there, whatever else is known of it
  return c.title || isRunning() ? songOf(c.onStage?.songId, c.title || '', c.artist || '', c.onStage?.entryId ?? null) : null;
}
const isRunning = () => ['countdown', 'playing', 'paused'].includes(controls.playback);
const isWaiting = () => !isRunning() && !['idle', 'score'].includes(controls.playback) && Boolean(controls.title);
/** What Start starts: the song this phone is starting, the one that waits on the stage, else the first of the queue that is there. */
function songToCome() {
  const loading = startingEntry && controls.queue.find(entry => entry.id === startingEntry);
  if (!loading && isWaiting()) return songOnStage();
  const queued = loading || controls.queue.find(entry => entry.available);
  return queued ? songOf(queued.songId, queued.title, queued.artist, queued.id) : null;
}
const coverOf = (about, big) => cover(about.row, { title:about.title, artist:about.artist, big });
const tintOf = about => colourOf(about?.row, about?.artist || '');

const LONG_IDLE_SEC = 1800;
const isLongIdle = () => state.idleSec >= LONG_IDLE_SEC && state.canEnd;
/** What the stage is about: one thing at a time. */
function stageKind() {
  if (!controls || !state?.me) return null;
  // The TV's result asks about the song before
  if (state.askMine && !isRunning() && controls.playback !== 'score') return 'mine';
  if (controls.start) return 'starting';
  if (controls.playback === 'paused') return 'paused';
  if (isRunning()) return 'singing';
  if (ratingOpen()) return 'rate';
  if (songToCome()) return 'next';
  return isLongIdle() ? 'idle' : 'empty';
}

// ── A tap meant for the button that was there a moment ago does nothing: after each change the stage waits a second. But
// "Cancel" of a start from this phone is wanted at once: there only the second tap of a double tap on Start does nothing. ──
const SETTLES_MS = 1000, TWICE_MS = 500;
let stageWas = '', stageSince = -SETTLES_MS, startTapped = -TWICE_MS, isOwnStart = false, isTooSoon = false;
const isSettled = () => performance.now() - stageSince >= SETTLES_MS;
for (const id of ['stage', 'opened']) for (const type of ['click', 'pointerdown'])
  el(id).addEventListener(type, event => {
    const now = performance.now(), isSoon = isOwnStart && event.target.closest('#cancelStart') ? now - startTapped < TWICE_MS : !isSettled();
    // A press that came too soon is still that when it is let go; a key has no press
    isTooSoon = isSoon || type === 'click' && event.detail > 0 && isTooSoon;
    if (event.target.closest('#startNext')) startTapped = now;
    if (!isTooSoon || event.target.closest('.bar')) return;
    event.stopPropagation();
    event.preventDefault();
  }, true);

// One line while somebody looks for something, types or has a sheet open; all of it at the top of a page.
let isScrolled = false;
// The stars, asked for from the one line: large until something else opens, or the page is scrolled on
let isUnfolded = false, unfoldedAt = 0;
function unfoldStars() {
  if (isTyping()) document.activeElement.blur();
  [isUnfolded, unfoldedAt] = [true, scrollY];
  const hadFocus = document.activeElement?.id === 'rateLine';
  showStage();
  // Its own button is gone
  if (hadFocus) document.querySelector('#rateLiked button')?.focus({ preventScroll:true });
}
const isTyping = () => document.activeElement?.matches('input:not([type=range]), textarea') || false;
addEventListener('scroll', () => {
  const now = isScrolled ? scrollY > 20 : scrollY > 60;
  const isLeft = isUnfolded && Math.abs(scrollY - unfoldedAt) > 60;
  const hadFocus = isLeft && el('rateCard')?.contains(document.activeElement);
  if (isLeft) isUnfolded = false;
  if (now !== isScrolled || isLeft) { isScrolled = now; showStage(); }
  if (hadFocus) el('rateLine')?.focus({ preventScroll:true });
}, { passive:true });
for (const type of ['focusin', 'focusout']) addEventListener(type, () => setTimeout(() => { showStage(); measureDock(); }));

// Below Tonight the page needs the room: one line there too, but for what wants an answer, until it is put away.
let isAway = false, isBrief = false;
const wantsAnswer = (kind, about) => ['rate', 'mine'].includes(kind) || kind === 'next' && myTake(planOf(state.next, about))?.mic === null;
const awayButton = () => SUBPAGES.includes(tab) && h('button.ib', { id:'stageAway', 'aria-label':t('sofa.close'), onclick() { isAway = true; showStage(); } }, icon('x'));

const MIC_TINTS = { red:'#c03a48', green:'#23805a', yellow:'#8a6d14', white:'#5c6070', orange:'#a55c1b', violet:'#6d56b8', pink:'#a8497a', purple:'#8a4fd0', teal:'#177f7f' };
function showStage() {
  const box = el('stage'), kind = stageKind();
  if (!kind || !isJoined()) {
    box.hidden = true;
    return closeOpened();
  }
  const about = ['singing', 'paused', 'starting'].includes(kind) ? songOnStage() : songToCome();
  const now = JSON.stringify([kind, about?.title, about?.artist, controls.canPause]);
  if (now !== stageWas) {
    isOwnStart = kind === 'starting' && isStarting && (controls.onStage?.entryId ?? null) === startingEntry;
    if (stageWas) {
      stageSince = performance.now();
      forgetArmed();
      aloud(stageAloud(kind, about));
    }
    stageWas = now;
    isAway = isUnfolded = false;
    if (kind === 'idle') refreshTonight();
  }
  isBrief = SUBPAGES.includes(tab) && (isAway || !wantsAnswer(kind, about));
  const isSmall = isBrief || !isUnfolded && (isScrolled || isTyping() || openSheets().length > 0);
  box.classList.toggle('small', isSmall || ['singing', 'starting'].includes(kind));
  box.dataset.kind = kind;
  const tint = kind === 'mine' ? MIC_TINTS[micOf(state.askMine.now)?.color] || '#3d7fd0' : tintOf(about);
  box.style.setProperty('--t', tint);
  el('glow').style.setProperty('--t', tint);
  if (!el('opened').hidden) showOpened();
  // Opened, the song has the stage's buttons itself; "Is Blue yours?" stands over everything
  const isOpened = !el('opened').hidden && kind !== 'mine';
  box.hidden = isOpened;
  renew(box, !isOpened && [about && kind !== 'mine' && h('div.back', { data:{ key:'back' } }, coverOf(about)), STAGE[kind](about, isSmall)]);
  measureDock();
}
/** What a screen reader says when the stage changes by itself. */
function stageAloud(kind, about) {
  if (kind === 'mine') return t('sofa.mine_title', micName(micOf(state.askMine.now)));
  if (kind === 'paused') return t('sofa.playback_paused');
  if (kind === 'starting') return t('sofa.starting');
  if (kind === 'rate') return t('sofa.rate');
  return kind === 'next' ? t('sofa.next_is', about.title) : '';
}

// ── The stage's parts. ──
const line = (...inside) => h('div.ln', { class:controls.time?.canSkipToLyrics ? 'intro' : '', data:{ key:'line' } }, inside);
const small = (...text) => h('small', null, text);
function opener(about, ...lines) {
  return h('button.open', { data:{ key:'open' }, 'aria-describedby':'stageOpens', onclick:openStage }, coverOf(about), h('span.tx', null, h('b', null, about.title || t('sofa.on_the_tv')), lines));
}
/** The TV plans who takes which microphone for one song: after a song that may still be the one just sung. */
const planOf = (plan, about) => plan && about && plan.entryId === about.entry ? plan : null;
const myTake = plan => plan?.takes.find(take => take.name && take.name === state.me);
/** Which microphone is mine in the next song: "Take Green from the table"; while another one runs, "You are next: take Green". */
function mineLine(mine, isAfter) {
  const mic = mine.mic && micOf(mine.mic), name = mic ? micName(mic) : t('sofa.mic_n', mine.mic);
  const how = !mine.mic ? 'none' : mine.keeps ? 'keep' : mine.from ? 'from' : 'take';
  const text = isAfter ? { none:() => t('sofa.after_none'), keep:() => t('sofa.after_keep', name), from:() => t('sofa.after_from', mine.from, name), take:() => t('sofa.after_take', name) }
    : { none:() => t('sofa.no_mic'), keep:() => t('sofa.take_keep', name), from:() => t('sofa.take_from', mine.from, name), take:() => t('sofa.take_table', name) };
  return h('span.you', { class:how === 'none' ? 'wn' : '', data:{ take:how } }, mic ? badge(mic) : h('span.mb.no'), h('span', null, text[how]()));
}
function pauseButton(look = 'ib') {
  const c = controls;
  return h('button.' + look, { id:'playPause', 'aria-label':t(c.canPause ? 'sofa.pause' : 'sofa.resume'), disabled:!(c.canPause || c.canResume), onclick:playPause }, icon(c.canPause ? 'pause' : 'play'));
}
function progress(about) {
  const time = controls.time;
  if (!time || time.endSec <= time.startSec) return null;
  const part = Math.min(1, Math.max(0, (time.positionSec - time.startSec) / (time.endSec - time.startSec)));
  return h('span.prog', { data:{ key:'prog' + about.title } }, h('i', { style:{ transform:`scaleX(${part.toFixed(4)})` } }));
}
function startButton(isShort) {
  return h('button.btn.go', { id:'startNext', class:(isShort ? 'sm' : '') + (isStarting ? ' busy' : ''), disabled:isStarting || (isWaiting() && !controls.canPlay), onclick:startNext },
    icon(...isStarting ? ['loader', 's spin'] : ['play', 's']), t(isStarting ? 'sofa.loading_now' : 'sofa.start'));
}
const skipIntro = look => controls.time?.canSkipToLyrics
  && h('button.btn', { id:'skipIntro', class:look, data:{ key:'intro' }, onclick:() => control({ action:'skip-lyrics' }) }, t('sofa.skip_intro'));
const soundButton = () => h('button.ib', { id:'openSound', 'aria-label':t('sofa.sound'), onclick:openSound }, icon('volume'));
const surpriseButton = (look = 'sm') => h('button.btn.go', { id:'stageSurprise', class:look, onclick:surpriseMe }, icon('shuffle', 's'), t('sofa.surprise'));
const endButton = () => h('button', { id:'endFromStage', onclick:askEvening }, icon('moon', 's'), t('sofa.end_evening'));
/** Under the card, small: what is wanted now and then. */
function quiet(withSound, withEnd = true) {
  const inside = [state.resultOpen && h('button', { id:'closeResult', onclick:closeResult }, icon('tv', 's'), t('sofa.close_result')),
    withEnd && isLongIdle() && endButton(), withSound && h('button', { id:'openSound', onclick:openSound }, icon('volume', 's'), t('sofa.sound'))].filter(Boolean);
  return inside.length > 0 && h('div.quiet', { data:{ key:'quiet' } }, inside);
}
/** Somebody of the next song has no microphone, and it is not me. */
function lackLine(plan) {
  const lacking = plan?.takes.filter(take => !take.mic && take.name && take.name !== state.me) || [];
  return lacking.length > 0 && h('div.lack', { data:{ key:'lack' } }, icon('mic-off'), h('span.tx', null, t('sofa.lacks_mic', listed(lacking.map(take => take.name)))),
    h('button.btn.sm', { id:'giveMic', onclick:openMics }, t('sofa.give_one')));
}
const takerName = take => take.name || (micOf(take.voiceOf) ? micName(micOf(take.voiceOf)) : t('sofa.mic_n', take.voiceOf));

const whoNext = about => small(about.singers.length ? t(isWaiting() ? 'sofa.ready_who' : 'sofa.next_who', namesOf(about.singers)) : t(isWaiting() ? 'sofa.ready' : 'sofa.next_up'));
/** Under the next song: my microphone or that I have none, else how many are without one, else who sings. */
function underNext(about) {
  const plan = planOf(state.next, about), mine = myTake(plan), lacks = plan?.takes.filter(take => !take.mic).length;
  return mine ? mineLine(mine) : lacks ? h('small.wn', null, counted('sofa.without_mic', lacks)) : whoNext(about);
}

const STAGE = {
  singing(about) {
    const coming = songToCome(), mine = myTake(planOf(state.afterThis, coming)), isMine = coming?.singers.some(one => one.name === state.me);
    const under = mine ? mineLine(mine, true) : small(coming ? t(isMine ? 'sofa.you_next' : 'sofa.next_is', coming.title) : about.artist);
    return [line(opener(about, under), skipIntro('sm'), pauseButton()), progress(about)];
  },
  starting(about) {
    const { id, cancelMs } = controls.start;
    return line(opener(about, small(t('sofa.starting'))),
      h('button.btn.sm', { id:'cancelStart', disabled:cancelMs <= 0, onclick:() => cancelStart(id) }, icon('loader', 's spin'), t('sofa.cancel')));
  },
  paused(about, isSmall) {
    if (isSmall) return [line(opener(about, small(t('sofa.playback_paused'))), pauseButton()), progress(about)];
    return h('div.big', { data:{ key:'big' } }, h('div.top', null, opener(about, small(t('sofa.playback_paused')), small(about.artist)), soundButton()),
      h('div.two', null, holdButton('restart', 'btn', icon('restart')), holdButton('skipSong', 'btn', icon('square'))),
      h('button.btn.go', { id:'playPause', disabled:!controls.canResume, onclick:playPause }, icon('play', 's'), t('sofa.resume')));
  },
  next(about, isSmall) {
    if (isSmall) return line(opener(about, underNext(about)), startButton(true));
    const plan = planOf(state.next, about), mine = myTake(plan);
    const dots = !mine && plan?.takes.length > 0 && h('span.who', null, plan.takes.map(take => h('span', null, take.mic ? badge(micOf(take.mic)) : h('span.mb.no'), h('em', null, takerName(take)))));
    return h('div.big', { data:{ key:'big' } }, h('div.top', null, opener(about, whoNext(about), mine ? mineLine(mine) : dots || small(about.artist)), awayButton() || soundButton()), lackLine(plan),
      mine && !mine.mic ? h('div.two', null, h('button.btn', { id:'takeOne', onclick:openMics }, icon('mic'), t('sofa.take_one')), startButton()) : startButton(),
      quiet());
  },
  rate(about, isSmall) {
    const card = state.rating, rated = songOf(card.songId, card.title, card.artist, null);
    // Beside Start stands the song it starts
    if (isSmall && about) return h('div.ln.intro', { data:{ key:'line' } }, opener(about, underNext(about)),
      h('button.ib', { id:'rateLine', 'aria-label':card.title + ': ' + t('sofa.rate'), onclick:unfoldStars }, icon('star')), startButton(true));
    if (isSmall) return line(h('button.open', { id:'rateLine', onclick:unfoldStars }, coverOf(rated), h('span.tx', null, h('b', null, card.title), small(t('sofa.rate')))), surpriseButton());
    return h('div.big.rate', { id:'rateCard' }, h('div.top', null, coverOf(rated), h('span.tx', null, h('b', { id:'rateSong' }, card.title), small([t('sofa.rate'), card.artist].filter(Boolean).join(' · '))),
      h('button.ib', { id:'rateClose', 'aria-label':t('sofa.close'), onclick:closeRating }, icon('x'))),
    starRow('rateLiked', 'liked', 'sofa.rate_liked'), starRow('rateAccuracy', 'accuracy', 'sofa.rate_accuracy'),
    h('div.nxt', null, about ? [opener(about, underNext(about)), startButton(true)] : [whatNext(), surpriseButton()]), quiet(true));
  },
  empty(about, isSmall) {
    const inside = [h('span.disc', null, icon('disc')), whatNext()];
    return isSmall ? line(inside, surpriseButton()) : h('div.big', { data:{ key:'big' } }, h('div.nxt.only', null, inside, soundButton()), surpriseButton(''), quiet());
  },
  idle(about, isSmall) {
    const count = tonight?.songs.length;
    const text = [h('span.disc', null, icon('tonight')), h('span.tx', null, h('b', null, t('sofa.done_for_tonight')), count && !controls.queue.length ? small(counted(isSmall ? 'sofa.evening_songs' : 'sofa.songs_sung', count)) : queueSays())];
    const end = h('button.btn', { id:'endFromStage', class:isSmall ? 'sm' : '', onclick:askEvening }, t('sofa.end_evening'));
    return isSmall ? line(text, end) : h('div.big', { data:{ key:'big' } }, h('div.nxt.only', null, text, soundButton()), h('div.two', null, surpriseButton(''), end), quiet(false, false));
  },
  mine(about, isSmall) {
    // Which microphone is asked for is always there in full, so small it is two lines
    const ask = state.askMine, planned = micOf(ask.planned), now = micOf(ask.now);
    return h('div.big', { id:'mine', class:isSmall ? 'less' : '' }, h('div.top', null, badge(now, isSmall ? 'l' : 'xl'),
      h('span.tx', null, !isSmall && small(t('sofa.mine_planned', planned ? micName(planned) : ask.planned)), h('b', { id:'mineTitle' }, t('sofa.mine_title', now ? micName(now) : ask.now))), !isSmall && awayButton()),
    h('div.two', null, h('button.btn', { id:'mineNo', onclick:() => answerMine('not_mine') }, t('sofa.mine_no')), h('button.btn.go', { id:'mineYes', onclick:() => answerMine('mine') }, t('sofa.mine_yes'))));
  },
};
/** Nothing can be sung: nothing waits, or only songs that are gone. */
const queueSays = () => h('small.wraps', null, t(controls.queue.length ? 'sofa.queue_only_gone' : 'sofa.queue_is_empty'));
const whatNext = () => h('span.tx', null, queueSays(), h('b', null, t('sofa.what_next')));

// ── What the stage's buttons do. ──
function playPause() {
  const c = controls;
  return control({ action:c.canPause ? 'pause' : 'resume' });
}
// One start at a time, and which entry of the queue it is for
let isStarting = false, startingEntry = null;
async function starting(entry, body) {
  if (isStarting) return;
  [isStarting, startingEntry] = [true, entry];
  showStage();
  showQueue();
  try { await control(body); }
  finally { [isStarting, startingEntry] = [false, null]; showStage(); showQueue(); }
}
/** The song that waits on the stage starts at once; one of the queue is loaded first. */
function startNext() {
  const about = songToCome();
  if (!about) return;
  return isWaiting() ? starting(about.entry, { action:'play' }) : singNow(about.entry);
}
function singNow(entry, confirmBlacklisted = false) {
  return starting(entry, { action:'sing-now', songId:entry, confirmBlacklisted });
}
function cancelStart(startId) { return control({ action:'cancel-start', startId }); }

// ── To hold: what ends or restarts a song for everybody. A tap, a key or a screen reader does it too, in two steps: the
// first one only asks. ──
const HOLD_MS = 900, ARMED_MS = 5000;
const HOLDS = {
  restart:{ hold:'sofa.hold_restart', again:'sofa.again_restart', act:() => control({ action:'restart' }) },
  skipSong:{ hold:'sofa.hold_end', again:'sofa.again_end', act:() => control({ action:'skip-song' }) },
};
let armed = null, armedAt = 0, armedTimer = null, holding = null, heldTill = 0;
function forgetArmed() {
  armed = null;
  clearTimeout(armedTimer);
  letGo();
}
function letGo() {
  if (!holding) return;
  clearTimeout(holding.timer);
  delete holding.button.dataset.live;
  holding = null;
}
function holdButton(what, look, inside) {
  const { hold, again, act } = HOLDS[what];
  const go = () => { forgetArmed(); heldTill = performance.now() + 700; act(); showStage(); };
  return h('button.hold', { id:what, class:look + (armed === what ? ' armed' : ''), oncontextmenu:event => event.preventDefault(),
    onpointerdown(event) {
      if (event.button) return;
      letGo();
      const button = event.currentTarget;
      button.dataset.live = 'holding';
      holding = { button, timer:setTimeout(() => { letGo(); if (button.isConnected) { navigator.vibrate?.(30); go(); } }, HOLD_MS) };
    },
    onpointerup:letGo, onpointercancel:letGo,
    onclick() {
      if (performance.now() < heldTill) return;
      if (armed === what) { if (performance.now() - armedAt > TWICE_MS) go(); return; }
      [armed, armedAt] = [what, performance.now()];
      clearTimeout(armedTimer);
      armedTimer = setTimeout(() => { armed = null; showStage(); }, ARMED_MS);
      showStage();
      aloud(t(again));
    } }, inside, h('span', null, t(armed === what ? again : hold)));
}
addEventListener('pointerup', letGo);

// ── The song just sung: every phone may rate it until the next one starts. ──
let given = {}, givenFor = null;
function ratingOpen() {
  const card = state.rating;
  if (!card || onPhone.get('sofa_rated') === card.round) return false;
  // The phone's own taps count from here on: an answer on its way may not know them yet.
  if (givenFor !== card.round) [given, givenFor] = [{ liked:card.liked, accuracy:card.accuracy }, card.round];
  return true;
}
function starRow(id, part, name) {
  return h('div.stars', { id, role:'group', 'aria-label':t(name) }, h('span', null, t(name)), [1, 2, 3, 4, 5].map(value => h('button', { data:{ stars:value },
    class:value <= (given[part] || 0) ? 'on' : '', 'aria-pressed':value === given[part], 'aria-label':t(name) + ': ' + counted('sofa.stars', value), onclick:() => rate(part, value) }, icon('star'))));
}
async function rate(part, value) {
  const card = state.rating, before = given[part];
  if (!card) return;
  given[part] = value;
  showStage();
  const takeBack = () => {
    if (givenFor === card.round && given[part] === value) given[part] = before;
    showStage();
  };
  try {
    const answer = await call('/api/rate', { songId:card.songId, client, [part]:value });
    if (!answer.ok) {
      takeBack();
      toast(t(answer.status === 409 ? 'sofa.rate_closed' : 'sofa.not_done'));
    }
    refresh();
  } catch { noAnswer(text => { takeBack(); toast(text); }, () => state.rating?.round === card.round && state.rating[part] === value); }
}
function closeRating() {
  onPhone.set('sofa_rated', state.rating.round);
  showStage();
  showQueue();
}
async function closeResult(event) {
  event.currentTarget.disabled = true;
  await control({ action:'close-result' });
  await refresh();
}

// ── Opened: everything about the song on the TV, or the next one. ──
function openStage() {
  closeSheets();
  el('opened').hidden = false;
  el('opened').scrollTop = 0;
  delete el('opened').dataset.runs;
  sheetsChanged();
  el('opened').focus({ preventScroll:true });
}
function closeOpened() {
  const box = el('opened'), hasFocus = box.contains(document.activeElement);
  if (box.hidden) return;
  box.hidden = true;
  box.replaceChildren();
  sheetsChanged();
  // Back to the line that opened it
  if (hasFocus) document.querySelector('#stage .open')?.focus({ preventScroll:true });
}
function showOpened() {
  const box = el('opened'), runs = isRunning(), about = runs ? songOnStage() : songToCome();
  // The song is over, or the next one is gone
  if (!about || box.dataset.runs === 'true' && !runs) return setTimeout(closeOpened);
  box.dataset.runs = runs;
  box.style.setProperty('--t', tintOf(about));
  const head = [h('div.bar', null, h('button.ib', { id:'openedClose', 'aria-label':t('sofa.close'), onclick:closeOpened }, icon('down')), small(t(runs ? 'sofa.on_the_tv' : 'sofa.next_on_the_tv')), h('span')),
    coverOf(about, true), h('div.ti', null, h('h1', null, about.title), h('p', null, about.artist))];
  renew(box, h('div', { data:{ key:runs ? 'running' : 'next' } }, h('div.back', null, coverOf(about)), h('div.in', null, head, runs ? runningParts() : nextParts(about))));
  if (runs) showTime();
}
const pill = (id, name, text, act) => h('button.btn', { id, onclick:act }, icon(name), t(text));

/** The name in the controls is in the TV's language. */
const laneName = player => micOf(player.id) ? micName(micOf(player.id)) : player.name;
function runningParts() {
  const c = controls, coming = songToCome(), singing = c.players.filter(player => player.selected);
  const people = singing.map(player => {
    const mic = micOf(player.id), sings = c.isDuet && player.voice >= 0 && partName(c.voiceNames, player.voice);
    return h('div', { data:{ key:'p' + player.id } }, mic && badge(mic, 'l'), h('span.tx', null, h('b', null, [player.singer === state.me ? t('sofa.me', state.me) : player.singer, laneName(player)].filter(Boolean).join(' · ')), sings && small(sings)));
  });
  return [people.length > 0 && h('div.takes', { data:{ key:'takes' } }, people),
    c.time && h('div.time', { data:{ key:'time' } }, h('input', { type:'range', id:'seek', min:Math.floor(c.time.startSec), max:Math.ceil(c.time.endSec), step:1, 'aria-label':t('sofa.seek'), oninput:dragTime, onchange:seekTo }), h('div.times', null, h('span', { id:'pos' }), h('span', { id:'end' }))),
    h('div.ctl', { data:{ key:'ctl' } }, holdButton('restart', '', ring('restart')),
      c.start ? h('button.main', { id:'cancelStart', 'aria-label':t('sofa.cancel'), disabled:c.start.cancelMs <= 0, onclick:() => cancelStart(controls.start?.id) }, icon('x')) : pauseButton('main'),
      holdButton('skipSong', '', ring('square'))),
    c.time?.canSkipToLyrics && h('div.pad', { data:{ key:'intro' } }, skipIntro('')),
    h('div.two.pad', { data:{ key:'two' } }, pill('openSound', 'volume', 'sofa.sound', openSound), pill('openMore', 'tune', 'sofa.more', openMore)),
    coming && h('div.takes', { data:{ key:'coming' } }, h('div', null, coverOf(coming), h('span.tx', null, small(t('sofa.next_up')), h('b', null, coming.title), coming.singers.length > 0 && small(namesOf(coming.singers)))))];
}
/** The outline of a round button to hold: it closes while it is held. */
function ring(name) {
  const round = document.createElementNS(SVG, 'svg');
  round.setAttribute('viewBox', '0 0 56 56');
  for (const part of ['bg', 'fg']) {
    const circle = document.createElementNS(SVG, 'circle');
    for (const [key, value] of [['cx', 28], ['cy', 28], ['r', 26], ['class', part]]) circle.setAttribute(key, value);
    round.append(circle);
  }
  return h('span.rim', null, round, icon(name));
}

function nextParts(about) {
  const plan = planOf(state.next, about), chart = about.row;
  const part = (voice, name) => voice === null || voice === undefined ? '' : name || partName(chart?.[8], voice);
  const takes = plan?.takes.length ? plan.takes.map(take => {
    const mic = take.mic && micOf(take.mic), isMe = Boolean(take.name) && take.name === state.me, sings = part(take.voice, take.voiceName);
    const how = !mic ? t('sofa.lacks_mic_short') : take.keeps ? t('sofa.keeps') : take.from ? t('sofa.hands_over', take.from) : t('sofa.from_table');
    return h('button', { data:{ key:'t' + (take.name || take.voiceOf), taker:take.name || '' }, onclick:() => mic ? openMic(mic, take.name ? 'pass' : 'name') : openMics() },
      mic ? badge(mic, 'l') : icon('mic-off'), h('span.tx', null, h('b', null, isMe ? t('sofa.me', take.name) : takerName(take), mic && take.name ? ' · ' + micName(mic) : ''), small(how, sings ? ' · ' + sings : '')), icon('next'));
  }) : about.singers.map(one => h('div', { data:{ key:'s' + (one.name || one.mic) } }, icon('singer'), h('span.tx', null, h('b', null, one.name === state.me ? t('sofa.me', one.name) : nameOf(one)), part(one.voice) && small(part(one.voice)))));
  const act = (id, name, text, press) => h('button', { id, onclick:press }, icon(name), t(text));
  return [h('div.takes', { data:{ key:'takes' } }, takes),
    h('div.acts.pad', { data:{ key:'acts' }, class:about.entry !== null ? 'four' : '' },
      about.entry !== null && [act('nextWho', 'users', 'sofa.who_sings_short', () => whoQueued(about)),
        act('nextLater', 'arrow-down', 'sofa.move_later', () => control({ action:'move-down', songId:about.entry })),
        act('nextRemove', 'trash', 'sofa.remove', () => removeQueued(about))],
      act('openMore', 'tune', 'sofa.more', openMore)),
    h('div.pad', { data:{ key:'music' } }, musicRow(), quiet()),
    h('div.two.wide.pad', { data:{ key:'two' } }, pill('openSound', 'volume', 'sofa.sound', openSound), startButton())];
}

// ── The time in the song: it goes on by itself between two answers; a finger on it keeps it. ──
const held = new Set();
// A slider moved and put back where it was tells nothing: it is let go anyway
let clearing = 0;
for (const type of ['pointerup', 'pointercancel', 'touchend']) addEventListener(type, () => { clearTimeout(clearing); clearing = setTimeout(() => held.clear(), 4000); });
addEventListener('pointerdown', () => clearTimeout(clearing));
function showTime() {
  const time = controls?.time, seek = el('seek');
  if (!time || !seek) return;
  const since = time.playing ? (performance.now() - controlsAt) / 1000 * controls.speed : 0;
  if (!held.has('seek')) {
    [seek.min, seek.max] = [Math.floor(time.startSec), Math.ceil(time.endSec)];
    seek.value = Math.min(time.endSec, time.positionSec + since);
  }
  filled(seek);
  say(el('pos'), clock(seek.value));
  say(el('end'), clock(time.endSec));
  seek.setAttribute('aria-valuetext', clock(seek.value));
}
setInterval(() => { if (!document.hidden) showTime(); }, 500);
function dragTime() { held.add('seek'); showTime(); }
async function seekTo(event) {
  held.add('seek');
  try { await control({ action:'seek-to', value:Number(event.target.value) }); }
  finally { held.delete('seek'); showTime(); }
}

// ── Sound: the music between the songs, and how loud everything is. ──
function openSound() {
  showSheet('soundSheet');
  showSound();
}
let changingMusic = false;
function musicRow() {
  const track = !state.backgroundEnabled ? t('sofa.music_off') : state.backgroundTrack || t('sofa.music_none');
  return h('div.mus', { data:{ key:'mus' } }, icon('headphones'), h('span.tx', null, h('b', { class:'track', role:'status' }, track), small(t('sofa.music'))),
    state.backgroundEnabled && h('button.ib', { class:'another', data:{ key:'another' }, 'aria-label':t('sofa.another'), disabled:changingMusic, onclick:() => changeMusic('skip') }, icon('skip')),
    h('button.sw', { class:'toggle', data:{ key:'toggle' }, 'aria-label':t('sofa.music'), 'aria-pressed':state.backgroundEnabled, disabled:changingMusic, onclick:() => changeMusic(state.backgroundEnabled ? 'disable' : 'enable') }));
}
async function changeMusic(action) {
  if (changingMusic) return;
  const redraw = () => { showSound(); showStage(); };
  changingMusic = true;
  redraw();
  try {
    const answer = await call('/api/background', { action });
    if (!answer.ok) toast(t('sofa.not_done'));
    await refresh();
  } catch { await noAnswer(toast, () => action !== 'skip' && state.backgroundEnabled === (action === 'enable')); }
  changingMusic = false;
  redraw();
  // The next song takes a moment to begin.
  setTimeout(refresh, 1000);
}
/** A phone that is a microphone has its own voice here too (phone.js). */
let ownVolume = () => null;
/** A slider the finger is on keeps its place until the TV has it. */
function slider(key, name, value, act) {
  const at = held.has(key) ? el('volumes').querySelector(`[data-key="${key}"] input`).value : String(Math.round(value * 100));
  return h('div.sl', { data:{ key, value:at } }, icon(name), h('div', null, h('div.nm', null, h('b', null, t(key)), h('small', null, at)),
    h('input', { type:'range', min:0, max:100, 'aria-label':t(key), oninput() { held.add(key); showSound(); },
      async onchange(event) { held.add(key); try { await act(Number(event.target.value) / 100); } finally { held.delete(key); showSound(); } } })));
}
function showSound() {
  if (el('soundSheet').hidden || !controls || !state) return;
  const c = controls, singing = c.players.filter(player => player.selected), voices = singing.length ? singing : c.players;
  // Between the songs only: while one runs there is none
  renew(el('music'), !isRunning() && [musicRow(), h('div.sep')]);
  // Music and the original singer only for a song that has them apart; a song with one track is as loud as "Everything"
  // (the app's output) makes it, against "Our voices".
  renew(el('volumes'), slider('sofa.vol_all', 'volume', c.switches.volume, value => control({ action:'volume', value })),
    c.hasTrackMix && [slider('sofa.vol_music', 'music', c.instrumentalGain, value => control({ action:'instrumental-gain', value })),
      slider('sofa.vol_original', 'singer', c.vocalsGain, value => control({ action:'vocals-gain', value }))],
    slider('sofa.vol_voices', 'mic', voices.length ? voices[0].mixKnob : 0.5, async value => {
      for (const player of voices) await control({ action:'mic-mix', playerId:player.id, value });
    }), ownVolume());
  for (const row of el('volumes').children) {
    const range = row.querySelector('input');
    if (range.value !== row.dataset.value) range.value = row.dataset.value;
    filled(range);
  }
}

// ── More for this song. ──
function openMore() {
  hideSheet('soundSheet');
  showSheet('moreSheet');
  showMore();
}
function showMore() {
  if (el('moreSheet').hidden || !controls) return;
  const c = controls, speeds = [0.75, 1, 1.25, 1.5];
  say(el('moreTitle'), t(isRunning() || songToCome() ? 'sofa.more_song' : 'sofa.more'));
  if (!speeds.includes(c.speed)) speeds.push(c.speed);
  renew(el('speeds'), speeds.sort((a, b) => a - b).map(speed => h('button', { data:{ key:speed, speed }, class:speed === c.speed ? 'on' : '', 'aria-pressed':speed === c.speed,
    onclick:() => control({ action:'speed', value:speed }) }, speed.toLocaleString(language()) + '×')));
  if (!held.has('hiding')) {
    el('hiding').value = c.lyricsHiding;
    showHiding(c.lyricsHiding);
  }
  for (const [id, is] of [['speedRound', c.isSpeedRound], ['hideNotes', c.switches.notesHidden], ['hidePoints', c.switches.pointsHidden], ['keep', c.switches.keep]])
    el(id).setAttribute('aria-pressed', is);
  const names = voice => c.players.filter(player => player.selected && player.voice === voice).map(player => player.singer || laneName(player)).join(', ') || '–';
  el('duetRow').hidden = !c.isDuet || !(isRunning() || isWaiting());
  // Once it counts down the voices stay
  el('duetSwap').hidden = isRunning();
  if (!el('duetRow').hidden) renew(el('duetLine'), [0, 1].map(voice => partLine(t('sofa.duet_line', names(voice), partName(c.voiceNames, voice)))));
}
function showHiding(step) {
  filled(el('hiding'));
  say(el('hidingStep'), t('sofa.hide_' + step));
  say(el('hidingAbout'), t('sofa.hide_' + step + '_about'));
  el('hiding').setAttribute('aria-valuetext', el('hidingStep').textContent + '. ' + el('hidingAbout').textContent);
}
function flip(button, action) {
  return control({ action, enabled:button.getAttribute('aria-pressed') !== 'true' });
}
function swapVoices() {
  const ids = voice => controls.players.filter(player => player.selected && player.voice === voice).map(player => player.id);
  return control({ action:'duet-voices', voice1PlayerIds:ids(1), voice2PlayerIds:ids(0) });
}
