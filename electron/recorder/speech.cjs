const { spawn } = require('node:child_process')
const { join } = require('node:path')
const { existsSync } = require('node:fs')

function wav(pcm) {
  const header = Buffer.alloc(44)
  header.write('RIFF')
  header.writeUInt32LE(pcm.length + 36, 4)
  header.write('WAVEfmt ', 8)
  header.writeUInt32LE(16, 16)
  header.writeUInt16LE(1, 20)
  header.writeUInt16LE(1, 22)
  header.writeUInt32LE(16000, 24)
  header.writeUInt32LE(32000, 28)
  header.writeUInt16LE(2, 32)
  header.writeUInt16LE(16, 34)
  header.write('data', 36)
  header.writeUInt32LE(pcm.length, 40)
  return Buffer.concat([header, pcm])
}

function milliseconds(clock) {
  const [h, m, s, ms] = clock.split(/[:.]/).map(Number)
  return h * 3600000 + m * 60000 + s * 1000 + ms
}

function phrases(text) {
  const rows = []
  for (const line of text.split(/\r?\n/)) {
    const match = line.match(/^\[(\d+:\d+:\d+\.\d{3})\s+-->\s+(\d+:\d+:\d+\.\d{3})\]\s*(.+)$/)
    if (!match || !match[3].trim()) continue
    const ms = milliseconds(match[1]),
      end = milliseconds(match[2]),
      word = match[3].trim()
    const last = rows.at(-1)
    // Split at speech gaps and punctuation rather than the CLI's character limit.
    if (
      !last ||
      ms - last.end > 650 ||
      /[.!?。？！]$/.test(last.text) ||
      (end - last.ms > 2200 && /[,;:，；：]$/.test(last.text)) ||
      (end - last.ms > 4500 && !/[.!?。？！]$/.test(word))
    ) {
      rows.push({ ms, end, text: word })
    } else {
      last.text += (/^[,.;:!?]/.test(word) ? '' : ' ') + word
      last.end = end
    }
  }
  return rows
}

function transcribe(pcm, signal) {
  if (!(pcm instanceof Uint8Array) || pcm.length > 121 * 32000 || pcm.length % 2) throw Error('Invalid audio')
  const cwd = join(process.env.LOCALAPPDATA, 'ThreadDeck', 'screen-speech-v2')
  return new Promise((resolve, reject) => {
    // A non-dash basename enables the segment callback for stdin. No output
    // format flags: whisper-cli prints to stdout and creates no files.
    const child = spawn(
      join(cwd, 'whisper-cli.exe'),
      [
        '-m',
        'small.bin',
        '-l',
        'auto',
        '-t',
        '6',
        '-ml',
        '1',
        '-sow',
        '-np',
        ...(existsSync(join(cwd, 'silero.bin'))
          ? ['--vad', '-vm', 'silero.bin', '-vsd', '500', '-vp', '150']
          : []),
        '-of',
        'stream',
        '-f',
        '-',
      ],
      { cwd, windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'], signal, timeout: 180000 },
    )
    let text = ''
    child.stdout.setEncoding('utf8').on('data', (chunk) => {
      text += chunk
      if (text.length > 200000) child.kill()
    })
    child.on('error', reject)
    child.on('close', (code) => (code === 0 ? resolve(phrases(text)) : reject(Error('Transcription failed'))))
    child.stdin.on('error', reject)
    child.stdin.end(wav(pcm))
  })
}
module.exports = { transcribe, phrases }
