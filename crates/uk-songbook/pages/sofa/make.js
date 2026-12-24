// ── Making a song that is not here. ──
let source = null, jobId = inTab.get('sofa_job'), makingRequest = false;
// The last job that failed: its video is still known
let failedJob = null;
function makeButtons(isOff) {
  for (const id of ['makeFind', 'makeStart', 'makeStop', 'makeAgain']) el(id).disabled = isOff || id === 'makeStart' && !chosen.length;
}
/** In the phone's language; where only the engine knows, its own sentence. */
function whyNot({ reason, said }) {
  if (reason !== 'other') return t('sofa.make_why_' + reason);
  return said ? t('sofa.make_failed_because', said) : t('sofa.make_failed');
}
async function make(body, receive) {
  if (makingRequest) return;
  makingRequest = true;
  el('makeError').dataset.code = '';
  el('makeError').textContent = '';
  makeButtons(true);
  try {
    const answer = await call('/api/make', body), data = await answer.json();
    if (answer.ok) receive(data);
    else if (data.code === 'singers') {
      await singersRefused(data.message);
      el('makeError').textContent = el('whoError').textContent;
    } else {
      if (data.code === 'gone') rememberJob(null);
      showRefusal('make', data.code);
      if (data.failure) el('makeError').textContent = whyNot(data.failure);
    }
  } catch { el('makeError').textContent = t('sofa.offline'); }
  finally {
    makingRequest = false;
    makeButtons(false);
  }
}
/** What can be done now: with a video chosen it can be made, one being made can be stopped; for both somebody sings. */
function showMaking() {
  const isChosen = !jobId && !el('makeOptions').hidden;
  el('makeForm').hidden = Boolean(jobId);
  el('makeStop').hidden = !jobId;
  el('makeWho').hidden = !jobId && !isChosen;
  el('makeStart').hidden = el('makeHint').hidden = !isChosen;
}
function openMake() {
  showSheet('makeSheet');
  showMaking();
  if (jobId) return checkJob();
  el('makeQuery').value ||= el('search').value;
  pickSingers(state.soloDefaults);
}
function findVideo() {
  const query = el('makeQuery').value.trim();
  if (!query) return el('makeQuery').focus();
  el('videos').replaceChildren();
  el('makeOptions').hidden = true;
  el('makeProgress').replaceChildren();
  el('makeProgress').dataset.step = '';
  showFailure(null);
  showMaking();
  make({ action:'search', query }, results => {
    if (!results.length) return el('makeError').textContent = t('sofa.make_empty');
    const pick = (video, button) => {
      source = video.source;
      for (const other of el('videos').children) { other.classList.toggle('on', other === button); other.setAttribute('aria-pressed', other === button); }
      el('makeOptions').hidden = false;
      showMaking();
    };
    el('videos').replaceChildren(...results.map(video => h('button.chip', { onclick:event => pick(video, event.currentTarget) }, video.title, h('small', null, clock(video.durationSec)))));
    pick(results[0], el('videos').firstChild);
  });
}
function pasteWords(on) {
  el('makeWords').hidden = !on;
  el('wordsFrom').querySelectorAll('button').forEach((button, i) => { button.classList.toggle('on', Boolean(i) === on); button.setAttribute('aria-pressed', Boolean(i) === on); });
}
function startMaking() {
  const words = el('makeWords').hidden ? null : el('makeWords').value.trim();
  if (words === '') return el('makeWords').focus();
  make({ action:'start', client, source, words, singers:sentSingers() }, showJob);
}
/** Who sings the song being made, kept at once, after what is just asked. */
async function keepMakers(id, singers) {
  while (makingRequest) await new Promise(later => setTimeout(later, 100));
  await make({ action:'singers', id, singers }, job => {
    showJob(job);
    if (job.step === 'queued') toast(t('sofa.singers_in_queue'));
  });
}
function checkJob() { return make({ action:'status', id:jobId }, showJob); }
function stopMaking() { return make({ action:'stop', id:jobId }, showJob); }
function showFailure(job) {
  const failure = job?.failure;
  failedJob = failure?.retry ? job.id : null;
  el('makeWhy').dataset.reason = failure?.reason || '';
  say(el('makeWhy'), failure ? whyNot(failure) : '');
  el('makeAgain').hidden = !failedJob;
  el('againWords').hidden = !failedJob || !['no_words', 'lyrics_service'].includes(failure.reason);
  if (!failure) el('againWords').value = '';
}
function makeAgain() {
  const words = el('againWords').hidden ? '' : el('againWords').value.trim();
  // Looked up once more, the same words are not there either
  if (!words && el('makeWhy').dataset.reason === 'no_words') return el('againWords').focus();
  make({ action:'retry', id:failedJob, words:words || null }, showJob);
}
function rememberJob(id) {
  jobId = id;
  if (id) inTab.set('sofa_job', id); else inTab.drop('sofa_job');
  showMaking();
}
const STEPS = ['download', 'split', 'words', 'notes', 'check'];
function showJob(job) {
  const current = STEPS.indexOf(job.step), waits = job.step === 'waiting', progress = el('makeProgress');
  rememberJob(current < 0 && !waits ? null : job.id);
  showFailure(job);
  progress.dataset.step = job.step;
  if (!jobId) {
    renew(progress, h('b', null, job.title), !job.failure && ' · ' + t('sofa.make_' + job.step));
    el('makeOptions').hidden = true;
    el('videos').replaceChildren();
    el('makeWords').value = '';
    showMaking();
    if (!el('makeSheet').hidden && el('whoSheet').hidden) pickSingers(state.soloDefaults);
    return;
  }
  // What somebody is just choosing stays
  const isOther = picking?.job !== job.id || picking.from !== JSON.stringify(job.singers) && el('whoSheet').hidden;
  if (isOther && !sendingSingers && !el('makeSheet').hidden) {
    pickSingers(job.singers, { send:singers => keepMakers(job.id, singers) });
    picking.job = job.id;
  }
  if (waits) {
    const at = new Date(Date.now() + job.waitSec * 1000).toLocaleTimeString(language(), { hour:'2-digit', minute:'2-digit' });
    say(el('makeWhy'), t('sofa.make_waiting', at));
  }
  const stepIcon = i => i < current ? icon('check') : i === current ? icon('loader', 'spin') : h('span.i');
  renew(progress, h('b', null, job.title),
    !waits && STEPS.map((step, i) => h('div.mr', { data:{ key:step }, class:i > current ? 'off' : '' }, stepIcon(i), t('sofa.make_' + step))),
    !waits && job.remainingSec > 0 && h('div.m', { data:{ key:'eta' } }, t('sofa.make_eta', Math.ceil(job.remainingSec / 60))));
}

