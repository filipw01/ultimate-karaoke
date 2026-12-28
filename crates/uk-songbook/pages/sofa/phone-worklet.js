// Collects 20 ms of the microphone and gives them, with the count of their first sample, to the sender. Runs on the
// browser's audio thread: no network, no clock but the count. For browsers without MediaStreamTrackProcessor.
//
// Between the microphone and this thread the browser keeps a small store. When it runs dry the browser gives exact zeros,
// and from then on everything comes that much later, for good. A real microphone always hisses, so the zeros show it: what
// follows them is counted from where they began, which is when it was sung.
const LONGEST_HOLE = 0.05; // seconds; longer zeros are a phone that was silenced, not a store that ran dry
class Mic extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.frames = processorOptions.frames;
    this.block = new Float32Array(this.frames);
    this.filled = 0;
    this.zeros = 0;
    this.behind = 0;
    this.isFresh = true; // the zeros before the first sound are no hole
    this.port.onmessage = ({ data }) => {
      if (data.to) this.to = data.to;
      if (data.fresh) { this.behind = 0; this.isFresh = true; }
    };
  }

  process([input], [output]) {
    // Not quite silence, -120 dB: after 30 s of zeros Chrome takes the context off the speaker and runs it by a timer.
    output[0].fill(1e-6);
    const samples = input[0];
    if (!this.to) return true;
    for (let n = 0; n < (samples?.length ?? 128); n++) {
      const sample = samples ? samples[n] : 0;
      if (sample === 0) this.zeros++;
      else {
        if (this.zeros >= 64 && !this.isFresh && this.zeros <= LONGEST_HOLE * sampleRate) {
          this.behind += this.zeros;
          this.port.postMessage({ behindMs: this.behind / sampleRate * 1000 });
        }
        this.zeros = 0;
        this.isFresh = false;
      }
      // currentFrame counts also what a busy browser left out, so a gap is a gap and shifts nothing.
      const at = currentFrame + n - this.behind;
      if (this.filled && this.first + this.filled !== at) this.give();
      if (this.filled === 0) this.first = at;
      this.block[this.filled++] = sample;
      if (this.filled === this.frames) this.give();
    }
    return true;
  }

  give() {
    const samples = this.block.slice(0, this.filled);
    if (this.first >= 0) this.to.postMessage({ first: this.first, behindMs: this.behind / sampleRate * 1000, samples }, [samples.buffer]);
    this.filled = 0;
  }
}
registerProcessor('mic', Mic);
