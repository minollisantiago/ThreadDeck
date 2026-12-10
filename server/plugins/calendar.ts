import { fork, type ChildProcess } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { z } from 'zod'
import { calendarDataSchema, calendarReportSchema, calendarRequestSchema, type CalendarReport, type CalendarRequest } from '../../shared/calendar.ts'
import { atomicJson, PluginError, type PluginRuntime } from './host.ts'

export type CalendarCollector = (request: CalendarRequest, signal: AbortSignal) => Promise<unknown>
export type CalendarCollectionStats = { requests: number; maxConcurrent: number; gapMs: number; durationMs: number }
export function collectCalendar(directory: string, observe?: (stats: CalendarCollectionStats) => void): CalendarCollector {
  return async (request, signal) => {
    if (signal.aborted) throw new Error('Calendar collection cancelled.')
    const scratch = await mkdtemp(path.join(tmpdir(), 'threaddeck-calendar-gate-'))
    try {
      return await new Promise((resolve, reject) => {
        const child = fork(fileURLToPath(new URL('./calendar-runner.mjs', import.meta.url)), [], {
          execArgv: [], stdio: ['ignore', 'ignore', 'pipe', 'ipc'], detached: process.platform !== 'win32',
          env: { ...process.env, PATH: `${path.join(process.env.HOME || '', '.opencode/bin')}${path.delimiter}${process.env.PATH || ''}` },
        })
        let result: unknown, failure = '', settled = false
        const stop = () => terminate(child)
        const timer = setTimeout(() => { failure = 'Calendar collection timed out. The last cached report is still available.'; stop() }, 180_000)
        signal.addEventListener('abort', stop, { once: true })
        child.stderr?.on('data', () => { /* Drain engine diagnostics; structured errors use IPC. */ })
        child.on('message', (message: { data?: unknown; error?: string; collection?: CalendarCollectionStats }) => {
          if (message.error) failure = message.error
          else {
            result = message.data
            if (message.collection) { try { observe?.(message.collection) } catch { /* Diagnostics cannot fail collection. */ } }
          }
        })
        const finish = (error?: Error) => {
          if (settled) return
          settled = true; clearTimeout(timer); signal.removeEventListener('abort', stop)
          if (error || signal.aborted || failure || result === undefined) reject(error || new Error(signal.aborted ? 'Calendar collection cancelled.' : failure || 'WeekTrace exited without a report.'))
          else resolve(result)
        }
        child.on('error', finish)
        child.on('exit', code => finish(code && !failure ? new Error(`WeekTrace exited with code ${code}.`) : undefined))
        child.send({ directory, request, scratch })
        if (signal.aborted) stop()
      })
    } finally { await rm(scratch, { recursive: true, force: true }) }
  }
}
function terminate(child: ChildProcess) {
  try {
    if (process.platform !== 'win32' && child.pid) process.kill(-child.pid, 'SIGKILL')
    else child.kill('SIGKILL')
  } catch { /* It may have exited between cancellation and the signal. */ }
}
function key(request: CalendarRequest) {
  return createHash('sha256').update(JSON.stringify({ ...request, projects: [...new Set(request.projects)].sort() })).digest('hex')
}
export class CalendarRuntime implements PluginRuntime {
  private job: { key: string; controller: AbortController; done: Promise<void> } | null = null
  private errors = new Map<string, string>()
  private disposed = false
  constructor(private directory: string, engineDirectory: string, private collect: CalendarCollector = collectCalendar(engineDirectory)) {}
  private async read(file: string): Promise<CalendarReport | null> {
    try { return calendarReportSchema.parse(JSON.parse(await readFile(path.join(this.directory, file), 'utf8'))) }
    catch (error) { if ((error as NodeJS.ErrnoException).code === 'ENOENT') return null; throw new PluginError('Cached calendar could not be read. Refresh to create a new report.') }
  }
  async execute(operation: string, input: unknown) {
    if (this.disposed) throw new PluginError('Calendar is disabled.', 409)
    if (operation === 'saved') {
      const { id } = z.object({ id: z.uuid() }).strict().parse(input)
      const report = await this.read(`reports/${id}.json`)
      if (!report) throw new PluginError('This saved calendar report is unavailable on this machine.', 404)
      return { report, refreshing: false, error: null }
    }
    if (operation !== 'read' && operation !== 'refresh') throw new PluginError('Unknown calendar operation', 404)
    const request = calendarRequestSchema.parse(input), cacheKey = key(request)
    if (operation === 'refresh') {
      if (this.job && this.job.key !== cacheKey) throw new PluginError('Another calendar range is being collected. Wait for it to finish before refreshing.', 409)
      if (!this.job) {
        this.errors.delete(cacheKey)
        const controller = new AbortController()
        const done = this.generate(request, cacheKey, controller.signal).catch(error => {
          this.errors.set(cacheKey, error instanceof Error ? error.message : 'Calendar collection failed.')
          if (this.errors.size > 100) this.errors.delete(this.errors.keys().next().value!)
        }).finally(() => { this.job = null })
        this.job = { key: cacheKey, controller, done }
      }
    }
    const report = await this.read(`cache/${cacheKey}.json`)
    return { report, refreshing: this.job?.key === cacheKey, error: this.errors.get(cacheKey) || null }
  }
  private async generate(request: CalendarRequest, cacheKey: string, signal: AbortSignal) {
    const data = calendarDataSchema.parse(await this.collect(request, signal))
    if (signal.aborted || this.disposed) return
    if (data.week !== request.from || data.timezone !== request.timezone || data.dates.length !== Math.round((Date.parse(request.to) - Date.parse(request.from)) / 86_400_000) + 1) throw new Error('WeekTrace returned a different reporting range. Check engine compatibility.')
    const report: CalendarReport = { id: randomUUID(), generatedAt: Date.now(), request, data }
    await atomicJson(path.join(this.directory, 'reports', `${report.id}.json`), report)
    if (signal.aborted || this.disposed) return
    await atomicJson(path.join(this.directory, 'cache', `${cacheKey}.json`), report)
  }
  async dispose() {
    this.disposed = true
    this.job?.controller.abort()
    await this.job?.done
  }
}
