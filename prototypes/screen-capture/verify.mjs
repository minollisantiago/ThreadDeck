// WSL proof: only the generated test-pattern window, never a user's microphone.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { createInterface } from 'node:readline'

const root = import.meta.dirname
const ps = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
const text = (cmd, ...args) => execFileSync(cmd, args, { encoding: 'utf8' }).trim()
const win = (file) => text('wslpath', '-w', file)
const local = text('wslpath', '-u', text(ps, '-NoProfile', '-Command', '$env:LOCALAPPDATA'))
const ffmpeg = process.env.FFMPEG_BIN || join(root, '../../node_modules/ffmpeg-static/ffmpeg')
const frame = 640 * 360 * 4
const rate = 16000
const pauses = [
  [1000, 2000],
  [3500, 4500],
]
const segment = (t) => pauses.filter(([, end]) => end <= t).length
const paused = (t) => pauses.some(([start, end]) => start <= t && t < end)
const electron = process.argv.includes('--electron')

async function capture() {
  const nonce = randomUUID().replaceAll('-', '')
  const dir = mkdtempSync(join(local, 'Temp/td-proof-'))
  function copy(src) {
    const dest = join(dir, basename(src))
    copyFileSync(src, dest)
    return dest
  }
  try {
    const exe = copy(join(root, 'target/x86_64-pc-windows-gnu/debug/threaddeck-capture-proof.exe'))
    copy(join(local, 'ThreadDeckRunePrototype/libunwind.dll'))
    const fixture = spawn(
      ps,
      ['-NoProfile', '-NonInteractive', '-File', win(copy(join(root, 'fixture.ps1'))), nonce],
      { timeout: 20000 },
    )
    const lines = createInterface({ input: fixture.stdout })
    try {
      const { value: pid } = await lines[Symbol.asyncIterator]().next()
      assert.match(pid, /^\d+$/)
      if (!electron) return execFileSync(exe, [pid, nonce], { timeout: 15000, maxBuffer: 256 * 1024 ** 2 })
      const host = process.env.ELECTRON_BIN || join(local, 'ThreadDeck/electron-44.9.1-x64/electron.exe')
      execFileSync(host, [win(copy(join(root, 'electron.cjs'))), pid, nonce], { timeout: 20000 })
      return readFileSync(join(dir, 'frames.bin'))
    } finally {
      lines.close()
      fixture.kill()
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

function timeline(raw) {
  assert.equal(raw.length % (frame + 8), 0, 'truncated frame')
  const views = new Map(),
    patterns = new Set()
  for (let pos = 0; pos < raw.length; pos += frame + 8) {
    const t = Number(raw.readBigInt64LE(pos))
    assert(!paused(t), `paused frame at ${t} ms`)
    const pixels = raw.subarray(pos + 8, pos + 8 + frame)
    views.set(t, pixels)
    const hash = createHash('sha256')
    for (let y = 100; y < 260; y++) hash.update(pixels.subarray((640 * y + 120) * 4, (640 * y + 520) * 4))
    patterns.add(hash.digest('hex'))
    if (electron)
      for (let y = 0; y < 100; y++) {
        for (let i = y * 2560; i < y * 2560 + 1200; i += 4) {
          if (pixels[i] > 220 && pixels[i + 1] < 30 && pixels[i + 2] > 220) throw Error('overlay leaked')
        }
      }
  }
  const times = [...views.keys()]
  assert(times.length >= 30 && Math.max(...times) >= 5650, 'short capture')
  assert(patterns.size >= 12, 'missing moving pattern')
  const frames = [],
    pcm = Buffer.alloc(4 * rate * 2)
  for (let t = 0; t < 6000; t += 100) {
    const frequency = paused(t) ? 1000 : t >= 4500 && t < 5000 ? 440 : 0
    if (paused(t)) continue
    assert.equal(t - segment(t) * 1000, frames.length * 100)
    const near = times
      .filter((v) => segment(v) === segment(t))
      .sort((a, b) => Math.abs(t - a) - Math.abs(t - b))[0]
    assert(Math.abs(t - near) <= 150, `missing video near ${t} ms`)
    for (let i = 0; i < rate / 10; i++)
      pcm.writeInt16LE(
        Math.trunc(16000 * Math.sin((i * 2 * Math.PI * frequency) / rate)),
        2 * ((frames.length * rate) / 10 + i),
      )
    frames.push(views.get(near))
  }
  return { frames: Buffer.concat(frames), pcm }
}

function media(input, args) {
  return execFileSync(ffmpeg, ['-loglevel', 'error', '-nostdin', ...args, 'pipe:1'], {
    input,
    timeout: 30000,
    maxBuffer: 64 * 1024 ** 2,
  })
}

const { frames, pcm } = timeline(await capture())
// Both inputs are synthetic. Only a short-lived PCM file is needed for the second input.
const dir = mkdtempSync('/tmp/td-proof-')
try {
  const audio = join(dir, 'tones.pcm')
  writeFileSync(audio, pcm)
  const clip = media(frames, [
    '-f',
    'rawvideo',
    '-pix_fmt',
    'rgba',
    '-s',
    '640x360',
    '-r',
    '10',
    '-i',
    'pipe:0',
    '-f',
    's16le',
    '-ar',
    String(rate),
    '-ac',
    '1',
    '-i',
    audio,
    '-c:v',
    'libx264',
    '-pix_fmt',
    'yuv420p',
    '-c:a',
    'pcm_s16le',
    '-f',
    'matroska',
  ])
  const pixels = media(clip, ['-i', 'pipe:0', '-vf', 'crop=32:32:0:0', '-pix_fmt', 'rgb24', '-f', 'rawvideo'])
  assert.equal(pixels.length, 40 * 32 * 32 * 3)
  const green = []
  for (let i = 0; i < 40; i++) {
    let sum = 0
    for (let j = 0; j < 1024; j++) sum += pixels[(i * 1024 + j) * 3 + 1]
    if (sum > 180 * 1024) green.push(i)
  }
  assert.deepEqual(green.slice(0, 4), [25, 26, 27, 28])
  assert(green.at(-1) <= 30)
  const sound = media(clip, ['-i', 'pipe:0', '-f', 'f32le'])
  const tone = []
  // Check the two relevant Fourier bins in each 100 ms interval.
  for (let n = 0; n < 40; n++)
    for (const hz of [440, 1000]) {
      let re = 0,
        im = 0
      for (let i = 0; i < rate / 10; i++) {
        const value = sound.readFloatLE(4 * ((n * rate) / 10 + i)),
          angle = (2 * Math.PI * hz * i) / rate
        re += value * Math.cos(angle)
        im += value * Math.sin(angle)
      }
      const magnitude = Math.hypot(re, im)
      if (hz === 1000) assert(magnitude < 10, 'paused audio leaked')
      else if (magnitude > 100) tone.push(n)
    }
  assert.deepEqual(tone, [25, 26, 27, 28, 29])
  console.log({ durationMs: 4000, pauseCount: 2, videoMarkerMs: green[0] * 100, audioMarkerMs: tone[0] * 100 })
} finally {
  rmSync(dir, { recursive: true, force: true })
}
