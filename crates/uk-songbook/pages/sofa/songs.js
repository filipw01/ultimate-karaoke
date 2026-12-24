// ── Songs: the catalog comes once per library version; search and filter run here. A song is
// [id, title, artist, year, languages, genres, stars, usdb, part names, duet, cover's tag]. ──
let charts = new Map();
let library = null, libraryVersion = null, loadingLibrary = false, shownSongs = 100, sort = 'name';

function partName(names, voice) {
  return names?.[voice] || t('sofa.voice', voice + 1);
}
function partLine(text) {
  return h('span.part', { title:text }, text);
}

// ── Covers: asked for when they come near the screen, three at a time, and no longer when they left it before their turn.
// Until one is there, and for a song without one, the page draws its own: rings and the initials. ──
const COVERS_AT_ONCE = 3, NO_COVER_MS = 120000;
const waitingCovers = new Set(), comingCovers = new Map(), noCover = new Map();
const nearCovers = new IntersectionObserver(seen => {
  for (const { target, isIntersecting } of seen) {
    if (isIntersecting) { waitingCovers.add(target); continue; }
    waitingCovers.delete(target);
    const picture = comingCovers.get(target);
    if (!picture) continue;
    picture.onload = picture.onerror = null;
    picture.src = '';
    comingCovers.delete(target);
  }
  nextCovers();
}, { rootMargin:'300px' });
function nextCovers() {
  for (const box of waitingCovers) {
    if (comingCovers.size >= COVERS_AT_ONCE) return;
    waitingCovers.delete(box);
    if (!box.isConnected) continue;
    const { cover, wide } = box.dataset, picture = new Image();
    const [id, tag] = JSON.parse(cover);
    const over = () => { comingCovers.delete(box); nearCovers.unobserve(box); nextCovers(); };
    picture.alt = '';
    picture.decoding = 'async';
    picture.onload = () => { box.append(picture); box.classList.remove('none'); over(); };
    picture.onerror = () => { noCover.set(cover, Date.now()); box.classList.add('none'); over(); };
    comingCovers.set(box, picture);
    picture.src = '/api/cover?' + new URLSearchParams({ id, v:tag, w:wide || 160, pin });
  }
}
function watchCovers(box) {
  for (const one of box.querySelectorAll('.cv[data-wants]')) {
    one.removeAttribute('data-wants');
    nearCovers.observe(one);
  }
}

const HUES = [18, 345, 312, 282, 255, 215, 190, 165, 42];
/** The colour of an artist's songs that have no cover. */
function hueOf(artist) {
  let sum = 0;
  for (let i = 0; i < artist.length; i++) sum += artist.charCodeAt(i) * (i + 3);
  return HUES[sum % HUES.length];
}
function initialsOf(artist) {
  const words = artist.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  return ((words[0]?.[0] || '♪') + (words[1]?.[0] || '')).toUpperCase();
}
/** The cover of a catalog row; `title` and `artist` for a song that is not in the catalog. */
function cover(row, { title = row?.[1] || '', artist = row?.[2] || '', big = false } = {}) {
  const tag = row?.[10], key = JSON.stringify(tag ? [row[0], tag] : [title, artist]);
  const isGone = Date.now() - (noCover.get(key) || 0) < NO_COVER_MS, has = tag && !isGone;
  const box = document.createElement('span');
  box.className = 'cv' + (has ? '' : ' none') + (big ? ' big' : '');
  box.dataset.cover = key;
  box.dataset.initials = initialsOf(artist);
  box.setAttribute('aria-hidden', 'true');
  let corner = 0;
  for (const letter of title) corner += letter.charCodeAt(0);
  box.style.setProperty('--h', hueOf(artist));
  box.style.setProperty('--x', corner % 4 % 2 ? '0%' : '100%');
  box.style.setProperty('--y', corner % 4 > 1 ? '100%' : '0%');
  if (big) box.dataset.wide = 640;
  if (has) box.dataset.wants = '';
  return box;
}

// The main colour of a cover, asked for only where it lies behind something
const colours = new Map();
function colourOf(row, artist = row?.[2] || '') {
  const plain = `hsl(${hueOf(artist)} 34% 30%)`;
  if (!row?.[10]) return plain;
  const key = row[0] + '|' + row[10];
  if (!colours.has(key)) {
    colours.set(key, null);
    call('/api/cover-color?' + new URLSearchParams({ id:row[0], v:row[10] })).then(async answer => {
      if (!answer.ok) return;
      colours.set(key, (await answer.json()).color);
      showStage();
      if (song) showSongHead();
    }).catch(() => colours.delete(key));
  }
  return colours.get(key) || plain;
}

// Apart from the catalog: how often each song was sung and its ratings change all evening, the songs do not. By song id:
// [times sung, phones that rated it, liked, words and notes fit, 1 for a favourite]; a song without any is missing.
let numbers = {}, numbersVersion = null, loadingNumbers = false;
const NO_NUMBERS = [0, 0, null, null, 0];
const numbersOf = id => numbers[id] || NO_NUMBERS;
async function loadNumbers(version) {
  if (loadingNumbers) return;
  loadingNumbers = true;
  try {
    const answer = await call('/api/numbers');
    if (!answer.ok) return;
    const isFirst = numbersVersion === null;
    numbers = (await answer.json()).songs;
    numbersVersion = version;
    if (isFirst || sort !== 'name' || PICKS.favourite.on.size || PICKS.fresh.on.size) showSongs(false);
    if (!el('filterSheet').hidden) drawFilters();
    if (song) showFacts();
  } catch { /* asked again with the next state */ }
  finally { loadingNumbers = false; }
}

// What the list may be sorted by: the number, how many rated it, and how the row shows it.
const decimal = value => value.toLocaleString(language(), { minimumFractionDigits:1, maximumFractionDigits:1 });
const SORTS = {
  name:null,
  plays:id => { const [plays] = numbersOf(id); return plays ? [plays, 0, plays + '×'] : null; },
  liked:id => { const [, rated, liked] = numbersOf(id); return liked === null ? null : [liked, rated, '★ ' + decimal(liked)]; },
  accuracy:id => { const [, rated, , accuracy] = numbersOf(id); return accuracy === null ? null : [accuracy, rated, '★ ' + decimal(accuracy)]; },
};
const SORT_NAMES = { name:'sofa.sort_name', plays:'sofa.sort_plays', liked:'sofa.sort_liked', accuracy:'sofa.sort_accuracy' };

// What the filters look at. A song may have several values (`of`): it is there for each of them. `on`: the chosen ones with
// how they are called; they stay while the page is open, also when the library changes. Of one kind any will do, of several
// kinds each must fit, as on the TV (Core SongQuery, SongFacets). Languages and genres are known without upper case.
const spelled = { language:[], genre:[] };
const known = value => value.toLowerCase();
const PICKS = {
  duet:{ title:null, on:new Map(), of:row => row[9] ? [1] : [] },
  favourite:{ title:null, on:new Map(), of:row => numbersOf(row[0])[4] ? [1] : [] },
  fresh:{ title:null, on:new Map(), of:row => numbersOf(row[0])[0] ? [] : [1] },
  language:{ title:'sofa.language', on:new Map(), of:row => row[4].map(i => known(spelled.language[i])) },
  decade:{ title:'sofa.decade', on:new Map(), of:row => row[3] >= 1000 && row[3] <= 9999 ? [Math.floor(row[3] / 10) * 10] : [] },
  genre:{ title:'sofa.genre', on:new Map(), of:row => row[5].map(i => known(spelled.genre[i])) },
};
const ONE_NAME = { duet:'sofa.duets', favourite:'library.filter_favourites', fresh:'sofa.fresh' };
function calledIn(kind, value) {
  if (ONE_NAME[kind]) return t(ONE_NAME[kind]);
  if (kind === 'decade') return value >= 1910 && value < 2000 ? t('sofa.decade_1900s', value - 1900) : t('sofa.decade_of', value);
  return spelled[kind].find(one => known(one) === value) || PICKS[kind].on.get(value);
}
/** Whether a song passes the filters, or all but those of one kind. */
function passes(row, but) {
  for (const kind in PICKS) if (kind !== but && PICKS[kind].on.size && !PICKS[kind].of(row).some(value => PICKS[kind].on.has(value))) return false;
  return true;
}
const picksOn = () => Object.entries(PICKS).flatMap(([kind, pick]) => [...pick.on.keys()].map(value => [kind, value]));

/** The songs of the list now: filter, order, search. The search puts the best hits first and else keeps the order; equal
    ones, and those without a number, stay in the catalog's. */
function foundSongs() {
  let found = picksOn().length ? library.filter(row => passes(row)) : library;
  const worth = SORTS[sort];
  if (worth) found = found.map(row => ({ row, by:worth(row[0]) || [-1, 0] }))
    .sort((a, b) => b.by[0] - a.by[0] || b.by[1] - a.by[1]).map(one => one.row);
  return SongSearch.find(found, el('search').value, 'all');
}

// Kinds whose rare values are shown too
const unfolded = new Set();
const FEW = 12;
function openFilters() {
  unfolded.clear();
  drawFilters();
  showSheet('filterSheet');
}
function closeFilters() { hideSheet('filterSheet'); }
function clearFilters() {
  for (const kind in PICKS) PICKS[kind].on.clear();
  filtersChanged();
}
function togglePick(kind, value) {
  const { on } = PICKS[kind];
  if (!on.delete(value)) on.set(value, calledIn(kind, value));
  filtersChanged();
}
function sortBy(order) {
  sort = order;
  filtersChanged();
}
function filtersChanged() {
  showSongs(true);
  if (!el('filterSheet').hidden) drawFilters();
}

/** How many songs have each value. */
function countsOf(rows, kind) {
  const counts = new Map();
  for (const row of rows) for (const value of PICKS[kind].of(row)) counts.set(value, (counts.get(value) || 0) + 1);
  return counts;
}

/** Each value of the songs found, with how many have it beside the filters of the other kinds. */
function drawFilters() {
  if (!library) return;
  renew(el('sorts'), Object.keys(SORTS).map(order => h('button', { data:{ key:order, sort:order }, class:order === sort ? 'on' : '',
    'aria-pressed':order === sort, onclick:() => sortBy(order) }, t(SORT_NAMES[order]))));
  const searched = SongSearch.find(library, el('search').value, 'all');
  const alone = [], groups = [];
  for (const [kind, { title, on }] of Object.entries(PICKS)) {
    const counts = countsOf(searched.filter(row => passes(row, kind)), kind);
    for (const value of on.keys()) if (!counts.has(value)) counts.set(value, 0);
    if (!counts.size) continue;
    let values = [...counts].map(([value, count]) => ({ value, count, name:calledIn(kind, value) }));
    values.sort(kind === 'decade' ? (a, b) => b.value - a.value : (a, b) => b.count - a.count || a.name.localeCompare(b.name));
    const isFolded = values.length > FEW + 1 && kind !== 'decade' && !unfolded.has(kind), all = values.length;
    if (isFolded) values = values.filter((one, i) => i < FEW || on.has(one.value));
    const chips = values.map(({ value, count, name }) => h('button.chip', { data:{ key:kind + value, kind, value }, class:on.has(value) ? 'on' : '',
      'aria-pressed':on.has(value), onclick:() => togglePick(kind, value) }, name, h('small', null, count)));
    if (isFolded && all > values.length) chips.push(h('button.chip', { data:{ key:'more', more:kind }, onclick:() => { unfolded.add(kind); drawFilters(); } }, t('sofa.more')));
    if (title) groups.push(h('div.lbl', { data:{ key:'l' + kind } }, t(title)), h('div.wrap', { data:{ key:'g' + kind } }, chips));
    else alone.push(chips);
  }
  renew(el('filterGroups'), alone.length > 0 && h('div.wrap', { data:{ key:'alone' }, style:{ 'margin-top':'12px' } }, alone), groups);
  say(el('filterDone'), counted('sofa.show_songs', foundSongs().length));
  el('filterClear').disabled = !picksOn().length;
}

let quickPicks = [];
/** What most of this library's songs have in common, to tap without opening the filters. */
function findQuickPicks() {
  const most = (kind, count) => [...countsOf(library, kind)].filter(([, many]) => many > 2 && many < library.length)
    .sort((a, b) => b[1] - a[1]).slice(0, count).map(([value]) => [kind, value]);
  quickPicks = [...(library.some(row => row[9]) ? [['duet', 1]] : []), ...most('language', 2), ['fresh', 1], ...most('decade', 2), ...most('genre', 1)];
}
/** The row under the search: the filters that are on, then the quick ones that are not. */
function showPicked() {
  const on = picksOn();
  el('openFilters').classList.toggle('on', on.length > 0 || sort !== 'name');
  el('openFilters').setAttribute('aria-label', t('sofa.filter') + (on.length ? ' · ' + on.length : ''));
  el('filterCount').hidden = !on.length;
  say(el('filterCount'), String(on.length));
  el('picked').hidden = !on.length;
  renew(el('picked'), on.map(([kind, value]) => h('button.chip.on', { data:{ key:kind + value, kind, value },
    'aria-label':t('sofa.filter_off', calledIn(kind, value)), onclick:() => togglePick(kind, value) }, calledIn(kind, value), icon('x', 'xs'))),
  on.length > 1 && h('button.chip', { data:{ key:'all' }, onclick:clearFilters }, t('sofa.filter_clear')));
  renew(el('quick'), quickPicks.filter(([kind, value]) => !PICKS[kind].on.has(value) && (kind !== 'fresh' || Object.keys(numbers).length))
    .map(([kind, value]) => h('button.chip', { data:{ key:kind + value, quick:kind }, onclick:() => togglePick(kind, value) }, calledIn(kind, value))));
}

// Asked for while the page opens, together with the state. Without the PIN there is no answer yet; then it is asked for again.
let songsAhead = ask('/api/library?v=' + OPENED.library, { headers:{ 'X-Pin':pin } }).catch(() => null);
async function loadLibrary(version) {
  if (loadingLibrary) return;
  loadingLibrary = true;
  try {
    const ahead = version === OPENED.library ? await songsAhead : null;
    songsAhead = null;
    const answer = ahead?.ok ? ahead : await call('/api/library?v=' + version);
    if (!answer.ok) return;
    const found = await answer.json();
    SongSearch.index(found.songs);
    library = found.songs;
    [spelled.language, spelled.genre] = [found.languages, found.genres];
    charts = new Map(library.map(row => [row[0], row]));
    libraryVersion = version;
    forgetRows();
    findQuickPicks();
    showTonight();
    showSongs(false);
    if (!el('filterSheet').hidden) drawFilters();
    tellOpening(songsCameFrom());
    // Only now, so that the songs come first
    if (controls) showQueue(); else refreshControls();
    loadFonts();
  } catch { /* asked again with the next state */
  } finally {
    loadingLibrary = false;
  }
}

/** The page's own letters come after the songs; until then the phone's are there. A file is only fetched for letters it has. */
function loadFonts() {
  if (!document.fonts || document.fonts.size) return;
  for (const [family, file] of [['Figtree', 'figtree'], ['Bricolage', 'bricolage']])
    for (const [part, range] of [['-ext', 'U+100-2FF,U+1E00-1EFF'], ['', 'U+0-FF,U+2000-206F,U+20AC,U+2212,U+00D7']])
      document.fonts.add(new FontFace(family, `url(/fonts/${file}${part}.woff2)`, { weight:'300 900', unicodeRange:range, display:'swap' }));
}

// ── The list. A song's row is made once per catalog and language and kept: the list comes back at once, with its covers. ──
const rows = new Map();
function forgetRows() { rows.clear(); shelves = null; }
const rowShape = h('div.song', null, h('button.open', { type:'button' }, h('span.tx', null, h('b'), h('small'))), h('span.n'), h('button.add', { type:'button' }, icon('plus')));
function songRow(song) {
  let row = rows.get(song[0]);
  if (!row) {
    row = rowShape.cloneNode(true);
    const open = row.firstChild, text = open.firstChild;
    row.dataset.id = song[0];
    open.prepend(cover(song));
    text.firstChild.textContent = song[1];
    text.lastChild.textContent = song[2] + (song[9] ? ' · ' + t('sofa.duet') : '');
    row.lastChild.setAttribute('aria-label', t('sofa.add_song', song[1]));
    rows.set(song[0], row);
  }
  const by = SORTS[sort]?.(song[0])?.[2] || '';
  if (row.children[1].textContent !== by) row.children[1].textContent = by;
  return row;
}
/** One tap for the whole list: the + adds, the rest opens. */
function tapSong(event) {
  const row = event.target.closest('.song'), picked = row && charts.get(row.dataset.id);
  if (!picked) return;
  if (event.target.closest('.add')) quickAdd(picked, event.target.closest('.add'));
  else openSong(picked);
}

const IN_GROUP = 4;
let openGroup = null, typedBefore = '', shelves = null;
function clearSearch() {
  el('search').value = '';
  showSongs(true);
  el('search').focus();
}
function showSongs(fromTop) {
  if (!library) return;
  const typed = el('search').value.trim(), found = foundSongs(), on = picksOn().length;
  if (typed !== typedBefore) { openGroup = null; typedBefore = typed; }
  if (fromTop) shownSongs = 100;
  el('search').placeholder = counted('sofa.search', library.length);
  if (!el('search').hasAttribute('aria-label')) el('search').setAttribute('aria-label', t('sofa.tab_songs'));
  el('searchClear').hidden = !typed;
  showPicked();
  const place = el(typed ? 'makeEnd' : 'makeTop');
  if (el('makeRow').parentNode !== place) place.append(el('makeRow'));
  showShelves(!typed && !on && sort === 'name');
  el('noSongs').hidden = found.length > 0;
  say(el('noSongs'), t(on ? 'sofa.no_songs_filters' : 'sofa.no_songs'));
  el('surprise').disabled = !found.length;

  // Searched: titles and artists apart
  const groups = typed ? { title:[], artist:[], other:[] } : null;
  if (groups) for (const row of found) groups[SongSearch.where(row, typed)].push(row);
  const some = groups ? Object.keys(groups).filter(group => groups[group].length) : [];
  el('listHead').hidden = some.length > 1 || !found.length;
  if (some.length > 1) {
    el('songs').replaceChildren(...some.flatMap(group => {
      const isOpen = openGroup === group, all = groups[group], isMore = all.length > IN_GROUP;
      const head = h('button.sh', { data:{ group }, 'aria-expanded':isOpen, disabled:!isMore, style:{ opacity:1 }, onclick:() => { openGroup = isOpen ? null : group; showSongs(false); } },
        h('h2', null, t('sofa.group_' + group)), isMore && icon(isOpen ? 'down' : 'next'), h('small', null, counted('sofa.evening_songs', all.length)));
      return [head, ...all.slice(0, isOpen ? shownSongs : IN_GROUP).map(songRow)];
    }));
    listedSongs = openGroup ? groups[openGroup] : [];
    listEnd = openGroup ? some.slice(some.indexOf(openGroup) + 1).length === 0 : true;
  } else {
    say(el('listName'), t(typed ? 'sofa.group_' + (some[0] || 'other') : sort !== 'name' ? SORT_NAMES[sort] : on ? 'sofa.filtered' : 'sofa.all_songs'));
    say(el('listCount'), typed || on || sort !== 'name' ? counted('sofa.evening_songs', found.length) : '');
    el('songs').replaceChildren(...found.slice(0, shownSongs).map(songRow));
    listedSongs = found;
    listEnd = true;
  }
  watchCovers(el('songs'));
}
// The list goes on by itself when its end comes near.
let listedSongs = [], listEnd = true;
new IntersectionObserver(([end]) => {
  if (!end.isIntersecting || listedSongs.length <= shownSongs) return;
  const more = listedSongs.slice(shownSongs, shownSongs + 100);
  shownSongs += 100;
  if (!listEnd) return showSongs(false);
  el('songs').append(...more.map(songRow));
  watchCovers(el('songs'));
}, { rootMargin:'1200px' }).observe(el('moreSongs'));

/** Shelves over the whole list: what is sung often here, and what nobody has sung yet. */
function showShelves(isShown) {
  el('shelves').hidden = !isShown;
  if (!isShown || numbersVersion === null || shelves === numbersVersion) return;
  const often = library.filter(row => numbersOf(row[0])[0]).sort((a, b) => numbersOf(b[0])[0] - numbersOf(a[0])[0]);
  const fresh = library.filter(row => !numbersOf(row[0])[0]);
  // Others at every opening, the same ones while the page is open
  const mixed = shelves === null || !freshMixed.length ? fresh.map(row => [Math.random(), row]).sort((a, b) => a[0] - b[0]).map(one => one[1]) : freshMixed.filter(row => !numbersOf(row[0])[0]);
  freshMixed = mixed;
  shelves = numbersVersion;
  renew(el('shelves'), often.length > 2 && [shelf('often', t('sofa.shelf_often'), often.slice(0, 12), () => sortBy('plays')),
    fresh.length > 2 && shelf('fresh', t('sofa.fresh'), mixed.slice(0, 12), () => togglePick('fresh', 1))]);
}
let freshMixed = [];
function shelf(key, name, songs, open) {
  return h('div', { data:{ key, shelf:key } }, h('button.sh', { onclick:open }, h('h2', null, name), icon('next')),
    h('div.shelf', null, songs.map(row => h('div', { data:{ key:row[0], id:row[0] } },
      h('button.open', { onclick:() => openSong(row) }, cover(row), h('span.tx', null, h('b', null, row[1]), h('small', null, row[2]))),
      h('button.add', { 'aria-label':t('sofa.add_song', row[1]), onclick:event => quickAdd(row, event.currentTarget) }, icon('plus'))))));
}
