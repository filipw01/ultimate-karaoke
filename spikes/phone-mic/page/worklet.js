// Collects 20 ms of the microphone and gives them, with the count of their first sample, to the sender. Runs on the
// browser's audio thread: no network, no clock but the count.
class Mic extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.frames = processorOptions.frames;
    this.block = new Float32Array(this.frames);
    this.filled = 0;
    this.zeros = 0;
    this.holes = 0;
    this.quiet = processorOptions.quiet;
    this.port.onmessage = ({ data }) => { this.to = data; };
  }

  process([input], [output]) {
    const samples = input[0];
    // Not quite silence, -120 dB: after 30 s of zeros Chrome takes the context off the sound card and runs it by a timer,
    // and the microphone's sound moves by 10 ms and more.
    if (!this.quiet) output[0].fill(1e-6);
    this.look(samples);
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

  // A microphone always hisses. Exact zeros in the middle: the browser ran out of it for a moment.
  look(samples) {
    for (let n = 0; n < (samples?.length ?? 0); n++) {
      if (samples[n] === 0) this.zeros++;
      else {
        if (this.zeros >= 64) this.port.postMessage({ holes: ++this.holes, frame: currentFrame });
        this.zeros = 0;
      }
    }
  }
}
registerProcessor('mic', Mic);
