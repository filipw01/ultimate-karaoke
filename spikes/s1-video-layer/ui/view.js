const q = new URLSearchParams(location.search), label = q.get('label'), layer = q.get('layer');
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const $ = (s) => document.querySelector(s);
const video = $('#video'), fx = $('#fx'), btn = $('button'), tag = $('#label');
if (label === 'main') { document.body.className = 'main'; $('#hole').append(video); }

// ── the hole, told to the core ──────────────────────────────────────────────
let sent = '';
function tellRect() {
  const r = video.getBoundingClientRect(), v = [r.x, r.y, r.width, r.height].map(Math.round), s = v.join();
  if (s !== sent && v[2] > 1) { sent = s; invoke('rect', { label, rect: v }); }
}
new ResizeObserver(tellRect).observe(document.body);
new ResizeObserver(tellRect).observe(video);
tellRect();

// ── clicks ──────────────────────────────────────────────────────────────────
let clicks = 0, videoClicks = [];
btn.onclick = () => { btn.textContent = `Clicked ${++clicks}×`; };
fx.onclick = (e) => { videoClicks.push([Math.round(e.clientX), Math.round(e.clientY)]); };

// ── animated canvas over the video: two lanes of notes and a lyric line ─────
const deltas = []; let last = 0, measuring = false, drawMs = [];
const g = fx.getContext('2d');
// `--canvas game`: S5's game view (1920×1080) instead of the simple one, on the display windows.
const game = q.get('canvas') === 'game' && label !== 'main' ? new GameView(g, 'direct') : null;
let t0game = 0;
if (game) { fx.width = 1920; fx.height = 1080; game.warmUp(); btn.hidden = tag.hidden = true; }
function draw(t) {
  if (measuring && last) deltas.push(t - last);
  last = t;
  if (game) {
    const t0 = performance.now();
    game.draw((t - (t0game ||= t)) / 1000);
    if (measuring) drawMs.push(performance.now() - t0);
    requestAnimationFrame(draw);
    return;
  }
  const t0 = performance.now(), k = devicePixelRatio, w = fx.clientWidth, h = fx.clientHeight;
  if (fx.width !== Math.round(w * k) || fx.height !== Math.round(h * k)) { fx.width = Math.round(w * k); fx.height = Math.round(h * k); }
  g.setTransform(k, 0, 0, k, 0, 0); g.clearRect(0, 0, w, h);
  for (let lane = 0; lane < 2; lane++) {
    const top = h * (0.12 + lane * 0.34), lh = h * 0.26;
    g.strokeStyle = '#fff3'; g.lineWidth = 1; g.beginPath();
    for (let i = 0; i < 8; i++) { const y = top + lh * i / 7; g.moveTo(w * 0.05, y); g.lineTo(w * 0.95, y); } g.stroke();
    for (let i = 0; i < 24; i++) {
      const x = ((i * 0.09 - t / 4000) % 1.1 + 1.1) % 1.1 * w * 0.9 + w * 0.02, y = top + lh * ((i * 5) % 8) / 7;
      g.fillStyle = i % 3 ? '#4da3ff' : '#ffd24d'; g.beginPath(); g.roundRect(x, y - lh / 18, w * 0.05, lh / 9, lh / 18); g.fill();
    }
  }
  g.font = `700 ${h * 0.06}px system-ui`; g.textAlign = 'center'; g.lineWidth = h * 0.008; g.strokeStyle = '#000'; g.fillStyle = '#fff';
  g.strokeText('And I will sing this line', w / 2, h * 0.9); g.fillText('And I will sing this line', w / 2, h * 0.9);
  g.save(); g.beginPath(); g.rect(0, 0, w * ((t / 3000) % 1), h); g.clip(); g.fillStyle = '#ffd24d'; g.fillText('And I will sing this line', w / 2, h * 0.9); g.restore();
  if (measuring) drawMs.push(performance.now() - t0);
  requestAnimationFrame(draw);
}
requestAnimationFrame(draw);
setInterval(() => {
  const n = deltas.slice(-60), a = n.reduce((x, y) => x + y, 0) / (n.length || 1);
  tag.textContent = `${label} · ${layer} · canvas ${(1000 / a).toFixed(0)} fps · ${innerWidth}×${innerHeight} @${devicePixelRatio.toFixed(2)}`;
}, 500);

// ── fallback layer: the frames come into the page ───────────────────────────
const shown = [];
async function pageVideo() {
  const c = $('#vid'); c.hidden = false;
  const gl = c.getContext('webgl2', { alpha: false, antialias: false, desynchronized: true });
  const sh = (k, s) => { const o = gl.createShader(k); gl.shaderSource(o, '#version 300 es\nprecision mediump float;\n' + s); gl.compileShader(o); return o; };
  const p = gl.createProgram();
  gl.attachShader(p, sh(gl.VERTEX_SHADER, 'out vec2 uv; void main(){ vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1); uv = vec2(p.x, 1.0 - p.y); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }'));
  gl.attachShader(p, sh(gl.FRAGMENT_SHADER, 'in vec2 uv; out vec4 c; uniform sampler2D t; void main(){ c = vec4(texture(t, uv).bgr, 1.0); }'));
  gl.linkProgram(p); gl.useProgram(p);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.LINEAR);
  for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
  let seq = 0;
  for (;;) {
    try {
      const b = await (await fetch(`frame://localhost/${label}?after=${seq}`)).arrayBuffer();
      const d = new DataView(b), [s, w, h, stride] = [0, 4, 8, 12].map((o) => d.getUint32(o, true));
      seq = s;
      if (c.width !== w || c.height !== h) { c.width = w; c.height = h; gl.viewport(0, 0, w, h); }
      gl.pixelStorei(gl.UNPACK_ROW_LENGTH, stride / 4);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(b, 16));
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      if (measuring) shown.push(seq);
    } catch (e) { await new Promise((r) => setTimeout(r, 100)); }
  }
}
if (layer === 'page') pageVideo();

// ── measuring ───────────────────────────────────────────────────────────────
const pct = (v) => { if (!v.length) return null; v = [...v].sort((a, b) => a - b); const p = (f) => +v[Math.round((v.length - 1) * f)].toFixed(2);
  return { n: v.length, p50: p(.5), p95: p(.95), p99: p(.99), max: p(1), over_25ms: v.filter((x) => x > 25).length }; };
listen('s1-start', () => { deltas.length = 0; drawMs.length = 0; shown.length = 0; measuring = true; });
listen('s1-finish', () => { measuring = false;
  const sum = deltas.reduce((a, b) => a + b, 0);
  invoke('page_report', { label, report: { canvas_fps: +(1000 * deltas.length / sum).toFixed(1), canvas_frame_ms: pct(deltas), canvas_draw_ms: pct(drawMs), canvas_px: [fx.width, fx.height], dpr: devicePixelRatio,
    button_clicks: clicks, clicks_on_video: videoClicks, page_frames_drawn: shown.length } });
});
listen('s1-stats', (e) => { if (label === 'main') $('#stats').textContent = e.payload; });
