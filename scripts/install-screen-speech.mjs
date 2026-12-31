// WSL installer. No runtime downloads or media files. Verify both inputs before extraction.
import { execFileSync as run } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdir, copyFile, rm, mkdtemp, readFile } from 'node:fs/promises'
import { join } from 'node:path'
const ps = (cmd) =>
  run(
    '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe',
    ['-NoProfile', '-NonInteractive', '-Command', cmd],
    { encoding: 'utf8' },
  ).trim()
const win = (file) => run('wslpath', ['-w', file], { encoding: 'utf8' }).trim().replaceAll("'", "''")
const base = join(run('wslpath', ['-u', ps('$env:LOCALAPPDATA')], { encoding: 'utf8' }).trim(), 'ThreadDeck')
await mkdir(base, { recursive: true })
const temp = await mkdtemp(join(base, 'speech-install-'))
async function verified(url, name, hash, local) {
  const file = join(temp, name)
  if (local) await copyFile(local, file)
  else run('curl', ['-fsSL', '--retry', '2', url, '-o', file], { stdio: 'inherit' })
  if (
    createHash('sha256')
      .update(await readFile(file))
      .digest('hex') !== hash
  )
    throw Error(`Invalid ${name}`)
  return file
}
try {
  const zip = await verified(
    'https://github.com/ggml-org/whisper.cpp/releases/download/v1.8.3/whisper-bin-x64.zip',
    'whisper.zip',
    'd824b1e37599f882b396e73f1ee0bfd5d0529f700314c48311dcbd00b803321d',
    process.argv[2],
  )
  const model = await verified(
    'https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin',
    'small.bin',
    'ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb',
    process.argv[3],
  )
  const detector = await verified(
    'https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/ggml-silero-v6.2.0.bin',
    'silero.bin',
    '2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987',
    process.argv[4],
  )
  ps(
    `$ErrorActionPreference='Stop'; Expand-Archive -LiteralPath '${win(zip)}' -DestinationPath '${win(temp)}' -Force`,
  )
  const dest = join(base, 'screen-speech-v2')
  await mkdir(dest, { recursive: true })
  for (const file of ['ggml.dll', 'ggml-base.dll', 'ggml-cpu.dll', 'whisper.dll', 'whisper-cli.exe'])
    await copyFile(join(temp, 'Release', file), join(dest, file))
  await copyFile(model, join(dest, 'small.bin'))
  await copyFile(detector, join(dest, 'silero.bin'))
} finally {
  await rm(temp, { recursive: true, force: true })
}
