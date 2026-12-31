// ── Settings: the TV's own pages, row by row. A change shows at once and goes to the TV after the one before it; the answer
// says what the TV really has. ──
let roomPage = null, roomSections = [], roomBusy = false, roomSlot = '1', roomAsked = null, roomAskedTimer = null;
const roomChanges = new Map();
const ROOM_ICONS = { microphones:'mic', sound:'volume', game:'singer', video:'image', songs:'folder', online:'globe', phones:'phone', making:'wand', language:'languages', shortcuts:'keyboard', log:'log' };
PAGE_OPENS.roomView = readRoom;
let disposeCheck = null;
addEventListener('pagehide', leaveMicCheck);
addEventListener('pageshow', event => {
  if (event.persisted && tab === 'roomView') drawRoom();
});
function leaveMicCheck() {
  disposeCheck?.();
  disposeCheck = null;
}
async function checkRequest(body) {
  const response = await call('/api/mic-check', body);
  const data = await response.json();
  if (!response.ok) throw data.code;
  return data;
}
function startMicCheck() {
  if (roomBusy || roomChanges.size || disposeCheck) return;
  disposeCheck = globalThis.mountMicCheck(el('roomBody'), Number(roomSlot), checkRequest, t, finishMicCheck);
  scrollTo(0, 0);
}
function finishMicCheck() {
  leaveMicCheck();
  drawRoom();
  void roomRequest({action:'read'});
}
function readRoom() {
  leaveMicCheck();
  roomPage = null;
  drawRoom();
  return roomRequest({ action:'read' }).then(sendRoom);
}
function roomBack() {
  if (disposeCheck) return finishMicCheck();
  if (roomPage) { readRoom(); scrollTo(0, 0); } else openTab('homeView');
}
/** Whether the TV did it. Refused, the page shows again what the TV has. */
async function roomRequest(body) {
  if (roomBusy) return false;
  roomBusy = true;
  el('roomError').dataset.code = '';
  say(el('roomError'), '');
  let isDone = false;
  try {
    const answer = await call('/api/room', body, () => say(el('roomError'), t('sofa.still_busy'))), data = await answer.json();
    isDone = answer.ok;
    say(el('roomError'), '');
    if (isDone) { if (!roomChanges.size) roomSections = data; }
    else {
      roomChanges.clear();
      showRefusal('room', data.code);
      const now = body.action !== 'read' && await call('/api/room', { action:'read' });
      if (now?.ok) roomSections = await now.json();
    }
  } catch {
    roomChanges.clear();
    isDone = await isRoomChanged(body);
  } finally {
    roomBusy = false;
    drawRoom();
  }
  if (!isDone) el('roomError').scrollIntoView({ block:'center' });
  return isDone;
}
/** Without an answer the TV's own settings tell whether they changed; if they do not, it is said. */
async function isRoomChanged({ page, id, value }) {
  let now = null;
  if (await isThere()) try {
    const answer = await call('/api/room', { action:'read' });
    if (answer.ok) now = roomSections = await answer.json();
  } catch { /* gone meanwhile */ }
  const isDone = now?.find(one => one.page === page)?.rows.find(row => row.id === id)?.value === value;
  say(el('roomError'), isDone ? '' : t(now ? 'sofa.not_known' : 'sofa.offline'));
  return isDone;
}
async function saveRoom(row, value) {
  if (value !== null) row.value = value;
  roomChanges.set(row.id, { page:roomPage, id:row.id, value });
  drawRoom();
  return sendRoom();
}
async function sendRoom() {
  while (!roomBusy && roomChanges.size) {
    const [id, change] = roomChanges.entries().next().value;
    roomChanges.delete(id);
    await roomRequest({ action:'change', ...change });
  }
}
async function openOnTv() {
  if (await roomRequest({ action:'openTv' })) toast(t('sofa.room_tv_open'));
}
function openRoom(page) {
  roomPage = page;
  drawRoom();
  scrollTo(0, 0);
}
const slotOf = row => row.id.match(/^([1-8])[.]/)?.[1];

/** Drawn after a tap or an answer, never by a refresh: nothing is taken from under a finger. */
function drawRoom() {
  if (disposeCheck) return;
  const section = roomSections.find(part => part.page === roomPage);
  say(el('roomTitle'), t(section ? 'sofa.room_' + section.page : 'sofa.room'));
  if (tab === 'roomView' && isJoined()) el('langRow').hidden = Boolean(section);
  if (!section) {
    const link = (key, data, name, text, press) => h('button.lrow', { ...key, data, onclick:press }, icon(name), h('span.tx', null, h('b', null, t(text))), icon('next'));
    return renew(el('roomBody'), h('div.grp', { data:{ key:'list' } }, roomSections.map(part => link({}, { key:part.page, page:part.page }, ROOM_ICONS[part.page], 'sofa.room_' + part.page, () => openRoom(part.page))),
      link({ id:'roomTv' }, {}, 'tv', 'sofa.room_tv', openOnTv)));
  }
  const slots = [...new Set(section.rows.map(slotOf).filter(Boolean))];
  if (slots.length && !slots.includes(roomSlot)) roomSlot = slots[0];
  const rows = section.rows.filter(row => [undefined, roomSlot].includes(slotOf(row)));
  const check = roomPage === 'microphones' && slots.length > 0 && h('button.btn.go', {
    data:{ key:'check' }, onclick:startMicCheck, disabled:roomBusy || roomChanges.size > 0 ||
      !section.rows.some(row => row.id.endsWith('.room_mics_calibrate') && !row.disabled)
  }, t('sofa.check_start'));
  renew(el('roomBody'), check, slots.length > 0 && h('div.seg.ev-mics', { data:{ key:'slots' }, role:'group', 'aria-label':t('sofa.mics') }, slots.map(slot => {
    const mic = micOf(Number(slot));
    return h('button', { data:{ key:slot, slot }, class:slot === roomSlot ? 'on' : '', 'aria-pressed':slot === roomSlot, 'aria-label':mic ? micName(mic) : t('sofa.mic_n', slot), onclick() { roomSlot = slot; drawRoom(); } },
      mic && badge(mic), h('span', null, mic?.name || slot));
  })), h('div.ev-rows', { data:{ key:section.page + (slots.length ? roomSlot : '') } }, rows.map(roomRow)));
  // What stands in a field is not what its element was made with; a finger on a slider and a name being typed stay.
  for (const row of rows) {
    const field = el('roomBody').querySelector(`[data-setting="${row.id}"] :is(input, select)`);
    if (!field || held.has(row.id) || field.type === 'text' && field === document.activeElement) continue;
    field.value = row.value;
    if (field.type === 'range') showRoomStep(field, row);
    if (field.type === 'text') field.oninput();
  }
}
function showRoomStep(range, row) {
  const is = row.steps[range.value], box = range.closest('[data-setting]'), [less, more] = box.querySelectorAll('.step');
  say(box.querySelector('small'), T[is] || is);
  range.setAttribute('aria-valuetext', T[is] || is);
  filled(range);
  less.disabled = row.disabled || range.value === range.min;
  more.disabled = row.disabled || range.value === range.max;
}
const ROOM_ROWS = {
  slider(row, title) {
    const step = (by, text, name) => h('button.step', { 'aria-label':title + ': ' + t(name), onclick:() => saveRoom(row, row.value + by) }, text);
    return h('div', null, h('div.ev-nm', null, h('b', null, title), h('small')), h('div.ev-step', null, step(-1, '−', 'sofa.room_less'),
      h('input', { type:'range', min:0, max:row.steps.length - 1, value:row.value, 'aria-label':title, disabled:row.disabled,
        oninput(event) { held.add(row.id); showRoomStep(event.target, row); }, onchange(event) { held.delete(row.id); saveRoom(row, Number(event.target.value)); } }),
      step(1, '+', 'sofa.room_more')));
  },
  select(row, title) {
    const called = option => option.key ? t(option.key) : option.value;
    if (row.id.endsWith('room_color')) return h('div.ev-cols', { role:'radiogroup', 'aria-label':title }, row.choices.map(option => h('button', { data:{ key:option.value }, role:'radio',
      'aria-checked':option.value === row.value, 'aria-label':called(option), disabled:row.disabled, onclick:() => saveRoom(row, option.value) }, badge({ color:option.value }, 'l'))));
    return h('label.ev-one', null, h('b', null, title), h('select', { disabled:row.disabled, onchange:event => saveRoom(row, event.target.value) },
      row.choices.map(option => h('option', { value:option.value }, called(option)))), icon('down', 'xs'));
  },
  text(row, title) {
    const save = event => saveRoom(row, event.target.closest('.ev-one').querySelector('input').value);
    return h('div.ev-one', null, h('b', null, title), h('input', { type:'text', value:row.value, 'aria-label':title, disabled:row.disabled, onkeydown(event) { if (event.key === 'Enter') { event.target.blur(); save(event); } },
      oninput() { const now = el('roomBody').querySelector(`[data-setting="${row.id}"]`); now.querySelector('button').hidden = now.querySelector('input').value === row.value; } }),
    h('button.btn.sm', { hidden:'', onclick:save }, t('sofa.save')));
  },
  switch(row, title) {
    const set = { 'aria-pressed':row.value, disabled:row.disabled, onclick:() => saveRoom(row, !row.value) };
    return row.id.endsWith('off_tonight') ? h('button.btn', { ...set, class:row.value ? 'on' : '' }, title)
      : h('div.swr', null, h('div', null, h('b', null, title)), h('button.sw', { ...set, 'aria-label':title }));
  },
  button(row, title) {
    const isAsked = roomAsked === row.id;
    return h('button.btn', { class:isAsked ? 'bad' : '', disabled:row.disabled, onclick() {
      clearTimeout(roomAskedTimer);
      roomAsked = row.confirm && !isAsked ? row.id : null;
      if (!roomAsked) return saveRoom(row, null);
      roomAskedTimer = setTimeout(() => { roomAsked = null; drawRoom(); }, ARMED_MS);
      drawRoom();
      aloud(t('sofa.room_confirm'));
    } }, isAsked ? t('sofa.room_confirm') : title);
  },
  info:(row, title) => h('div.swr', null, h('div', null, h('b', null, title)), h('span', null, row.text)),
};
function roomRow(row) {
  const made = ROOM_ROWS[row.kind](row, t(row.label));
  Object.assign(made.dataset, { key:row.id, setting:row.id, kind:row.kind });
  // A button is a row of its own; two of a microphone stand side by side
  if (made.nodeName !== 'BUTTON') return made;
  return h('div', { data:{ key:row.id, setting:row.id }, class:/calibrate|off_tonight/.test(row.id) ? 'ev-half' : '' }, made);
}
function showRefusal(feature, code = 'failed') {
  const error = el(feature + 'Error');
  error.dataset.code = code;
  say(error, t(`sofa.${feature}_${code}`));
}
