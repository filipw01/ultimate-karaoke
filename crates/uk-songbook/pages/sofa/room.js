// ── Settings: the TV's own pages, row by row. ──
PAGE_OPENS.roomView = readRoom;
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

