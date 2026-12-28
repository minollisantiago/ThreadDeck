// AudioWorklet process blocks are not aligned to Kimaki's 960-sample frames.
class CallAudio extends AudioWorkletProcessor {
  constructor() {
    super()
    this.input = new Int16Array(960)
    this.index = 0
    this.queue = []
    this.playing = false
    this.offset = 0
    this.port.onmessage = ({ data }) => {
      if (typeof data === 'boolean') {
        this.muted = data
        this.index = 0
        return
      }
      if (this.queue.length >= 8) { this.queue.shift(); this.offset = 0 }
      this.queue.push(new Int16Array(data))
    }
  }
  process(inputs, outputs) {
    const mic = inputs[0][0], speaker = outputs[0][0]
    for (let i = 0; i < speaker.length; i++) {
      if (!this.muted && mic) {
        this.input[this.index++] = Math.max(-1, Math.min(1, mic[i])) * 32767
        if (this.index === 960) { this.port.postMessage(this.input.buffer); this.index = 0 }
      }
      // A short prebuffer absorbs scheduling jitter across Windows and WSL.
      if (!this.playing && this.queue.length >= 2) this.playing = true
      const frame = this.playing && this.queue[0]
      if (frame) {
        speaker[i] = frame[this.offset++] / 32768
        if (this.offset === frame.length) { this.queue.shift(); this.offset = 0 }
      } else this.playing = false
    }
    return true
  }
}
registerProcessor('call-audio', CallAudio)
