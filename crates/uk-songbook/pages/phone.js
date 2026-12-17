// Both pages use the party PIN. Only background controls change the room's sound.
let changingBackground = false;
function showBackground(s) {
  if (changingBackground) return;
  document.getElementById('background').hidden = false;
  document.getElementById('backgroundEnabled').checked = s.backgroundEnabled;
  document.getElementById('backgroundTrack').textContent = s.backgroundTrack || '';
  document.getElementById('backgroundSkip').disabled = !s.backgroundTrack;
}

async function changeBackground(action) {
  if (changingBackground) return;
  changingBackground = true;
  const toggle = document.getElementById('backgroundEnabled');
  toggle.disabled = document.getElementById('backgroundSkip').disabled = true;
  try {
    const response = await fetch('/api/background', {
      method:'POST', headers:{'X-Pin':pin, 'Content-Type':'application/json'},
      body:JSON.stringify({action})
    });
    if (!response.ok) throw new Error();
  } catch {
    if (action !== 'skip') toggle.checked = !toggle.checked;
    toast(t('send_failed'), false);
  } finally {
    changingBackground = toggle.disabled = false;
    if (typeof refreshState === 'function') refreshState();
    else refresh();
  }
}

// ── Why the PIN did not open the page. 401: missing or wrong. 429: too many wrong ones came from this phone, so it counts
// down until it may try again. ──
let pinTimer = null;
function showPinError(response) {
  const error = document.getElementById('pinError');
  const join = document.getElementById('pinJoin');
  const until = Date.now() + (response.status === 429 ? 1000 * Number(response.headers.get('Retry-After')) : 0);
  const show = () => {
    const left = Math.ceil((until - Date.now()) / 1000);
    join.disabled = left > 0;
    if (left > 0) {
      const clock = Math.floor(left / 60) + ':' + String(left % 60).padStart(2, '0');
      error.textContent = t('pin_wait').replace('{0}', clock);
    } else {
      clearInterval(pinTimer);
      error.textContent = response.status === 401 && pin ? t('pin_wrong') : '';
    }
  };
  clearInterval(pinTimer);
  pinTimer = setInterval(show, 500);
  show();
}

// ── Listening on this phone. One sound at a time: a preview (the guest page's song dialog) or a whole song, also across
// this phone's other songbook tabs. ──
const otherTabs = window.BroadcastChannel ? new BroadcastChannel('usdj-sound') : null;
if (otherTabs) otherTabs.onmessage = stopSound;

function stopSound() {
  const dialog = document.getElementById('listenDialog');
  if (dialog && dialog.open) dialog.close();
  stopPhoneAudio();
  if (typeof stopPreview === 'function') stopPreview();
}

function claimSound() {
  stopSound();
  if (otherTabs) otherTabs.postMessage('play');
}

// The whole song: an ordinary file with a length (/api/audio), so it can be played from anywhere at once.
const playerId = Array.from(crypto.getRandomValues(new Uint8Array(8)), b => b.toString(16).padStart(2, '0')).join('');
const phoneAudio = document.getElementById('phoneAudio');
const phoneSeek = document.getElementById('phoneSeek');
let draggingSong = false;

function stopPhoneAudio() {
  phoneAudio.pause();
  phoneAudio.removeAttribute('src');
  phoneAudio.load();
  draggingSong = false;
  document.getElementById('phonePlayer').hidden = true;
  const listen = document.getElementById('listen');
  if (listen) listen.hidden = false;
}

function playOnPhone(id, title) {
  claimSound();
  const dialog = document.getElementById('listenDialog');
  if (dialog) {
    document.getElementById('listenTitle').textContent = title;
    dialog.showModal();
  }
  const listen = document.getElementById('listen');
  if (listen) listen.hidden = true;
  document.getElementById('phonePlayer').hidden = false;
  document.getElementById('phoneToggle').setAttribute('aria-label', t('audio_toggle'));
  phoneSeek.setAttribute('aria-label', t('audio_seek'));
  phoneSeek.value = 0;
  const url = '/api/audio?' + new URLSearchParams({id, pin, player:playerId});
  phoneAudio.src = url;
  showSongTime();
  phoneAudio.play().catch(error => { if (error.name !== 'AbortError') songFailed(url); });
}

async function songFailed(url) {
  // Stopped, or another song started meanwhile.
  const current = () => phoneAudio.getAttribute('src') === url;
  if (!current()) return;
  const why = await whyNoSound(url);
  if (!current()) return;
  stopSound();
  toast(t(why), false);
}

// An <audio> element does not say why it failed: ask for the answer's status only.
async function whyNoSound(url) {
  try { return (await fetch(url, {method:'HEAD'})).status === 503 ? 'audio_later' : 'audio_unavailable'; }
  catch { return 'audio_unavailable'; }
}

function showSongTime() {
  const total = Number.isFinite(phoneAudio.duration) ? phoneAudio.duration : 0;
  const clock = sec => Math.floor(sec / 60) + ':' + String(Math.floor(sec % 60)).padStart(2, '0');
  phoneSeek.disabled = !total;
  phoneSeek.max = total || 1;
  if (!draggingSong) phoneSeek.value = phoneAudio.currentTime;
  document.getElementById('phoneElapsed').textContent = clock(Number(phoneSeek.value));
  document.getElementById('phoneTotal').textContent = total ? clock(total) : '–:––';
  phoneSeek.setAttribute('aria-valuetext', clock(Number(phoneSeek.value)));
  const waiting = !phoneAudio.paused && phoneAudio.readyState < 3;
  const toggle = document.getElementById('phoneToggle');
  toggle.textContent = phoneAudio.paused ? '▶' : waiting ? '…' : '❚❚';
}

function togglePhoneAudio() {
  if (phoneAudio.paused) phoneAudio.play().catch(() => {}); else phoneAudio.pause();
}

// The thumb shows where the song will go on; it goes there when let go, so a drag is one request.
phoneSeek.addEventListener('input', () => { draggingSong = true; showSongTime(); });
phoneSeek.addEventListener('change', () => {
  draggingSong = false;
  phoneAudio.currentTime = Number(phoneSeek.value);
  showSongTime();
});
for (const type of ['timeupdate', 'durationchange', 'play', 'pause', 'playing', 'waiting', 'seeking', 'seeked', 'ended'])
  phoneAudio.addEventListener(type, showSongTime);
// Broken off while it played (before that, play() reports it).
phoneAudio.addEventListener('error', () => { if (phoneAudio.currentTime > 0) songFailed(phoneAudio.getAttribute('src')); });
