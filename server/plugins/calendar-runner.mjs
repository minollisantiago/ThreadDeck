// Separate Node process: WeekTrace and its CLI/Git collection never run on the HTTP thread.
// No changes to WeekTrace's routines, preferences, evidence or generated HTML.
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { readFile } from 'node:fs/promises'
import { throttleCalendarCommands } from './calendar-throttle.mjs'

// WeekTrace summarizes model calls. Count distinct child sessions before source IDs
// are discarded; the inventory exclusion count covers all dates, not this report.
function countSubagentRuns(data, evidence) {
  if (!data.usage || !Array.isArray(evidence.usage)) return
  const parents = new Map(data.sessions.map(s => [s.id, s]))
  const projects = new Map(data.projects.map(p => [p.directory, new Set()]))
  const all = new Set()
  for (const { session, source, time } of evidence.usage) {
    const parent = parents.get(session)
    if (!parent || !source || session === source || time < evidence.start || time >= evidence.end) continue
    all.add(source)
    const directory = parent.projectDirectory || data.projects.find(p => p.name === parent.project)?.directory
    projects.get(directory)?.add(source)
  }
  data.usage.subagentRuns = all.size
  for (const p of data.projects) if (p.usage) p.usage.subagentRuns = projects.get(p.directory).size
}

process.once('message', async ({ directory, request, scratch }) => {
  let throttle
  const start = Date.now()
  try {
    throttle = await throttleCalendarCommands(directory, scratch)
    const load = file => import(pathToFileURL(path.join(directory, 'dist', file)).href)
    const [{ collect, buildReport }, { resolveConfig }] = await Promise.all([load('index.js'), load('config.js')])
    const config = await resolveConfig({ cwd: directory, options: {
      from: request.from, to: request.to, timezone: request.timezone,
      ...(request.projects.length ? { project: request.projects } : {}),
    } })
    if (config instanceof Error) throw config
    const evidence = await collect(config)
    if (evidence instanceof Error) throw evidence
    let summary = null, colors = {}
    // Curated summaries follow WeekTrace's own validation, never arbitrary instructions.
    const { summarySchema } = await load('schema.js')
    for (const [file, apply] of [
      [config.summary, value => { summary = summarySchema.parse(value) }],
      [path.join(directory, 'preferences.json'), value => { colors = Object.fromEntries(Object.entries(value).filter(([, color]) => typeof color === 'string' && /^#[0-9a-f]{6}$/i.test(color))) }],
    ]) {
      try { apply(JSON.parse(await readFile(file, 'utf8'))) }
      catch (error) { if (error.code !== 'ENOENT') throw error }
    }
    const report = buildReport({ evidence, summary, colors, theme: config.theme })
    if (report instanceof Error) throw report
    countSubagentRuns(report.data, evidence)
    const collection = { ...throttle.stats, durationMs: Date.now() - start }
    await throttle.close(); throttle = null
    process.send({ data: report.data, collection }, () => process.exit(0))
  } catch (error) {
    await throttle?.close()
    process.send({ error: error instanceof Error ? error.message.slice(0, 2000) : 'WeekTrace collection failed.' }, () => process.exit(1))
  }
})
