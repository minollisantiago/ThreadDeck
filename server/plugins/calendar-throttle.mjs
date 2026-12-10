import { access, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { constants } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { createCalendarGate } from './calendar-gate.mjs'

async function executable() {
  const extensions = process.platform === 'win32' ? (process.env.PATHEXT || '.COM;.EXE;.BAT;.CMD').split(';') : ['']
  for (const directory of (process.env.PATH || '').split(path.delimiter).filter(Boolean)) {
    for (const extension of extensions) {
      const file = path.resolve(directory, `opencode${extension.toLowerCase()}`)
      try { await access(file, constants.X_OK); return file } catch { /* Continue executable discovery. */ }
    }
  }
  throw new Error('OpenCode CLI unavailable. Calendar collection requires opencode on PATH.')
}
const quote = value => `'${value.replaceAll("'", "'\\''")}'`

export async function throttleCalendarCommands(engineDirectory, suppliedScratch) {
  const real = await executable()
  const adapter = path.join(engineDirectory, 'dist/adapters/process.js')
  await access(adapter)
  // Older running backends can still launch the updated runner before their next reload.
  // New backends own this directory so SIGKILL cancellation also cleans it up.
  const scratch = suppliedScratch || await mkdtemp(path.join(tmpdir(), 'threaddeck-calendar-gate-'))
  let gate
  const keys = ['PATH', 'THREADDECK_CALENDAR_GATE_PORT', 'THREADDECK_CALENDAR_GATE_TOKEN', 'THREADDECK_CALENDAR_OPENCODE', 'THREADDECK_CALENDAR_PROCESS_ADAPTER']
  const before = Object.fromEntries(keys.map(key => [key, process.env[key]]))
  try {
    gate = await createCalendarGate()
    const shim = fileURLToPath(new URL('./calendar-command.mjs', import.meta.url))
    const file = process.platform === 'win32' ? 'opencode.cmd' : 'opencode'
    const contents = process.platform === 'win32'
      ? `@"${process.execPath}" "${shim}" %*\r\n`
      : `#!/bin/sh\nexec ${quote(process.execPath)} ${quote(shim)} "$@"\n`
    await writeFile(path.join(scratch, file), contents, { mode: 0o700 })
    process.env.PATH = `${scratch}${path.delimiter}${process.env.PATH || ''}`
    process.env.THREADDECK_CALENDAR_GATE_PORT = String(gate.port)
    process.env.THREADDECK_CALENDAR_GATE_TOKEN = gate.token
    process.env.THREADDECK_CALENDAR_OPENCODE = real
    process.env.THREADDECK_CALENDAR_PROCESS_ADAPTER = adapter
    return {
      stats: gate.stats,
      async close() {
        for (const key of keys) {
          if (before[key] === undefined) delete process.env[key]; else process.env[key] = before[key]
        }
        await gate.close()
        if (!suppliedScratch) await rm(scratch, { recursive: true, force: true })
      },
    }
  } catch (error) {
    await gate?.close()
    if (!suppliedScratch) await rm(scratch, { recursive: true, force: true })
    throw error
  }
}
