import { access, readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import path from 'node:path'
import { PluginHost } from './host.ts'

export const weektraceDirectory = () => path.resolve(process.env.THREADDECK_WEEKTRACE_DIR || path.join(homedir(), '.calendar'))
export function createPluginHost(dataDirectory = process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck')) {
  return new PluginHost(path.join(dataDirectory, 'plugins.json'), {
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
