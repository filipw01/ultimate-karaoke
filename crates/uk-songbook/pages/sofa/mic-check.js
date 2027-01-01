// The same panel is bundled in the desktop and in the phone's single page.
// The server holds the measurement. Gain previews only rescale the pre-gain peaks.
globalThis.mountMicCheck = function (root, initial, ask, t, exit) {
  const panel = document.createElement('section');
  panel.className = 'mic-guide';
  root.replaceChildren(panel);
  const el = (tag, cls, ...children) => {
    const node = document.createElement(tag);
    node.className = cls;
    node.append(...children);
    return node;
  };
  const button = (text, click, cls = '') => {
    const b = el('button', cls, text);
    b.type = 'button';
    b.onclick = click;
    return b;
  };
  let draft, selected, db, delay, step = 0, closed = false, measuring = false, stopping = false, saving = false;
  let timer, paint;
  const labels = [t('sofa.check_level'), t('sofa.check_timing'), t('sofa.check_review')];
  const note = el('p', 'mg-error');
  note.setAttribute('role', 'alert');
  function stopPolling() {
    clearTimeout(timer);
    paint = null;
  }
  async function release() {
    stopPolling();
    const old = draft;
    draft = null;
    if (old) await ask({ action:'cancel', token:old.token }).catch(() => {});
  }
  function dispose() {
    closed = true;
    void release();
  }
  function close() {
    if (saving) return;
    dispose();
    exit();
  }
  panel.onkeydown = event => {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  };
  function frame(title, description, body, buttons) {
    const steps = el('div', 'mg-steps');
    labels.forEach((text, i) => {
      const done = i < step && (i !== 1 || delay != null);
      const item = el('span', i === step ? 'current' : done ? 'done' : '', el('b', '', done ? '✓' : String(i + 1)), text);
      if (i === step) item.setAttribute('aria-current', 'step');
      steps.append(item);
    });
    const x = button('×', close, 'mg-close');
    x.setAttribute('aria-label', t('sofa.close'));
    steps.append(x);
    const heading = el('h3', '', title);
    heading.tabIndex = -1;
    note.textContent = '';
    panel.replaceChildren(steps, heading, el('p', '', description), ...body, note, el('div', 'mg-actions', ...buttons));
    heading.focus({ preventScroll:true });
    panel.scrollIntoView({ block:'nearest' });
  }
  function unavailable(reason) {
    void release();
    const message = reason === 'busy' ? t('sofa.check_busy') : reason === 'changed' ? t('sofa.room_changed') : t('sofa.check_missing');
    frame(t('sofa.check_start'), message, [], [button(t('sofa.cancel'), close), button(t('sofa.check_retry'), () => begin(initial), 'main')]);
  }
  async function poll(current) {
    try {
      const sample = await ask({ action:'sample', token:current.token });
      if (current !== draft) return;
      if (paint) paint(sample);
      timer = setTimeout(() => poll(current), step === 0 ? 85 : measuring ? 260 : 1200);
    } catch (reason) {
      if (draft === current && !saving) unavailable(reason);
    }
  }
  async function begin(id) {
    step = 0;
    panel.replaceChildren(el('p', '', t('sofa.check_connecting')));
    await release();
    if (closed) return;
    try {
      const data = await ask({ action:'begin', id });
      if (closed) return void ask({ action:'cancel', token:data.token }).catch(() => {});
      draft = data;
      selected = data.mics.find(m => m.id === data.id);
      db = data.db;
      level();
      void poll(data);
    } catch (reason) {
      if (!closed) unavailable(reason);
    }
  }
  function identity() {
    const dot = el('i', 'mg-dot ' + selected.mark);
    const colors = {blue:'#4da3ff', red:'#ff4d5e', yellow:'#ffd23f', green:'#3ddc97', violet:'#ae83ff', orange:'#ff954d', white:'#fff', pink:'#ff93ca', purple:'#c675ed', teal:'#4ad6d4'};
    dot.style.setProperty('--mic', colors[selected.color] || '#fff');
    const select = el('select', '');
    select.setAttribute('aria-label', t('sofa.mics'));
    for (const item of draft.mics) select.add(new Option(item.name, String(item.id), false, selected.id === item.id));
    select.disabled = measuring || draft.mics.length === 1;
    select.onchange = () => void begin(Number(select.value));
    return el('div', 'mg-pair', dot, select);
  }
  const decibels = value => (value > 0 ? '+' : '') + value.toFixed(1) + ' dB';
  const channel = () => selected.device == null ? t('sofa.check_phone') : selected.device + ' · ' + ({left:t('sofa.room_side_left'), right:t('sofa.room_side_right'), mono:t('sofa.room_side_mono')})[selected.side];
  function level() {
    step = 0;
    delay = null;
    let lastPeak, clipped, good;
    const status = el('strong', 'mg-verdict');
    status.setAttribute('role', 'status');
    const bars = Array.from({length:32}, () => el('i', ''));
    const meter = el('div', 'mg-meter', ...bars);
    meter.setAttribute('aria-hidden', 'true');
    const scale = el('div', 'mg-scale', t('sofa.check_quiet'), el('b', '', t('sofa.check_target')), el('span', '', t('sofa.check_clip')));
    const box = el('div', 'mg-box', el('div', 'mg-row', identity(), status), el('small', '', channel()), meter, scale);
    const help = el('p', '');
    const next = button(t('sofa.check_next') + ' →', timing, 'main');
    const retry = button(t('sofa.check_retry'), reset);
    const slider = el('input', '');
    const value = el('strong', '');
    const minus = button('−', () => adjust(db - 0.5));
    const plus = button('+', () => adjust(db + 0.5));
    Object.assign(slider, {type:'range', min:'-40', max:'20', step:'0.5'});
    slider.setAttribute('aria-label', t('sofa.room_gain'));
    minus.setAttribute('aria-label', t('sofa.room_less'));
    plus.setAttribute('aria-label', t('sofa.room_more'));
    slider.oninput = () => adjust(Number(slider.value));
    const controls = el('div', 'mg-slider', el('b', '', t('sofa.room_gain')), minus, slider, plus, value);
    function adjust(n) {
      db = Math.max(-40, Math.min(20, n));
      slider.value = String(db);
      value.textContent = decibels(db);
      slider.setAttribute('aria-valuetext', value.textContent);
      minus.disabled = db <= -40;
      plus.disabled = db >= 20;
      reset();
    }
    function reset() {
      clipped = good = false;
      lastPeak = 0;
      paint({peak:0});
    }
    paint = ({peak}) => {
      const amplified = peak * Math.pow(10, db / 20);
      // A peak reaching full scale before gain cannot be fixed by turning down software gain.
      const overload = peak >= 0.9999 || amplified >= 1;
      if (overload) clipped = true;
      if (amplified >= 0.125 && amplified < 0.8) good = true;
      lastPeak = Math.max(lastPeak, amplified);
      // Match the green segments to the target, with headroom before full scale.
      const count = overload ? 32 : amplified >= 0.8 ? 29 :
        Math.max(0, Math.ceil(27 + 11 * Math.log(amplified / 0.8) / Math.log(6.4)));
      bars.forEach((bar, i) => { bar.className = i >= count ? '' : i < 16 ? 'low' : i < 27 ? 'target' : i < 29 ? 'high' : 'clip'; });
      const high = lastPeak >= 0.8;
      const ready = good && !high && !clipped;
      next.disabled = !ready;
      retry.hidden = !(high || clipped);
      const message = clipped ? t('sofa.check_clip') : high ? t('sofa.check_loud') : ready ? '✓ ' + t('sofa.check_good') :
        lastPeak > 0.002 ? t('sofa.check_quiet') : t('sofa.check_listening');
      if (status.textContent !== message) {
        status.textContent = message;
        status.className = 'mg-verdict ' + (clipped ? 'bad' : ready ? 'ok' : '');
        help.textContent = clipped || high ? t('sofa.check_lower') : ready ? t('sofa.check_keep') : t('sofa.check_raise');
      }
    };
    adjust(db);
    frame(t('sofa.check_sing'), t('sofa.check_hold'), [box, controls, help], [button(t('sofa.cancel'), close), retry, next]);
  }
  function timing() {
    step = 1;
    delay = null;
    const marks = Array.from({length:5}, () => el('span', '', ...[1,2,3,4,3,2,1].map(n => {
      const line = el('i', '');
      line.style.height = (n * n * 0.16 + 0.2) + 'em';
      return line;
    })));
    function symbol(path) {
      const svg = document.createElementNS(document.querySelector('svg').namespaceURI, 'svg');
      const outline = document.createElementNS(svg.namespaceURI, 'path');
      svg.setAttribute('viewBox', '0 0 76 76');
      outline.setAttribute('d', path);
      svg.append(outline);
      return svg;
    }
    const speaker = symbol('M8 28h13L40 12v52L21 48H8zM50 25q12 13 0 26M59 16q21 22 0 44');
    const pickup = symbol('M26 18a12 12 0 0 1 24 0v18a12 12 0 0 1-24 0zM16 33v4a22 22 0 0 0 44 0v-4M38 59v11M26 70h24M27 21h7M27 29h7M42 21h7M42 29h7');
    const signal = el('div', 'mg-signal', speaker, ...marks, pickup);
    signal.setAttribute('aria-hidden', 'true');
    const toneStatus = el('strong', 'mg-tone', t('sofa.check_ready'));
    toneStatus.setAttribute('role', 'status');
    const box = el('div', 'mg-box', el('div', 'mg-row', identity(), el('span', '', draft.output)), signal, toneStatus);
    paint = ({trials}) => {
      if (!measuring) return;
      const text = t('sofa.check_heard', trials);
      if (toneStatus.textContent !== text) toneStatus.textContent = text;
      marks.forEach((mark, i) => mark.classList.toggle('heard', i < trials));
    };
    const stop = button(t('sofa.check_stop'), async () => {
      stopping = stop.disabled = true;
      try { await ask({action:'stop', token:draft.token}); }
      catch { note.textContent = t('sofa.room_failed'); }
    });
    const actions = measuring ? [stop] : [button(t('sofa.back'), level), button(t('sofa.check_skip'), review), button(t('sofa.check_play') + ' →', measure, 'main')];
    frame(measuring ? t('sofa.check_running') : t('sofa.check_next'), t('sofa.check_five'), [box, el('p', '', measuring ? t('sofa.check_still') : t('sofa.check_volume'))], actions);
    if (measuring) paint({trials:0});
  }
  async function measure() {
    const current = draft;
    measuring = true;
    stopping = false;
    timing();
    try {
      const result = await ask({action:'measure', token:current.token, db});
      if (current !== draft) return;
      if (stopping) return;
      delay = result.delay_ms;
      review();
    } catch {
      if (current !== draft || stopping) return;
      measuring = false;
      timing();
      if (!stopping) note.textContent = t('sofa.check_unheard');
    } finally {
      measuring = false;
      if (current === draft && stopping) timing();
    }
  }
  function review() {
    step = 2;
    paint = null;
    const line = (label, text, warn = false) => el('div', 'mg-result', el('b', warn ? 'warn' : '', warn ? '!' : '✓'), label, el('strong', '', text));
    const estimated = delay == null && !draft.calibrated;
    const ms = Math.round(delay ?? draft.delay_ms);
    const timingText = estimated ? t('sofa.check_estimate', ms) : delay == null ? t('sofa.check_previous', ms) : t('sofa.check_measured', ms);
    const box = el('div', 'mg-box', line(t('sofa.room_gain'), decibels(db)), line(t('sofa.check_clip'), t('sofa.check_none')), line(t('sofa.check_delay'), timingText, estimated));
    const actions = [button(t('sofa.back'), timing)];
    if (draft.mics.length > 1) actions.push(button(t('sofa.check_more'), () => save(true)));
    actions.push(button(t('sofa.check_save'), () => save(false), 'main'));
    frame(t('sofa.check_summary', selected.name), channel() + ' · ' + draft.output, [box, el('p', '', delay == null ? t('sofa.check_unchanged') : t('sofa.check_pair'))], actions);
  }
  async function save(next) {
    const current = draft;
    saving = true;
    panel.querySelectorAll('button').forEach(b => b.disabled = true);
    try {
      await ask({action:'save', token:current.token, db, measured:delay != null});
      if (closed) return;
      stopPolling();
      draft = null;
      const list = current.mics;
      if (next) void begin(list[(list.indexOf(selected) + 1) % list.length].id);
      else exit();
    } catch (reason) {
      if (!closed && reason === 'failed') {
        review();
        note.textContent = t('sofa.room_failed');
      } else if (!closed) unavailable(reason);
    } finally { saving = false; }
  }
  void begin(initial);
  return dispose;
};
