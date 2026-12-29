import { execFile } from 'node:child_process'
import { mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { promisify } from 'node:util'
import ffmpeg from 'ffmpeg-static'
import { ChatError } from '../shared/chat.ts'

const exec = promisify(execFile)
// Serialize decodes, even when a gallery of videos enters the viewport together.
let pending = Promise.resolve()

export function videoThumbnail(bytes: Buffer, type: string | undefined, signal: AbortSignal) {
  const format = type === 'video/mp4' ? 'mov' : type === 'video/webm' ? 'matroska' : undefined
  if (!format) throw new ChatError('invalid', 'Expected a video attachment')
  const result = pending.then(async () => {
    signal.throwIfAborted()
    if (!ffmpeg) throw new ChatError('unavailable', 'Video preview unavailable')
    // A seekable input also works for MP4s with metadata at the end of the file.
    const dir = await mkdtemp(path.join(tmpdir(), 'threaddeck-frame-'))
    try {
      const input = path.join(dir, 'clip')
      await writeFile(input, bytes, { mode: 0o600, signal })
      const { stdout } = await exec(ffmpeg, [
        '-nostdin', '-loglevel', 'error', '-protocol_whitelist', 'file,pipe', '-f', format,
        '-threads', '1', '-max_pixels', '16777216', '-i', input, '-map', '0:V:0', '-an',
        '-filter_threads', '1', '-vf', 'scale=840:560:force_original_aspect_ratio=decrease,thumbnail=12',
        '-frames:v', '1', '-c:v', 'mjpeg', '-threads', '1', '-q:v', '3', '-f', 'image2pipe', 'pipe:1',
      ], { encoding: 'buffer', signal, timeout: 5000, killSignal: 'SIGKILL', maxBuffer: 1024 * 1024, windowsHide: true })
      if (!stdout.length) throw new Error('No frame')
      return stdout
    } catch {
      throw new ChatError('unavailable', 'Video preview unavailable')
    } finally {
      await rm(dir, { recursive: true, force: true })
    }
  })
  pending = result.then(() => {}, () => {})
  return result
}
