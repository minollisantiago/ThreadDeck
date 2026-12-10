// Real, on-demand collection in scratch storage; never restarts the running app/bot.
// Usage: node --import tsx scripts/calendar-responsiveness.ts [--from DATE --to DATE] [--project PATH]
import { parseArgs } from 'node:util'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import { calendarDataSchema, calendarRequestSchema, currentWeek } from '../shared/calendar.ts'
import { collectCalendar, type CalendarCollectionStats } from '../server/plugins/calendar.ts'
import { weektraceDirectory } from '../server/plugins/index.ts'
import { source } from '../server/source.ts'
import { snapshotStaleAfterMs } from '../shared/update-timing.ts'

type Probe = { name: string; ms: number; ok: boolean; health?: string; snapshotAgeMs?: number }
type Sample = { phase: 'baseline' | 'collection' | 'after'; at: string; probes: Probe[] }
const { values } = parseArgs({ options: {
  from: { type: 'string' }, to: { type: 'string' }, timezone: { type: 'string' },
  project: { type: 'string', multiple: true }, output: { type: 'string' },
} })
const base = `http://127.0.0.1:${process.env.PORT || 43127}`
const samples: Sample[] = []
const controller = new AbortController()
const cancel = () => controller.abort()
process.once('SIGINT', cancel)
const unhealthy = (probe: Probe) => !probe.ok || Boolean(probe.health && probe.health !== 'connected') || (probe.snapshotAgeMs || 0) > snapshotStaleAfterMs

function distribution(values: number[]) {
  const sorted = [...values].sort((a, b) => a - b)
  const percentile = (p: number) => sorted.length ? Math.round(sorted[Math.min(sorted.length - 1, Math.ceil(sorted.length * p) - 1)]) : null
  return { count: sorted.length, p50Ms: percentile(.5), p95Ms: percentile(.95), maxMs: sorted.length ? Math.round(sorted.at(-1)!) : null }
}
async function http(name: string, route: string): Promise<Probe> {
  const start = performance.now()
  try {
    const response = await fetch(base + route, { signal: AbortSignal.any([controller.signal, AbortSignal.timeout(8000)]) })
    const value = await response.json()
    return { name, ms: performance.now() - start, ok: response.ok,
      ...(route === '/api/snapshot' && { health: value.health, snapshotAgeMs: Date.now() - value.lastSuccessAt }) }
  } catch { return { name, ms: performance.now() - start, ok: false } }
}
async function sample(phase: Sample['phase']) {
  const upstream = async (): Promise<Probe> => {
    const start = performance.now()
    try { await (await source.connect()).active(); return { name: 'opencode-active', ms: performance.now() - start, ok: true } }
    catch { return { name: 'opencode-active', ms: performance.now() - start, ok: false } }
  }
  samples.push({ phase, at: new Date().toISOString(), probes: await Promise.all([http('dashboard', '/api/snapshot'), http('chat-info', '/api/chat/info'), upstream()]) })
}

try {
  const directory = weektraceDirectory()
  let timezone = values.timezone || Intl.DateTimeFormat().resolvedOptions().timeZone
  if (!values.timezone) {
    try { const config = JSON.parse(await readFile(path.join(directory, 'config.json'), 'utf8')); if (typeof config.timezone === 'string') timezone = config.timezone }
    catch (error) { if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error }
  }
  const range = values.from || values.to ? { from: values.from, to: values.to } : currentWeek(timezone)
  const request = calendarRequestSchema.parse({ ...range, timezone, projects: values.project || [] })
  for (let i = 0; i < 4; i++) { await sample('baseline'); if (i < 3) await delay(1000, undefined, { signal: controller.signal }) }
  if (samples.some(sample => sample.probes.some(unhealthy))) throw new Error('Baseline services unavailable. Start with a healthy existing app; this script does not start or restart services.')
  let finished = false, collection: CalendarCollectionStats | undefined, failure: string | null = null
  let result: ReturnType<typeof calendarDataSchema.parse> | undefined
  const collecting = collectCalendar(directory, stats => { collection = stats })(request, controller.signal)
    .then(value => { result = calendarDataSchema.parse(value) })
    .catch(error => { failure = error instanceof Error ? error.message : 'Collection failed' })
    .finally(() => { finished = true })
  while (!finished) { await sample('collection'); if (!finished) await delay(1000) }
  await collecting; await sample('after')
  const summary = Object.fromEntries((['baseline', 'collection', 'after'] as const).map(phase => {
    const rows = samples.filter(row => row.phase === phase).flatMap(row => row.probes)
    return [phase, Object.fromEntries(['dashboard', 'chat-info', 'opencode-active'].map(name => {
      const probes = rows.filter(row => row.name === name)
      return [name, { ...distribution(probes.map(row => row.ms)), failures: probes.filter(row => !row.ok).length,
        ...(name === 'dashboard' && { unhealthySnapshots: probes.filter(unhealthy).length, maxSnapshotAgeMs: Math.max(0, ...probes.map(row => row.snapshotAgeMs || 0)) }) }]
    }))]
  }))
  const report = { at: new Date().toISOString(), request, policy: 'one OpenCode CLI read at a time; 200ms quiet gap', collection, failure,
    calendar: result && { sessions: result.sessions.length, blocks: result.blocks.length, coverageNotes: result.notes.length }, summary, samples }
  const output = path.resolve(values.output || 'artifacts/calendar-responsiveness.json')
  await mkdir(path.dirname(output), { recursive: true }); await writeFile(output, JSON.stringify(report, null, 2), { mode: 0o600 })
  console.log(JSON.stringify({ output, collection, failure, calendar: report.calendar, summary }, null, 2))
  if (failure || samples.some(row => row.phase === 'collection' && row.probes.some(unhealthy))) process.exitCode = 1
} catch (error) { console.error(error instanceof Error ? error.message : 'Responsiveness check failed'); controller.abort(); process.exitCode = 1 }
finally { process.removeListener('SIGINT', cancel) }
