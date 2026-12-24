// ── Making a song that is not here: a video, its words and who sings; then five steps, a wait for YouTube, or why it failed. ──
let jobId = inTab.get('sofa_job'), lastJob = null, makingRequest = false, makeTurn = 0;
// What the search found, for which words, and the one chosen; who sings, `null`: everybody, whoever comes
let videos = [], searchedFor = null, source = null, makers = null, makeFrom = 'homeView';
const STEPS = ['download', 'split', 'words', 'notes', 'check'];
PAGE_OPENS.makeView = () => {
  if (!jobId && !videos.length) el('makeQuery').value ||= el('search').value;
  showMake();
  if (jobId) checkJob();
};
function openMake() {
  makeFrom = SUBPAGES.includes(tab) ? 'homeView' : tab;
  openSub('makeView');
}
const failedNow = () => jobId && lastJob?.failure;
const minutesLeft = () => lastJob?.remainingSec > 0 ? Math.ceil(lastJob.remainingSec / 60) : 0;
/** Under "Make a new song" in Tonight. */
function makingNow() {
  if (!lastJob) return '';
  const { title, step } = lastJob;
  if (failedNow()) return t('sofa.make_row_failed', title);
  if (!jobId) return title + ' · ' + t('sofa.make_' + step);
  return step === 'waiting' ? t('sofa.make_row_waits', title) : minutesLeft() ? t('sofa.make_row_left', title, minutesLeft()) : t('sofa.make_row', title);
}
/** In the phone's language; where only the engine knows, its own sentence. */
function whyNot({ reason, said }) {
  if (reason !== 'other') return t('sofa.make_why_' + reason);
  return said ? t('sofa.make_failed_because', said) : t('sofa.make_failed');
}
async function make(body, receive) {
  if (makingRequest) return;
  makingRequest = true;
  makeTurn++;
  passToast();
  makeRefused();
  showMake();
  let isLost = false;
  try {
    const answer = await call('/api/make', body, () => say(el('makeError'), t('sofa.still_busy'))), data = await answer.json();
    makeRefused();
    if (answer.ok) receive(data);
    else if (data.code === 'singers') {
      await singersRefused(data.message);
      say(el('makeError'), el('whoError').textContent);
    } else {
      if (data.code === 'gone') forgetJob();
      makeRefused(data.code);
      if (data.failure) say(el('makeError'), whyNot(data.failure));
    }
  } catch { isLost = true; }
  finally {
    makingRequest = false;
    showMake();
  }
  if (!isLost) return;
  if (body.action !== 'search') await checkJob(true);
  noAnswer(text => say(el('makeError'), text), () => { makeRefused(); return body.action === 'stop' ? !jobId : body.action === 'retry' && !failedNow(); });
}
function makeRefused(code) {
  if (code) return showRefusal('make', code);
  el('makeError').dataset.code = '';
  say(el('makeError'), '');
}
/** Asked again and again: it takes no button away, and what was tapped meanwhile counts more. `isAsked`: also after it failed. */
async function checkJob(isAsked = false) {
  const turn = makeTurn;
  if (makingRequest || !jobId || failedNow() && !isAsked) return;
  try {
    const answer = await call('/api/make', { action:'status', id:jobId }), data = await answer.json();
    if (turn !== makeTurn) return;
    if (answer.ok) return showJob(data);
    if (data.code === 'gone') forgetJob();
    makeRefused(data.code);
    showMake();
  } catch { /* the line at the top says it */ }
}
function forgetJob() {
  jobId = lastJob = null;
  inTab.drop('sofa_job');
}
function showJob(job) {
  lastJob = job;
  if (STEPS.includes(job.step) || ['waiting', 'failed'].includes(job.step)) {
    jobId = job.id;
    inTab.set('sofa_job', jobId);
  } else {
    // In the queue, or stopped: the page is free for another one
    jobId = source = makers = searchedFor = null;
    inTab.drop('sofa_job');
    videos = [];
    el('makeQuery').value = el('makeWords').value = '';
  }
  showMake();
  showHome();
}
/** "Artist - Title", as most videos are called. */
function aboutVideo(name) {
  const [artist, ...rest] = name.split(/ [-–—] /);
  return rest.length ? { artist, title:rest.join(' - ') } : { artist:'', title:name };
}
const makersNow = () => (jobId ? lastJob?.singers : makers?.filter(one => one.mic || state.singers.some(({ name }) => name === one.name))) || state.soloDefaults;

function showMake() {
  if (el('makeView').hidden || !state) return;
  const failure = failedNow(), waits = jobId && lastJob?.step === 'waiting', isMaking = Boolean(jobId) && !failure;
  const query = el('makeQuery').value.trim(), isChosen = !jobId && source !== null;
  el('makeForm').hidden = Boolean(jobId);
  el('makeClear').hidden = !query;
  el('makeFind').hidden = videos.length > 0 && query === searchedFor;
  renew(el('makeFind'), makingRequest && icon('loader', 's spin'), t('sofa.make_find'));
  renew(el('videos'), videos.map(video => h('button.ev-vid', { data:{ key:video.source }, role:'radio', 'aria-checked':video.source === source,
    onclick() { source = video.source; showMake(); } }, cover(null, aboutVideo(video.title)), h('span.tx', null, h('b', null, video.title), small(clock(video.durationSec))), h('span.ck', null, icon('check')))));
  el('makeOptions').hidden = !isChosen;
  // It stays until other words are typed
  say(el('makeEmpty'), query && query === searchedFor && !videos.length ? t('sofa.make_empty') : '');

  el('makeProgress').dataset.step = lastJob?.step || '';
  renew(el('makeProgress'), lastJob && !jobId ? h('div.mus.pad', null, icon(lastJob.step === 'queued' ? 'check' : 'stop'), h('div.tx', null, h('b', null, lastJob.title), small(t('sofa.make_' + lastJob.step)))) : jobId && jobParts());
  const why = failure ? whyNot(failure) : waits ? t('sofa.make_waiting', clockAt(lastJob.waitSec)) : '';
  // Its first sentence says what is wrong, the rest what to do
  const [, what, then] = why.match(/^(.+?[.?])(?: (.+))?$/s) || [null, why, ''];
  el('makeWhy').dataset.reason = failure?.reason || '';
  el('makeWhy').hidden = !why;
  renew(el('makeWhy'), why && [icon(waits ? 'history' : 'alert'), h('div', null, h('b', null, what), then && [' ', h('span', null, then)])]);

  el('makeWho').parentNode.hidden = !isMaking && !isChosen;
  say(el('makeWhoIs'), whoLabel(makersNow()));
  el('makeWhoHint').hidden = !isMaking;
  el('makeHint').hidden = el('makeStart').hidden = !isChosen;
  el('makeStop').hidden = !isMaking;
  el('makeAgain').hidden = !failure?.retry;
  el('makeOther').hidden = !failure;
  el('makeOther').classList.toggle('go', Boolean(failure) && !failure.retry);
  el('againWords').hidden = !['no_words', 'lyrics_service'].includes(failure?.reason);
  for (const id of ['makeFind', 'makeStart', 'makeStop', 'makeAgain', 'makeOther']) el(id).disabled = makingRequest;
}
const clockAt = sec => new Date(Date.now() + sec * 1000).toLocaleTimeString(language(), { hour:'2-digit', minute:'2-digit' });
/** The song being made, or that could not be: what it is, and how far. */
function jobParts() {
  if (!lastJob) return h('div.pad', null, icon('loader', 'spin'));
  const about = aboutVideo(lastJob.title), at = STEPS.indexOf(lastJob.step);
  return [h('div.ev-job', { data:{ key:'job' } }, cover(null, about), h('div.tx', null, h('h2', null, about.title), small(about.artist))),
    at >= 0 && [h('div.ev-line', { data:{ key:'line' } }, h('i', { style:{ width:20 * at + 10 + '%' } })),
      h('p.m.pad', { data:{ key:'eta' } }, minutesLeft() ? counted('sofa.make_eta', minutesLeft()) : t('sofa.make_hint')),
      STEPS.map((step, i) => h('div.ev-stp', { data:{ key:step }, 'aria-checked':i < at, class:i > at ? 'off' : '' },
        i === at ? icon('loader', 'spin') : h('span.ck', null, icon('check')), t('sofa.make_' + step)))]];
}

function findVideo() {
  const query = el('makeQuery').value.trim();
  if (!query) return el('makeQuery').focus();
  el('makeQuery').blur();
  videos = [];
  source = searchedFor = lastJob = null;
  make({ action:'search', query }, results => {
    [videos, searchedFor, source] = [results, query, results[0]?.source ?? null];
  });
}
/** Other words: what was wrong with the last ones is over. */
function newQuery() {
  makeRefused();
  showMake();
}
function clearQuery() {
  el('makeQuery').value = '';
  newQuery();
  el('makeQuery').focus();
}
function pasteWords(on) {
  el('makeWords').hidden = !on;
  el('wordsFrom').querySelectorAll('button').forEach((button, i) => { button.classList.toggle('on', Boolean(i) === on); button.setAttribute('aria-pressed', Boolean(i) === on); });
}
/** Who sings it: until it is ordered this phone remembers the choice, then the TV has it at once. */
function openMakers() {
  const id = jobId;
  pickSingers(makersNow(), { send:async singers => {
    // It may be ordered while the list opens
    while (makingRequest) await new Promise(later => setTimeout(later, 100));
    if (id || jobId) return keepMakers(id || jobId, singers);
    makers = singers;
    showMake();
    return true;
  } });
  picking.isAlone = true;
  openWho();
}
async function keepMakers(id, singers) {
  let isKept = false;
  await make({ action:'singers', id, singers }, job => {
    showJob(job);
    isKept = job.step !== 'queued';
    if (!isKept) toast(t('sofa.singers_in_queue'));
  });
  return isKept;
}
function startMaking() {
  const words = el('makeWords').hidden ? null : el('makeWords').value.trim();
  if (words === '') return el('makeWords').focus();
  const singers = makersNow().map(({ name, mic }) => name ? { name } : { mic });
  el('againWords').value = '';
  make({ action:'start', client, source, words, singers }, job => { showJob(job); scrollTo(0, 0); });
}
function stopMaking() { return make({ action:'stop', id:jobId }, showJob); }
function makeAgain() {
  const words = el('againWords').hidden ? '' : el('againWords').value.trim();
  // Looked up once more, the same words are not there either
  if (!words && lastJob.failure.reason === 'no_words') return el('againWords').focus();
  make({ action:'retry', id:jobId, words:words || null }, showJob);
}
/** Back to what the search found. */
function makeOther() {
  forgetJob();
  showMake();
  if (!videos.length) el('makeQuery').focus();
}
