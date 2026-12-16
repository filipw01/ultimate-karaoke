// No audio API here. The core says "from this moment on the song is at this position and moves at this speed"; the page
// turns that into a position for each frame, draws it, and reports what it drew.
const { invoke, Channel } = window.__TAURI__.core
const canvas = document.getElementById('c'), line = document.getElementById('line'), g = canvas.getContext('2d')

/** Microseconds: core time = performance.now() * 1000 + offset. Measured once, from the quickest of 20 round trips. */
let offset = 0
const pings = []
async function ping() {
  const before = performance.now(), core = await invoke('ping'), after = performance.now()
  pings.push([before, after, core])
  return { trip: after - before, offset: core - ((before + after) / 2) * 1000 }
}

/** The last message and the one before: a message may speak of a moment that is still to come. */
let now = null, last = null
function heard(m) {
  if (now && m.jump !== now.jump) last = now
  now = m
}
function positionAt(core) {
  const m = last && core < now.at_us ? last : now
  const p = m.position_sec + (core - m.at_us) / 1e6 * m.speed
  const length = m.loop_end_sec - m.loop_start_sec
  return length > 0 && p >= m.loop_end_sec ? m.loop_start_sec + (p - m.loop_end_sec) % length : p
}

let notes = []
const PX_PER_SEC = 140
function draw(position) {
  const dpr = devicePixelRatio, w = canvas.clientWidth, h = canvas.clientHeight
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr)
    canvas.height = Math.round(h * dpr)
  }
  g.setTransform(dpr, 0, 0, dpr, 0, 0)
  g.fillStyle = '#14161c'
  g.fillRect(0, 0, w, h)
  // The playhead walks across the window, then the page turns.
  const span = w / PX_PER_SEC, from = Math.floor(position / span) * span
  g.fillStyle = '#2a2e3a'
  for (let s = Math.ceil(from); s < from + span; s++) g.fillRect((s - from) * PX_PER_SEC, 0, 1, h)
  for (const [start, end, pitch] of notes) {
    if (end < from || start > from + span) continue
    g.fillStyle = position >= start && position < end ? '#ffcc55' : '#4f7cff'
    g.fillRect((start - from) * PX_PER_SEC, h / 2 - pitch * 5, Math.max(2, (end - start) * PX_PER_SEC - 1), 8)
  }
  g.fillStyle = '#ff5566'
  g.fillRect((position - from) * PX_PER_SEC - 1, 0, 2, h)
}

let frames = [], shown = 0
function frame(raf) {
  requestAnimationFrame(frame)
  if (!now) return
  const t = performance.now(), position = positionAt(t * 1000 + offset)
  draw(position)
  frames.push([t, raf, position])
  if (t - shown > 250) {
    shown = t
    line.textContent = `${position.toFixed(2)} s   ×${now.speed}`
  }
}

async function main() {
  notes = await invoke('notes')
  let best = { trip: Infinity }
  for (let i = 0; i < 20; i++) {
    const p = await ping()
    if (p.trip < best.trip) best = p
  }
  offset = best.offset
  const channel = new Channel()
  channel.onmessage = heard
  await invoke('follow', { channel })
  requestAnimationFrame(frame)
  // Frames go back once a second; a few more pings so the check knows the clocks better than the page does.
  setInterval(async () => {
    const batch = frames
    frames = []
    await invoke('report', { frames: batch })
    for (let i = 0; i < 3; i++) await ping()
    await invoke('report_pings', { pings: pings.splice(0), offset })
  }, 1000)
}
main().catch(e => {
  line.textContent = String(e)
  invoke('failed', { message: String(e) })
})
