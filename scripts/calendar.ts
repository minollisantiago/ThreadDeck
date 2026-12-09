// Agent-facing interface to the same host, collection jobs and immutable snapshots as the UI.
import { parseArgs } from 'node:util'
import { setTimeout } from 'node:timers/promises'
import { calendarRequestSchema, calendarStatusSchema, currentWeek } from '../shared/calendar.ts'
import { pluginsResponseSchema } from '../shared/plugins.ts'
import { base, pluginRequest } from './plugin-client.ts'

try {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: {
    from: { type: 'string' }, to: { type: 'string' }, timezone: { type: 'string' },
    project: { type: 'string', multiple: true }, fresh: { type: 'boolean', default: false },
  } })
  const [command = 'report', id] = positionals
  let state
  if (command === 'saved' && id) state = calendarStatusSchema.parse(await pluginRequest('/calendar/saved', { id }))
  else if (command === 'report') {
    const plugin = pluginsResponseSchema.parse(await pluginRequest('')).plugins.find(p => p.id === 'calendar')
    if (!plugin?.enabled) throw new Error('Calendar is disabled. Ask the user before enabling it with npm run plugins -- enable calendar.')
    const timezone = values.timezone || plugin.timezone
    const range = values.from || values.to ? { from: values.from, to: values.to } : currentWeek(timezone)
    const request = calendarRequestSchema.parse({ ...range, timezone, projects: values.project || [] })
    state = calendarStatusSchema.parse(await pluginRequest('/calendar/read', request))
    if (values.fresh || !state.report) state = calendarStatusSchema.parse(await pluginRequest('/calendar/refresh', request))
    const deadline = Date.now() + 200_000
    while (state.refreshing && Date.now() < deadline) {
      await setTimeout(1200)
      state = calendarStatusSchema.parse(await pluginRequest('/calendar/read', request))
    }
    if (state.refreshing) throw new Error('Collection is still running. Reopen Calendar or read this range again; do not start duplicate collection.')
  } else throw new Error('Usage: npm run calendar -- report [--from YYYY-MM-DD --to YYYY-MM-DD] [--timezone ZONE] [--project PATH] [--fresh] | saved UUID')
  if (state.error) throw new Error(state.error)
  if (!state.report) throw new Error('No report is available.')
  console.log(JSON.stringify({ ...state.report, url: `${base}/?calendar-report=${state.report.id}` }, null, 2))
} catch (error) { console.error(error instanceof Error ? error.message : 'Calendar operation failed'); process.exitCode = 1 }
