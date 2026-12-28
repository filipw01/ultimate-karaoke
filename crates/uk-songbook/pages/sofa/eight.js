// ── What only more than four microphones need: up to eight sing. It comes once the TV has so many (show) and takes the
// place of some functions of the page, or changes what they made. It also comes for a duet of both voices, with any number:
// for my place on the TV. The rest waits for the fifth microphone. ──
const [placeStyle, manyStyle] = EIGHT_STYLE.split('/* many */');
document.head.append(h('style', null, placeStyle));
const plain = { t, useTexts, namesOf, voiceRow, showVoices, showWho, lackLine, whoSings, nextParts, runningParts, next:STAGE.next };
useTexts = found => {
  Object.assign(found.texts, EIGHT_TEXTS[found.lang]);
  plain.useTexts(found);
};
// "At most four" is no longer true
t = (key, ...values) => plain.t(key === 'sofa.queue_singers' && state.mics.length > 4 ? 'eight.singers' : key, ...values);

// ── Who stands where: as the TV works it out (packages/game-view/src/rows.ts), by the same table of cases. ──
const PAIRS_FROM = 5;
/** Of five singers and more, so many of a voice: so many in each row, counted from that voice's words. Up to four, each has a row. */
const APART = [[], [1], [1, 1], [2, 1], [2, 2], [3, 2], [3, 3], [3, 2, 2]];
/** `voices`: 0, 1 or none for each who sings, in the order of the microphones. `column` from the left, `of` so many in the row;
    so many of the `rows` are `above`; `apart`: both voices are sung, their words at the top and at the bottom. */
function rowPlan(voices) {
  const all = voices.map((_, i) => i), places = [];
  const cut = (singers, sizes, at = 0) => sizes.map(size => singers.slice(at, at += size));
  const planOf = (rows, above, apart) => {
    rows.forEach((singers, row) => singers.forEach((singer, column) => { places[singer] = { row, column, of:singers.length }; }));
    return { places, rows:rows.length, above, apart };
  };
  const [first, second] = [0, 1].map(voice => all.filter(i => voices[i] === voice));
  if (first.length && second.length) {
    // The second voice's words are below: its first row is the lowest one
    const sizes = count => voices.length < PAIRS_FROM ? Array(count).fill(1) : APART[count];
    const above = cut(first, sizes(first.length));
    return planOf([...above, ...cut(second, [...sizes(second.length)].reverse())], above.length, true);
  }
  // One voice only, also when nobody sings a duet's other one
  if (voices.length < PAIRS_FROM) return planOf(all.map(i => [i]), Math.ceil(voices.length / 2), false);
  const rows = cut(all, Array.from({ length:Math.ceil(all.length / 2) }, () => 2));
  return planOf(rows, Math.ceil(rows.length / 2), false);
}
/** The upper or the lower voice of a duet. */
const sign = voice => h('span.e-sg', { 'aria-hidden':'true', class:voice ? 'low' : '' });
/** Who sings the next song into a microphone, as they will stand; null where there is nothing to look for: fewer than five
    and one voice. */
function placesOf(plan) {
  const singing = plan?.takes.filter(take => take.mic).sort((a, b) => a.mic - b.mic) || [], rows = rowPlan(singing.map(take => take.voice));
  return singing.length >= PAIRS_FROM || rows.apart ? { singing, plan:rows } : null;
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
  const { singing, plan } = stand, { row, column, of } = plan.places[at], { mic, voice, voiceName } = singing[at];
  const rows = Array.from({ length:plan.rows }, (_, i) => h('span', { class:plan.apart && i === plan.above ? 'e-gap' : '' }, plan.places
    .flatMap((place, one) => place.row === i ? [{ place, one }] : []).sort((a, b) => a.place.column - b.place.column)
    .map(({ one }) => h('i', { class:one === at ? 'mb ' + micOf(mic)?.color : '' }))));
  // The words: the first voice's at the top and the second's at the bottom; one voice's in the middle
  const words = () => h('span.e-words');
  if (plan.apart) rows.unshift(words()), rows.push(words()); else rows.splice(plan.above, 0, words());
  const name = row === plan.rows - 1 ? 'bottom' : ['top', 'second', 'third'][row];
  const side = of === 1 ? 'full' : column === 0 ? 'left' : column === of - 1 ? 'right' : 'middle';
  return h('div.e-place', { data:{ key:'place' } }, h('span.e-tv', { 'aria-hidden':'true' }, rows), h('span.tx', null, h('b', null, t('eight.place', t('eight.row_' + name), t('eight.side_' + side))),
    plan.apart ? small(sign(voice), t(voice ? 'eight.lower_words' : 'eight.upper_words', voiceName || partName(about.row?.[8], voice))) : small(t('eight.your_place'))));
}
/** "you and 6 others": eight names are too many for a line. */
namesOf = singers => {
  if (singers.length < PAIRS_FROM) return plain.namesOf(singers);
  const others = singers.length - 1, few = 'eight.and_others_' + new Intl.PluralRules(language()).select(others);
  return t(T[few] ? few : 'eight.and_others', nameOf(singers.find(one => one.name && one.name === state.me) || singers[0]), others);
};
lackLine = plan => {
  const made = plain.lackLine(plan), lacking = plan?.takes.filter(take => !take.mic).length;
  if (made && lacking > 3 && many()) made.querySelector('.tx').textContent = counted('sofa.without_mic', lacking);
  return made;
};

// ── The opened song: where the words are apart, or a duet has five and more, the sign of the voice at each name. ──
nextParts = about => {
  const made = plain.nextParts(about), stand = placesOf(planOf(state.next, about));
  if (stand?.plan.apart) planOf(state.next, about).takes.forEach((take, i) => {
    if (take.voice !== null) made[0].children[i].querySelector('b').append(' ', sign(take.voice));
  });
  return made;
};
runningParts = () => {
  const made = plain.runningParts(), singing = controls.players.filter(player => player.selected);
  if (controls.isDuet && singing.length >= PAIRS_FROM) singing.forEach((player, i) => { if (player.voice >= 0) made[0].children[i].querySelector('b').append(' ', sign(player.voice)); });
  return made;
};

// ── "Who sings?": a line for each, in a duet with the signs of the two voices; how hard it is and which microphone, when asked for. ──
let isMany = false, showsDetails = false;
/** More than four microphones, now or earlier: the lists hold eight from then on. */
function many() {
  if (isMany || !(state.mics?.length > 4)) return isMany;
  document.head.append(h('style', null, manyStyle));
  el('whoTitle').after(el('swapVoices'));
  const swap = el('swapVoices').querySelector('b'), details = h('span', { data:{ t:'eight.details' } });
  swap.dataset.t = 'eight.swap';
  el('voices').before(h('div#whoParts'));
  el('voices').after(h('button.btn.sm#whoDetails', { onclick() { showsDetails = !showsDetails; showVoices(); } }, icon('tune', 's'), details));
  for (const one of [swap, details]) one.textContent = t(one.dataset.t);
  return isMany = true;
}
voiceRow = one => {
  const made = plain.voiceRow(one);
  if (!many()) return made;
  const person = made.querySelector('.person'), how = made.querySelector('.how'), seg = made.querySelector('.seg'), mic = made.querySelector('.mp');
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
  if (!many()) return;
  const names = picking.duet ? [0, 1].map(voice => partName(picking.parts, voice)) : [];
  renew(el('whoParts'), names.map((name, voice) => h('span', null, sign(voice), h('span', null, name))));
  // Short ones stand above their column of the signs
  el('whoParts').classList.toggle('cols', names.every(name => name.length <= 7));
  el('whoDetails').classList.toggle('on', showsDetails);
  el('whoDetails').setAttribute('aria-pressed', showsDetails);
};
showWho = () => {
  plain.showWho();
  if (picking && many()) say(el('whoAdd').lastElementChild, t('sofa.sing_later') + (chosen.length ? ' · ' + counted('eight.people', chosen.length) : ''));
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
