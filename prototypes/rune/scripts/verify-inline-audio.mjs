// Synthetic media engines only: never opens a microphone, window or network.
import { readFile } from 'node:fs/promises'
import { Script, createContext } from 'node:vm'
import assert from 'node:assert/strict'

async function engine(file, configuration = null) {
  let html = await readFile(new URL(`../src/${file}`, import.meta.url), 'utf8')
  html = html.replace('/*CONFIGURATION*/null', JSON.stringify(configuration)).replace('/*INLINE*/false', 'true')
  const elements = new Map(), packets = [], intervals = []
  let now = 0, requests = 0, stopped = 0
  function element(id) {
    if (elements.has(id)) return elements.get(id)
    const handlers = new Map()
    const value = { id, hidden: false, textContent: '', value: id === 'speed' || id === 'volume' ? '1' : 0, style: {}, children: [], classList: { toggle() {} },
      setAttribute() {}, removeAttribute() {}, focus() {}, contains() { return false }, append(child) { this.children.push(child) },
      addEventListener(type, fn) { handlers.set(type, [...(handlers.get(type) || []), fn]) },
      emit(type) { this[`on${type}`]?.(); for (const fn of handlers.get(type) || []) fn() },
      currentTime: 0, duration: 12, readyState: 1, paused: true, volume: 1, playbackRate: 1,
      load() {}, async play() { this.paused = false; this.emit('play'); this.emit('playing') }, pause() { this.paused = true; this.emit('pause') },
    }
    elements.set(id, value); return value
  }
  class Recorder {
    static isTypeSupported() { return true }
    constructor() { this.state = 'inactive'; this.mimeType = 'audio/webm'; Recorder.current = this }
    start() { this.state = 'recording' }
    pause() { this.state = 'paused' }
    resume() { this.state = 'recording' }
    stop() { this.state = 'inactive'; this.ondataavailable?.({ data: new Blob(['synthetic recording']) }); this.onstop?.() }
  }
  const track = { stop() { stopped++ }, onended: null }
  const window = { ipc: { postMessage(value) { packets.push(JSON.parse(value)) } }, addEventListener() {} }
  const document = { getElementById: element, addEventListener() {}, body: { classList: { toggle() {} } }, documentElement: { classList: { toggle() {} }, style: { setProperty() {} } }, createElementNS() { return { style: {}, setAttribute() {} } } }
  const context = createContext({ window, document, navigator: { mediaDevices: { async getUserMedia() { requests++; return { getTracks: () => [track], getAudioTracks: () => [track] } } } },
    MediaRecorder: Recorder, AudioContext: class { constructor() { throw Error('Synthetic optional waveform unavailable') } },
    Blob, Uint8Array, Float32Array, URL: { createObjectURL: () => 'blob:synthetic', revokeObjectURL() {} },
    performance: { now: () => now }, setInterval(fn) { intervals.push(fn); return intervals.length }, clearInterval() {},
    atob: value => Buffer.from(value, 'base64').toString('binary'), location: {}, console,
  })
  new Script(html.match(/<script nonce="[^"]+">([\s\S]*?)<\/script>/)[1]).runInContext(context)
  return { window, packets, element, async flush() { for (let i = 0; i < 10; i++) await Promise.resolve() }, tick(ms) { now += ms; for (const fn of intervals) fn() }, requests: () => requests, stopped: () => stopped }
}

const playback = await engine('audio-player.html', { inline: true, light: false, waveform: null })
assert.equal(playback.packets.at(-1).state, 'ready')
assert.equal(playback.element('audio').paused, true)
playback.window.nativeAudio({ command: 'play' }); await playback.flush()
assert.equal(playback.packets.at(-1).state, 'playing')
playback.window.nativeAudio({ command: 'seek', seconds: 7 })
assert.equal(playback.element('audio').currentTime, 7)
playback.window.nativeAudio({ command: 'speed', value: 1.75 })
playback.window.nativeAudio({ command: 'volume', value: .4 })
assert.equal(playback.element('audio').playbackRate, 1.75)
assert.equal(playback.element('audio').volume, .4)
playback.window.nativeAudio({ command: 'pause' })
assert.equal(playback.packets.at(-1).state, 'paused')

const recording = await engine('audio-recorder.html')
assert.equal(recording.requests(), 0, 'Opening the engine never accesses the microphone')
recording.window.nativeRecorder({ command: 'start' }); await recording.flush()
assert.equal(recording.requests(), 1)
assert.equal(recording.packets.at(-1).state, 'recording')
recording.tick(5000)
recording.window.nativeRecorder({ command: 'togglepause' })
assert.equal(recording.packets.at(-1).state, 'paused')
assert.equal(recording.packets.at(-1).time, 5)
recording.tick(2000)
recording.window.nativeRecorder({ command: 'togglepause' })
assert.equal(recording.packets.at(-1).time, 5, 'Paused time is excluded')
recording.window.nativeRecorder({ command: 'finish' }); await recording.flush()
assert.ok(recording.stopped() > 0, 'Finishing releases the microphone before transferring bytes')
assert.equal(recording.packets.at(-1).action, 'finish')
assert.equal(recording.packets.find(packet => packet.action === 'begin').mime, 'audio/webm')
assert.ok(recording.packets.find(packet => packet.action === 'chunk').bytes.length > 0)
assert.ok(!recording.packets.some(packet => 'url' in packet || 'thread' in packet || 'send' in packet))
console.log('Synthetic playback/capture passed: explicit start, pause/resume, seek, speed, volume, release and byte-only finalization.')
