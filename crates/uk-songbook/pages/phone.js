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

function stopPhoneAudio() {
  const player = document.getElementById('phoneAudio');
  player.pause();
  player.removeAttribute('src');
  player.load();
  player.hidden = true;
  const listen = document.getElementById('listen');
  if (listen) listen.hidden = false;
}

function playOnPhone(id, title) {
  const dialog = document.getElementById('listenDialog');
  if (dialog) {
    document.getElementById('listenTitle').textContent = title;
    dialog.showModal();
  }
  const player = document.getElementById('phoneAudio');
  player.hidden = false;
  const listen = document.getElementById('listen');
  if (listen) listen.hidden = true;
  player.src = '/api/audio?' + new URLSearchParams({id, pin});
  player.play().catch(error => {
    if (error.name !== 'AbortError') {
      stopPhoneAudio();
      if (dialog) dialog.close();
      toast(t('audio_unavailable'), false);
    }
  });
}
