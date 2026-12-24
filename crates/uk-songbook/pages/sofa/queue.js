// ── The queue: tapped, a song shows what can be done with it; dragged by its handle, it moves. ──
let openedEntry = null, drag = null;
PAGE_OPENS.queueView = () => { refreshControls(); refreshTonight().then(showSungShelf); };
function showQueue() {
  if (!controls) return;
  const c = controls;
  el('queueBadge').hidden = !c.queue.length;
  say(el('queueBadge'), String(c.queue.length));
  // A song under the finger stays there
  if (drag) return;
  // The next one is on the stage already
  const onStage = ['next', 'rate'].includes(stageKind()) ? songToCome()?.entry : null;
  const shown = c.queue.filter(queued => queued.id !== onStage);
  if (!shown.some(queued => queued.id === openedEntry)) openedEntry = null;
  say(el('queueCount'), !shown.length ? '' : onStage ? t('sofa.after_this', shown.length) : counted('sofa.evening_songs', shown.length));
  renew(el('queued'), shown.map(queueRow));
  el('noQueue').hidden = c.queue.length > 0;
  showSungShelf();
}
/** Under the queue: the covers of what was sung, each song once, the latest first. */
function showSungShelf() {
  if (!tonight || !library || !controls) return;
  const rows = [...new Set(tonight.songs.map(song => songOf(song.songId, song.title, song.artist).row).filter(Boolean))].slice(0, 12);
  renew(el('sungShelf'), rows.length > 0 && [h('button.sh', { onclick:() => openSub('sungView') }, h('h2', null, t('sofa.sung_tonight')), icon('next')),
    h('div.shelf.covers', null, rows.map(row => h('button.open', { data:{ key:row[0], id:row[0] }, 'aria-label':row[1] + ' · ' + row[2], onclick:() => openSong(row) }, cover(row))))]);
}
function queueRow(queued) {
  const about = songOf(queued.songId, queued.title, queued.artist, queued.id), isOpen = openedEntry === queued.id;
  const isDuet = about.singers.some(one => one.voice !== undefined);
  return h('div.entry', { data:{ key:queued.id, id:queued.id, duet:isDuet }, class:(queued.available ? '' : 'off ') + (isOpen ? 'picked' : '') },
    h('div.line', null, h('button.open', { 'aria-expanded':isOpen, onclick:() => { openedEntry = isOpen ? null : queued.id; showQueue(); } }, coverOf(about),
      h('span.tx', null, h('b', null, queued.title), h('span.aw', { class:isDuet ? 'duet' : about.singers.length > 2 ? 'many' : '' }, h('span', null, queued.available ? queued.artist : t('sofa.unavailable')), h('span.who', null, whoSings(about))))),
    h('button.grip', { 'aria-label':t('sofa.move', queued.title), onpointerdown:event => startDrag(event, queued.id), onkeydown:event => moveByKey(event, queued.id), oncontextmenu:event => event.preventDefault() }, icon('grip'))),
    isOpen && queueActions(queued, about));
}
function queueActions(queued, about) {
  const act = (what, name, text, press, disabled = false) => h('button', { data:{ act:what }, disabled, onclick:press }, icon(name), t(text));
  const songId = queued.id;
  return h('div.acts', { data:{ key:'acts' } },
    act('up', 'arrow-up', 'sofa.move_up', () => control({ action:'move-up', songId })),
    act('down', 'arrow-down', 'sofa.move_down', () => control({ action:'move-down', songId })),
    act('top', 'to-top', 'sofa.sing_next', () => { openedEntry = null; return control({ action:'move-next', songId }); }),
    act('who', 'users', 'sofa.who_sings_short', () => whoQueued(about)),
    // Between two songs only: while one runs there is "Sing next"
    !isRunning() && act('now', 'play', 'sofa.sing_now', () => { openedEntry = null; return singNow(songId); }, !queued.available || isStarting),
    act('remove', 'trash', 'sofa.remove', () => removeQueued(about)));
}
/** Who sings a queued song: the microphone each of them holds, and the name; in a duet whose part. */
function whoSings(about) {
  if (!about.singers.length) return h('em', null, t('sofa.anybody'));
  return about.singers.map(one => {
    const mic = one.mic ? micOf(one.mic) : state.mics.find(slot => slot.usable && slot.holder === one.name);
    const who = one.name || (mic ? micName(mic) : t('sofa.mic_n', one.mic));
    const text = one.voice === undefined ? who : t('sofa.duet_line', who, partName(about.row?.[8], one.voice));
    return h('span', { class:one.voice === undefined ? '' : 'part' }, mic && badge(mic), h('em', { title:text }, text));
  });
}

function whoQueued(about) {
  const { row, entry, title, singers } = about;
  const send = async now => {
    const answer = await call('/api/queue', { action:'singers', songId:entry, singers:now, client });
    if (answer.status === 404) {
      // Closed only where it is still this song's list
      if (picking?.send === send) closeWho();
      toast(t('sofa.singers_late', title));
    } else if (!answer.ok) await singersRefused(await codeOf(answer));
    await refreshControls();
    return answer.ok;
  };
  pickSingers(singers, { duet:Boolean(row ? row[9] : singers.some(one => one.voice !== undefined)), parts:row?.[8], send });
  picking.isAlone = true;
  openWho();
}
/** Taken out; "Undo" puts it back for the same people, where it was: before the first that is left of those behind it. */
async function removeQueued(about) {
  const { row, entry, title, singers } = about, behind = controls.queue.slice(controls.queue.findIndex(queued => queued.id === entry) + 1);
  if (!await control({ action:'remove-queue', songId:entry })) return;
  toast(t('sofa.removed', title), row && { label:t('sofa.undo'), act:async () => {
    try {
      const answer = await call('/api/queue', { action:'add', songId:row[0], singers, next:false, client });
      if (!answer.ok) return toast(t('sofa.undo_late'));
      const { id } = await answer.json();
      await refreshControls();
      const before = behind.find(one => controls.queue.some(queued => queued.id === one.id))?.id;
      const isThere = !before || await control({ action:'move-to', songId:id, before }, true);
      toast(t(isThere ? 'sofa.back_in_place' : 'sofa.back_at_end', title));
    } catch { noAnswer(); }
  } });
}

// ── Moving by the handle: the others make room; let go, it is one request. ──
function startDrag(event, id) {
  if (event.button || drag) return;
  if (openedEntry) { openedEntry = null; showQueue(); }
  const all = [...el('queued').children], from = all.findIndex(row => row.dataset.id === id);
  if (from < 0) return;
  event.preventDefault();
  const row = all[from], grip = row.querySelector('.grip');
  grip.setPointerCapture(event.pointerId);
  drag = { id, row, grip, all, from, to:from, startY:event.clientY + scrollY, y:event.clientY, tall:row.offsetHeight, tops:all.map(one => one.offsetTop) };
  row.classList.add('moving');
  for (const other of all) if (other !== row) other.classList.add('still');
  grip.onpointermove = move => { if (drag) { drag.y = move.clientY; placeDrag(); } };
  grip.onpointerup = () => endDrag(true);
  grip.onpointercancel = grip.onlostpointercapture = () => endDrag(false);
  drag.timer = setInterval(scrollWhileDragging, 16);
}
function placeDrag() {
  const { row, all, from, tops, tall } = drag, by = drag.y + scrollY - drag.startY, top = tops[from] + by;
  // Another one makes room once the edge that comes first is over its middle
  const to = drag.to = all.filter((other, i) => i !== from && (i > from ? top + tall : top) > tops[i] + other.offsetHeight / 2).length;
  row.style.transform = `translateY(${by}px)`;
  all.forEach((other, i) => {
    if (i !== from) other.style.transform = i > from && i <= to ? `translateY(${-tall}px)` : i < from && i >= to ? `translateY(${tall}px)` : '';
  });
}
function scrollWhileDragging() {
  const foot = el('dock').getBoundingClientRect().top, step = drag.y < 80 && scrollY > 0 ? -8 : drag.y > foot - 40 ? 8 : 0;
  if (step) { scrollBy(0, step); placeDrag(); }
}
async function endDrag(isDone) {
  if (!drag) return;
  const { id, row, grip, all, from, to, timer } = drag;
  drag = null;
  clearInterval(timer);
  grip.onpointermove = grip.onlostpointercapture = null;
  for (const one of all) { one.classList.remove('moving', 'still'); one.style.transform = ''; }
  if (!isDone || to === from) return showQueue();
  const before = all.filter(one => one !== row)[to]?.dataset.id ?? null;
  const moved = controls.queue.find(queued => queued.id === id), rest = controls.queue.filter(queued => queued !== moved);
  if (moved) {
    // Shown at once; the TV's answer follows
    rest.splice(before === null ? rest.length : rest.findIndex(queued => queued.id === before), 0, moved);
    controls.queue = rest;
    showQueue();
  }
  await control({ action:'move-to', songId:id, before });
}
async function moveByKey(event, id) {
  const action = { ArrowUp:'move-up', ArrowDown:'move-down' }[event.key];
  if (!action) return;
  event.preventDefault();
  await control(action === 'move-up' ? { action:'move-up', songId:id } : { action:'move-down', songId:id });
  document.querySelector(`#queued [data-key="${CSS.escape(id)}"] .grip`)?.focus();
}
