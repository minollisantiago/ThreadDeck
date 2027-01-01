import { access, readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import path from 'node:path'
import { PluginHost } from './host.ts'
import type { Snapshot } from '../../shared/model.ts'
import type { RegisterVoiceProject } from './voice-projects.ts'

export const weektraceDirectory = () => path.resolve(process.env.THREADDECK_WEEKTRACE_DIR || path.join(homedir(), '.calendar'))
export function createPluginHost(dataDirectory = process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck'), inventory?: () => Snapshot, registerProject?: RegisterVoiceProject) {
  return new PluginHost(path.join(dataDirectory, 'plugins.json'), {
    voice: {
      async inspect() {
        try {
          const manifest = JSON.parse(await readFile(path.join(dataDirectory, 'kimaki-fork.json'), 'utf8'))
          if (manifest.protocol !== 1 || manifest.upstreamVersion !== '1.4.0') throw new Error()
          await access(path.join(path.dirname(manifest.cli), 'live-call.js'))
          return { available: true, reason: null, timezone: 'UTC' }
        } catch { return { available: false, reason: 'Prepare the ThreadDeck Kimaki fork to use Voice Assistant.', timezone: 'UTC' } }
      },
      async load() {
        const { startProof } = await import('../../scripts/voice-proof/host.mjs')
        const { voiceTools } = await import('./voice.ts')
        const transport = await startProof(true, voiceTools(inventory, undefined, registerProject))
        return {
          async execute(operation, input) {
            if (operation !== 'connect') throw new Error('Unknown voice operation')
            const ticket = transport.issue((input as { origin?: string }).origin)
            if (!ticket) return { error: 'Another window already has a call.' }
            return ticket
          },
          async dispose() { transport.close() },
        }
      },
    },
    calendar: {
      async inspect() {
        const directory = weektraceDirectory()
        let timezone = Intl.DateTimeFormat().resolvedOptions().timeZone
        try { const config = JSON.parse(await readFile(path.join(directory, 'config.json'), 'utf8')); if (typeof config.timezone === 'string') { new Intl.DateTimeFormat('en', { timeZone: config.timezone }); timezone = config.timezone } } catch { /* Runner reports invalid configuration; discovery never performs collection. */ }
        try {
          await Promise.all(['index.js', 'config.js'].map(file => access(path.join(directory, 'dist', file))))
          return { available: true, reason: null, timezone }
        } catch { return { available: false, timezone, reason: 'WeekTrace is not built or installed. See docs/calendar.md; set THREADDECK_WEEKTRACE_DIR for a different installation.' } }
      },
      async load() {
        const { CalendarRuntime } = await import('./calendar.ts')
        return new CalendarRuntime(path.join(dataDirectory, 'plugins/calendar'), weektraceDirectory())
      },
    },
  })
}
