// Separate Node process: WeekTrace and its CLI/Git collection never run on the HTTP thread.
// No changes to WeekTrace's routines, preferences, evidence or generated HTML.
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { readFile } from 'node:fs/promises'

process.once('message', async ({ directory, request }) => {
  try {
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
    process.send({ data: report.data }, () => process.exit(0))
  } catch (error) {
    process.send({ error: error instanceof Error ? error.message.slice(0, 2000) : 'WeekTrace collection failed.' }, () => process.exit(1))
  }
})
