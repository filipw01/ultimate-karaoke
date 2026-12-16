/** The game view as the display windows would draw it: two lanes, sung fill, pitch trail, lyrics with a sweep. */

export type Syllable = { text: string; start: number; end: number; pitch: number; golden: boolean };
export type Line = { text: string; font: string; syllables: Syllable[] };

const W = 1920;
const H = 1080;
const LINE_SEC = 4;

/** Syllables separated by "|", as a chart would give them. */
const TEXTS: [string, string][] = [
  ["Pol", "Za|żół|cić |gę|ślą |jaźń |i |śpie|wać |do |ra|na"],
  ["ja", "沈|む|よ|う|に|溶|け|て|ゆ|く|よ|う|に"],
  ["hi", "तुम |ही |हो |अब |तुम |ही |हो |ज़िन्|दगी |क्षि|तिज |श्री"],
  ["th", "ฉัน|รัก|เธอ|ไม่|รู้|ทำ|ไม|น้ำ|ตา|ไหล|ที่|นี่"],
  ["en", "Twin|kle, |twin|kle, |lit|tle |star, |how |I |won|der |what |you |are"],
];
const FONT = `600 54px "Noto Sans", "Noto Sans CJK JP", "Noto Sans Devanagari", "Noto Sans Thai", sans-serif`;

export function makeLines(): Line[] {
  return TEXTS.map(([, text], l) => {
    const parts = text.split("|");
    const step = LINE_SEC / (parts.length + 1);
    return {
      text: parts.join(""),
      font: FONT,
      syllables: parts.map((part, i) => ({
        text: part, start: (i + 0.5) * step, end: (i + 1.35) * step, pitch: 4 + ((i * 5 + l * 3) % 12), golden: i % 7 === 3,
      })),
    };
  });
}

export type Mode = "direct" | "cached";

export class GameView {
  private lines = makeLines();
  private edges = new Map<string, number[]>();
  private layers = new Map<string, OffscreenCanvas>();

  constructor(private ctx: CanvasRenderingContext2D, private mode: Mode) {}

  /** Draws every line once, unseen, and returns what each first use cost in ms: that is when fonts are loaded. */
  warmUp(): number[] {
    return this.lines.map((line) => {
      const t0 = performance.now();
      this.text(line, 60, 500, "#fff");
      this.ctx.getImageData(0, 0, 1, 1);
      this.ctx.clearRect(0, 0, W, H);
      return performance.now() - t0;
    });
  }

  /** Where each syllable ends, in pixels from the start of the line. Shaped with everything before it. */
  private syllableEdges(line: Line): number[] {
    let edges = this.edges.get(line.text);
    if (!edges) {
      this.ctx.font = line.font;
      let prefix = "";
      edges = [0, ...line.syllables.map((s) => this.ctx.measureText((prefix += s.text)).width)];
      this.edges.set(line.text, edges);
    }
    return edges;
  }

  private text(line: Line, x: number, y: number, fill: string) {
    const { ctx } = this;
    if (this.mode === "direct") {
      ctx.font = line.font;
      ctx.textBaseline = "alphabetic";
      ctx.lineJoin = "round";
      ctx.lineWidth = 8;
      ctx.strokeStyle = "rgba(0,0,0,.75)";
      ctx.strokeText(line.text, x, y);
      ctx.fillStyle = fill;
      ctx.fillText(line.text, x, y);
      return;
    }
    const key = fill + line.text;
    let layer = this.layers.get(key);
    if (!layer) {
      const edges = this.syllableEdges(line);
      layer = new OffscreenCanvas(Math.ceil(edges[edges.length - 1]!) + 40, 120);
      const c = layer.getContext("2d")!;
      c.font = line.font;
      c.lineJoin = "round";
      c.lineWidth = 8;
      c.strokeStyle = "rgba(0,0,0,.75)";
      c.strokeText(line.text, 20, 80);
      c.fillStyle = fill;
      c.fillText(line.text, 20, 80);
      this.layers.set(key, layer);
    }
    ctx.drawImage(layer, x - 20, y - 80);
  }

  private lyrics(line: Line, t: number, y: number, color: string, dim: boolean) {
    const { ctx } = this;
    const edges = this.syllableEdges(line);
    const width = edges[edges.length - 1]!;
    const x = Math.round((W - width) / 2);
    this.text(line, x, y, dim ? "rgba(255,255,255,.55)" : "#ffffff");
    if (dim) return;
    let sweep = 0;
    line.syllables.forEach((s, i) => {
      if (t >= s.end) sweep = edges[i + 1]!;
      else if (t > s.start) sweep = edges[i]! + ((edges[i + 1]! - edges[i]!) * (t - s.start)) / (s.end - s.start);
    });
    if (sweep <= 0) return;
    ctx.save();
    ctx.beginPath();
    ctx.rect(x - 10, y - 80, sweep + 10, 120);
    ctx.clip();
    this.text(line, x, y, color);
    ctx.restore();
  }

  private lane(line: Line, t: number, y: number, color: string, sung: string) {
    const { ctx } = this;
    const px = (sec: number) => 120 + (sec / LINE_SEC) * (W - 240);
    const py = (pitch: number) => y + 250 - pitch * 13;
    ctx.fillStyle = "rgba(10,14,22,.55)";
    ctx.beginPath();
    ctx.roundRect(80, y, W - 160, 290, 18);
    ctx.fill();
    ctx.strokeStyle = "rgba(255,255,255,.12)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let p = 2; p < 19; p += 2) { ctx.moveTo(100, py(p)); ctx.lineTo(W - 100, py(p)); }
    ctx.stroke();
    for (const s of line.syllables) {
      const x = px(s.start);
      const w = px(s.end) - x - 4;
      ctx.beginPath();
      ctx.roundRect(x, py(s.pitch) - 11, w, 22, 11);
      ctx.fillStyle = s.golden ? "rgba(255,205,70,.45)" : "rgba(255,255,255,.28)";
      ctx.fill();
      ctx.strokeStyle = s.golden ? "#ffcd46" : "rgba(255,255,255,.6)";
      ctx.lineWidth = 2;
      ctx.stroke();
      const part = Math.min(1, (t - s.start) / (s.end - s.start));
      if (part > 0) {
        const g = ctx.createLinearGradient(0, py(s.pitch) - 11, 0, py(s.pitch) + 11);
        g.addColorStop(0, sung);
        g.addColorStop(1, color);
        ctx.fillStyle = g;
        ctx.beginPath();
        ctx.roundRect(x, py(s.pitch) - 11, Math.max(22, w * part), 22, 11);
        ctx.fill();
      }
    }
    // The singer's pitch, one point per 60th of a second
    ctx.strokeStyle = sung;
    ctx.lineWidth = 4;
    ctx.lineJoin = "round";
    ctx.beginPath();
    for (let i = 0; i / 60 < t; i++) {
      const at = i / 60;
      const note = line.syllables.find((s) => at >= s.start && at < s.end);
      const p = (note?.pitch ?? 8) + Math.sin(at * 31) * 0.5;
      if (note) ctx.lineTo(px(at), py(p));
      else ctx.moveTo(px(at), py(p));
    }
    ctx.stroke();
    ctx.fillStyle = "#fff";
    ctx.fillRect(px(t) - 1, y + 8, 2, 274);
  }

  draw(t: number) {
    const { ctx, lines } = this;
    ctx.clearRect(0, 0, W, H);
    const n = Math.floor(t / LINE_SEC);
    const at = t % LINE_SEC;
    const one = lines[n % lines.length]!;
    const two = lines[(n + 2) % lines.length]!;
    this.lane(one, at, 60, "#1e88ff", "#8ac4ff");
    this.lane(two, at, 620, "#ff3d7f", "#ffa3c4");
    this.lyrics(one, at, 430, "#5fb0ff", false);
    this.lyrics(lines[(n + 1) % lines.length]!, at, 520, "#5fb0ff", true);
    this.lyrics(two, at, 990, "#ff7fab", false);
    ctx.font = `700 40px "Noto Sans", sans-serif`;
    ctx.fillStyle = "#fff";
    ctx.fillText(String(Math.floor(t * 97)).padStart(5, "0"), 1660, 50);
    ctx.fillText(String(Math.floor(t * 83)).padStart(5, "0"), 1660, 610);
    ctx.fillStyle = "rgba(255,255,255,.3)";
    ctx.fillRect(0, H - 8, W, 8);
    ctx.fillStyle = "#5fb0ff";
    ctx.fillRect(0, H - 8, (W * (t % 200)) / 200, 8);
  }
}
