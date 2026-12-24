// ── Tonight: who sang how much, and what I sang, to sing it again. ──
let tonight = null;
PAGE_OPENS.homeView = () => { showTonight(); refreshTonight(); };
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
  renew(el('scores'), tonight.singers.map(ranked => h('div.it', { data:{ key:ranked.name || 'm' + ranked.mic },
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
