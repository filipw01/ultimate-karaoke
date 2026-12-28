// ── What only more than four microphones need: up to eight sing. It comes once the TV has so many (show) and takes the
// place of some functions of the page, or changes what they made. ──
document.head.append(h('style', null, EIGHT_STYLE));
const plain = { t, useTexts, namesOf, voiceRow, showVoices, showWho, lackLine, whoSings, nextParts, runningParts, next:STAGE.next };
useTexts = found => {
  Object.assign(found.texts, EIGHT_TEXTS[found.lang]);
  plain.useTexts(found);
};
// "At most four" is no longer true
t = (key, ...values) => plain.t(key === 'sofa.queue_singers' && state.mics.length > 4 ? 'eight.singers' : key, ...values);

// ── Who stands where: as the TV works it out (packages/game-view/src/rows.ts), by the same table of cases. ──
const PAIRS_FROM = 5, MOST_ROWS = 4;
/** `voices`: 0, 1 or none for each who sings, in the order of the microphones. `side`: 'full', 'left' or 'right'; `isAway`: on the
    other side of the words than the own voice's; so many of the `rows` are `above` the words. */
function rowPlan(voices) {
  const all = voices.map((_, i) => i), places = [];
  const pairs = singers => Array.from({ length:Math.ceil(singers.length / 2) }, (_, i) => singers.slice(2 * i, 2 * i + 2));
  const planOf = (rows, above, isDuet) => {
    rows.forEach((singers, row) => singers.forEach((singer, i) => {
      places[singer] = { row, side:singers.length === 1 ? 'full' : i ? 'right' : 'left', isAway:isDuet && (voices[singer] === 0) !== row < above };
    }));
    return { places, rows:rows.length, above, isDuet };
  };
  if (voices.length < PAIRS_FROM) return planOf(all.map(i => [i]), Math.ceil(voices.length / 2), false);
  const [first, second] = [0, 1].map(voice => all.filter(i => voices[i] === voice));
  // One voice only, also when nobody sings a duet's other one
  if (!first.length || !second.length) return planOf(pairs(all), Math.ceil(all.length / 4), false);
  // Two odd groups of eight: the last of the larger one goes to the smaller one's free half
  if (Math.ceil(first.length / 2) + Math.ceil(second.length / 2) > MOST_ROWS) {
    if (first.length > second.length) second.push(first.pop()); else first.push(second.pop());
  }
  const above = pairs(first);
  return planOf([...above, ...pairs(second)], above.length, true);
}
/** The upper or the lower voice of a duet; `isAway`: filled. */
const sign = (voice, isAway) => h('span.e-sg', { 'aria-hidden':'true', class:(voice ? 'low' : '') + (isAway ? ' away' : '') });
/** Who sings the next song into a microphone, as they will stand; null with fewer than five. */
function placesOf(plan) {
  const singing = plan?.takes.filter(take => take.mic).sort((a, b) => a.mic - b.mic) || [];
  return singing.length < PAIRS_FROM ? null : { singing, plan:rowPlan(singing.map(take => take.voice)) };
}

// ── The stage: my place on the TV. ──
STAGE.next = (about, isSmall) => {
  const made = plain.next(about, isSmall), place = !isSmall && myPlace(about);
  if (place) made.firstElementChild.after(place);
  return made;
};
function myPlace(about) {
  const stand = placesOf(planOf(state.next, about)), at = stand ? stand.singing.findIndex(take => take.name === state.me) : -1;
  if (at < 0) return null;
  const { singing, plan } = stand, { row, side, isAway } = plan.places[at], { mic, voice, voiceName } = singing[at];
  const rows = Array.from({ length:plan.rows }, (_, i) => h('span', null, plan.places.flatMap((place, one) => place.row === i ? [{ place, one }] : [])
    .sort((a, b) => (a.place.side === 'right') - (b.place.side === 'right')).map(({ one }) => h('i', { class:one === at ? 'mb ' + micOf(mic)?.color : '' }))));
  rows.splice(plan.above, 0, ...Array.from({ length:plan.isDuet ? 2 : 1 }, () => h('span.e-words')));
  const name = row === plan.rows - 1 ? 'bottom' : ['top', 'second', 'third'][row];
  return h('div.e-place', { data:{ key:'place' } }, h('span.e-tv', { 'aria-hidden':'true' }, rows), h('span.tx', null, h('b', null, t('eight.place', t('eight.row_' + name), t('eight.side_' + side))),
    plan.isDuet ? small(sign(voice, isAway), t(voice ? 'eight.lower_words' : 'eight.upper_words', voiceName || partName(about.row?.[8], voice))) : small(t('eight.your_place'))));
}
/** "you and 6 others": eight names are too many for a line. */
namesOf = singers => {
  if (singers.length < PAIRS_FROM) return plain.namesOf(singers);
  const others = singers.length - 1, few = 'eight.and_others_' + new Intl.PluralRules(language()).select(others);
  return t(T[few] ? few : 'eight.and_others', nameOf(singers.find(one => one.name && one.name === state.me) || singers[0]), others);
};
lackLine = plan => {
  const made = plain.lackLine(plan), lacking = plan?.takes.filter(take => !take.mic).length;
  if (made && lacking > 3) made.querySelector('.tx').textContent = counted('sofa.without_mic', lacking);
  return made;
};

// ── The opened song: in a duet of five or more the sign of the voice at each name. ──
nextParts = about => {
  const made = plain.nextParts(about), stand = placesOf(planOf(state.next, about));
  if (stand?.plan.isDuet) planOf(state.next, about).takes.forEach((take, i) => {
    if (take.voice !== null) made[0].children[i].querySelector('b').append(' ', sign(take.voice, stand.plan.places[stand.singing.indexOf(take)]?.isAway));
  });
  return made;
};
runningParts = () => {
  const made = plain.runningParts(), singing = controls.players.filter(player => player.selected);
  if (controls.isDuet && singing.length >= PAIRS_FROM) singing.forEach((player, i) => { if (player.voice >= 0) made[0].children[i].querySelector('b').append(' ', sign(player.voice)); });
  return made;
};

// ── "Who sings?": a line for each, in a duet with the signs of the two voices; how hard it is and which microphone, when asked for. ──
let showsDetails = false;
el('whoTitle').after(el('swapVoices'));
el('swapVoices').querySelector('b').dataset.t = 'eight.swap';
el('voices').before(h('div#whoParts'));
el('voices').after(h('button.btn.sm#whoDetails', { onclick() { showsDetails = !showsDetails; showVoices(); } }, icon('tune', 's'), h('span', { data:{ t:'eight.details' } })));
voiceRow = one => {
  const made = plain.voiceRow(one), person = made.querySelector('.person'), how = made.querySelector('.how'), seg = made.querySelector('.seg'), mic = made.querySelector('.mp');
  if (seg) {
    seg.classList.add('e-ud');
    seg.querySelectorAll('button').forEach((button, voice) => { button.setAttribute('aria-label', button.textContent); button.replaceChildren(sign(voice)); });
    person.append(seg);
    if (mic) how.prepend(mic);
  }
  if (how && (!showsDetails || !how.childElementCount)) how.remove();
  return made;
};
showVoices = () => {
  plain.showVoices();
  const names = picking.duet ? [0, 1].map(voice => partName(picking.parts, voice)) : [];
  renew(el('whoParts'), names.map((name, voice) => h('span', null, sign(voice), h('span', null, name))));
  // Short ones stand above their column of the signs
  el('whoParts').classList.toggle('cols', names.every(name => name.length <= 7));
  el('whoDetails').classList.toggle('on', showsDetails);
  el('whoDetails').setAttribute('aria-pressed', showsDetails);
};
showWho = () => {
  plain.showWho();
  if (picking) say(el('whoAdd').lastElementChild, t('sofa.sing_later') + (chosen.length ? ' · ' + counted('eight.people', chosen.length) : ''));
};

// ── The queue: a duet of five or more, the singers of each voice together. ──
whoSings = about => {
  const made = plain.whoSings(about), { singers } = about;
  if (singers.length < PAIRS_FROM || singers[0].voice === undefined) return made;
  return [0, 1].map(voice => {
    const those = singers.filter(one => one.voice === voice);
    return those.length > 0 && h('span.e-vc', { title:partName(about.row?.[8], voice) }, sign(voice), those.map(one => {
      const mic = one.mic ? micOf(one.mic) : state.mics.find(slot => slot.usable && slot.holder === one.name);
      return h('span', null, mic && badge(mic), h('em', null, one.name || (mic ? micName(mic) : t('sofa.mic_n', one.mic))));
    }));
  });
};

useTexts({ lang:language(), texts:T, languages:OPENED.texts.languages });
