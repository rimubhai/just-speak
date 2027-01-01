// Collects the microphone's sound into pieces of about a tenth of a second.
registerProcessor("mic", class extends AudioWorkletProcessor {
  piece = new Float32Array(Math.ceil(sampleRate / 10 / 128) * 128);
  at = 0;
  process([input]) {
    if (!input[0]) return true;
    this.piece.set(input[0], this.at);
    this.at += input[0].length;
    if (this.at >= this.piece.length) {
      const full = this.piece;
      this.piece = new Float32Array(full.length);
      this.at = 0;
      this.port.postMessage(full, [full.buffer]);
    }
    return true;
  }
});
