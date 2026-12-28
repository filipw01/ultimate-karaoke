// Collects 20 ms of the microphone and gives them, with the count of their first sample, to the sender. Runs on the
// browser's audio thread: no network, no clock but the count.
class Mic extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.frames = processorOptions.frames;
    this.block = new Float32Array(this.frames);
    this.filled = 0;
    this.port.onmessage = ({ data }) => { this.to = data; };
  }

  process([input]) {
    const samples = input[0];
    if (!this.to) return true;
    // currentFrame counts also what a busy browser left out, so a gap is a gap and shifts nothing. No input: silence.
    if (this.filled && this.first + this.filled !== currentFrame) this.filled = 0;
    for (let n = 0; n < (samples?.length ?? 128); n++) {
      if (this.filled === 0) this.first = currentFrame + n;
      this.block[this.filled++] = samples ? samples[n] : 0;
      if (this.filled === this.frames) {
        this.to.postMessage({ first: this.first, samples: this.block }, [this.block.buffer]);
        this.block = new Float32Array(this.frames);
        this.filled = 0;
      }
    }
    return true;
  }
}
registerProcessor('mic', Mic);
