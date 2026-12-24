// ── Tonight: who sang how much, what was sung, to sing it again, and the end of the evening. ──
let tonight = null, onlyMine = false, sungWas = '';
// The scores come after the page and would push its rows away under a finger. So each time it opens the rows wait for them,
// two seconds at most; nothing is drawn while a finger is down; and when rows did move, a tap meant for another one does
// nothing for a moment.
let isHomeKnown = false, isTouched = false, homeTimer = null;
PAGE_OPENS.sungView = () => { isTouched = false; showTonight(); refreshTonight(); };
PAGE_OPENS.homeView = () => {
  // As tall as it was, so that it stays where it was scrolled to
  el('homeView').style.minHeight = el('homeView').offsetHeight + 'px';
  isHomeKnown = false;
  clearTimeout(homeTimer);
  homeTimer = setTimeout(knowHome, 2000);
  PAGE_OPENS.sungView();
};
function knowHome() {
  isHomeKnown = true;
  showTonight();
}
for (const view of ['homeView', 'sungView']) el(view).addEventListener('pointerdown', () => isTouched = true);
for (const end of ['pointerup', 'pointercancel']) addEventListener(end, () => {
  // The click comes a little after the finger has left
  if (isTouched) setTimeout(() => { isTouched = false; showTonight(); }, 100);
});
let calmTimer = null;
function drawCalmly(view, draw) {
  if (isTouched) return;
  const before = view.hidden ? [] : [...view.querySelectorAll('button')].map(one => [one, one.getBoundingClientRect().top]);
  draw();
  if (!before.some(([one, top]) => top && one.checkVisibility() && Math.abs(one.getBoundingClientRect().top - top) > 4)) return;
  view.style.pointerEvents = 'none';
  clearTimeout(calmTimer);
  calmTimer = setTimeout(() => { for (const id of ['homeView', 'sungView']) el(id).style.pointerEvents = ''; }, 400);
}
async function refreshTonight() {
  try {
    const answer = await call('/api/tonight');
    if (!answer.ok) return;
    tonight = await answer.json();
  } catch { /* the line at the top says it */ } finally {
    knowHome();
  }
}
/** A page of Tonight's: from its top, with "Back" at hand for a keyboard. */
function openSub(view) {
  delete places[view];
  openTab(view);
  el(view).querySelector('.sub button').focus({ preventScroll:true });
}
/** A singer of a score: their name, or the microphone that sang without one. */
function scorer(one) {
  const slot = one.mic || one.playerId;
  return one.name ? (one.name === state.me ? t('sofa.me', one.name) : one.name) : micOf(slot) ? micName(micOf(slot)) : t('sofa.mic_n', slot);
}
function percent(share) { return share === null ? '–' : Math.round(share * 100) + ' %'; }
/** A line in the colour of a microphone, so long. */
function bar(mic, part) {
  const made = badge(mic || { color:'white' }, 'ev-bar');
  made.style.setProperty('--at', 100 * part + '%');
  return made;
}
function showTonight() {
  if (!state) return;
  showHome();
  if (tonight && !el('sungView').hidden) drawCalmly(el('sungView'), showSung);
}
/** Tonight itself: the ranking, and what the rows below lead to. */
function showHome() { drawCalmly(el('homeView'), drawHome); }
function drawHome() {
  const isSinging = Boolean(controls) && isRunning(), usable = state.mics.filter(mic => mic.usable), free = usable.filter(mic => !mic.holder && !mic.unnamedVoice);
  say(el('peopleNow'), free.length ? t('sofa.mics_free', listed(free.map(micName))) : usable.length ? t('sofa.mics_taken') : '');
  say(el('makeNow'), makingNow());
  el('endEvening').hidden = !state.canEnd;
  el('endEvening').disabled = isSinging;
  say(el('endNow'), isSinging ? t('sofa.after_song') : '');
  el('homeRows').hidden = !isHomeKnown;
  if (isHomeKnown) el('homeView').style.minHeight = '';
  el('noScores').hidden = !isHomeKnown || tonight?.singers.length > 0;
  if (!tonight) return renew(el('scores'), !isHomeKnown && icon('loader', 'spin'));
  const { singers, songs } = tonight;
  // The microphone somebody holds, or sang with last
  const micFor = ranked => micOf(ranked.mic) || state.mics.find(mic => ranked.name && mic.holder === ranked.name)
    || micOf(songs.flatMap(song => song.singers).find(one => one.name === ranked.name)?.playerId);
  say(el('sungCount'), songs.length ? counted('sofa.evening_songs', songs.length) : '');
  renew(el('scores'), singers.map((ranked, i) => h('div.ev-rank', { data:{ key:ranked.name || 'm' + ranked.mic }, class:ranked.name && ranked.name === state.me ? 'me' : '' },
    h('em', null, i ? i + 1 : icon('crown')),
    h('div.tx', null, h('div.ev-nm', null, h('b', null, scorer(ranked)), h('b', null, number(ranked.score))), bar(micFor(ranked), ranked.score / (singers[0].score || 1))))));
}

/** Everybody's songs, the latest first, or only mine. Drawn when something changed, so the tick of an added song stays. */
function showSung() {
  const now = JSON.stringify([tonight.songs, onlyMine, state.me, state.mics.map(mic => [mic.name, mic.color, mic.mark]), libraryVersion, language()]);
  if (now === sungWas) return;
  sungWas = now;
  renew(el('sungWho'), [false, true].map(is => h('button', { data:{ key:'only' + is }, class:is === onlyMine ? 'on' : '', 'aria-pressed':is === onlyMine,
    onclick() { onlyMine = is; showSung(); } }, t(is ? 'sofa.only_mine' : 'sofa.all_of_us'))));
  const found = tonight.songs.filter(song => !onlyMine || song.singers.some(one => one.name === state.me));
  renew(el('sungSongs'), found.map(song => sungRow(song, true)));
  el('noSung').hidden = found.length > 0;
  say(el('noSung'), t(tonight.songs.length ? 'sofa.none_mine' : 'sofa.no_scores'));
}
/** A song that was sung, with everybody's points or, among mine, what I got in which voice; `isAgain`: it can be sung again. */
function sungRow(song, isAgain) {
  const row = charts.get(song.songId) || library?.find(found => found[1] === song.title && found[2] === song.artist);
  const isMine = isAgain && onlyMine, points = isMine
    ? song.singers.filter(one => one.name === state.me).map(one => [small(t('sofa.song_points', number(one.score), one.share === null ? '–' : Math.round(one.share * 100))),
      Boolean(row?.[9]) && (one.voice === -1 ? [0, 1] : [one.voice]).map(voice => partLine(partName(row[8], voice)))])
    : h('span.ev-pts', null, song.singers.map(one => h('span', null, badge(micOf(one.playerId)), scorer(one), h('span', null, number(one.score)))));
  const inside = [cover(row, { title:song.title, artist:song.artist }), h('span.tx', null, h('b', null, song.title), points)];
  return h('div.song', { data:{ key:song.startedAt + song.songId } }, isAgain && row
    ? [h('button.open', { onclick:() => openSong(row) }, inside), h('button.add', { 'aria-label':t('sofa.add_song', song.title), onclick:event => quickAdd(row, event.currentTarget) }, icon('plus'))]
    : h('span.open', null, inside));
}

// ── The end of the evening: a question, then its summary, as on the TV. ──
function askEvening() {
  say(el('eveningError'), '');
  showSheet('eveningSheet');
}
function closeEvening() { hideSheet('eveningSheet'); }
async function endEvening() {
  say(el('eveningError'), '');
  el('eveningEnd').disabled = true;
  try {
    const answer = await call('/api/evening', { action:'end' }), found = await answer.json();
    if (answer.ok) {
      closeEvening();
      if (found) showOver(found); else toast(t('sofa.evening_cleared'));
      refreshTonight();
      refresh();
    } else say(el('eveningError'), t('sofa.evening_' + found.code));
  } catch { say(el('eveningError'), t('sofa.offline')); }
  finally { el('eveningEnd').disabled = false; }
}
/** Nobody has a name any more: the summary stays until it is closed, then this phone is asked for one. */
function showOver(over) {
  const best = over.best && over.songs.find(sung => sung.title === over.bestTitle && sung.artist === over.bestArtist);
  renew(el('overBest'), over.best ? [cover(charts.get(best?.songId), { title:over.bestTitle, artist:over.bestArtist }),
    h('div.tx', null, small(counted('sofa.best_of', over.songs.length)), h('h1', null, number(over.best.score)),
      h('p', null, badge(micOf(over.best.playerId)), scorer(over.best) + ', ' + over.bestTitle))] : small(counted('sofa.songs_sung', over.songs.length)));
  renew(el('overSingers'), over.singers.map(who => h('div', null, h('span', null, badge(micOf(who.playerId)), h('span', null, scorer(who))),
    h('b', null, percent(who.average)), bar(micOf(who.playerId), who.average || 0), small(counted('sofa.evening_songs', who.songs)))));
  renew(el('overSongs'), over.songs.map(sung => sungRow(sung, false)));
  closeSheets();
  closeOpened();
  showOnly('overView');
  scrollTo(0, 0);
  el('overTitle').focus({ preventScroll:true });
}
function closeOver() {
  el('overView').hidden = true;
  tab = 'songsView';
  show();
}
