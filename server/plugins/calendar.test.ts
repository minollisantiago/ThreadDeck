import { mkdtemp, readdir, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { afterEach, expect, it, vi } from 'vitest'
import { calendarStatusSchema, calendarRequestSchema, currentWeek, dateInZone } from '../../shared/calendar.ts'
import { CalendarRuntime, type CalendarCollector } from './calendar.ts'
import { reportData, request } from './fixtures.test-support.ts'

const directories: string[] = [], runtimes: CalendarRuntime[] = []
afterEach(async () => { await Promise.all(runtimes.splice(0).map(runtime => runtime.dispose())); await Promise.all(directories.splice(0).map(directory => rm(directory, { recursive: true, force: true }))) })
async function setup(collector: CalendarCollector = async input => reportData(input)) {
  const directory = await mkdtemp(path.join(tmpdir(), 'threaddeck-calendar-')); directories.push(directory)
  const runtime = new CalendarRuntime(directory, '/unused', collector); runtimes.push(runtime)
  const read = async () => calendarStatusSchema.parse(await runtime.execute('read', request))
  return { directory, runtime, read }
}
it('enforces real dates, valid zones and 1–7 local calendar days including DST ranges', () => {
  expect(calendarRequestSchema.safeParse(request).success).toBe(true)
  for (const invalid of [{ from: '2026-02-30' }, { to: '2026-12-13' }, { to: '2026-12-05' }, { timezone: 'Not/AZone' }]) expect(calendarRequestSchema.safeParse({ ...request, ...invalid }).success).toBe(false)
  expect(calendarRequestSchema.safeParse({ ...request, from: '2026-03-08', to: '2026-03-14', timezone: 'America/New_York' }).success).toBe(true)
  expect(currentWeek('UTC', Date.parse('2026-12-09T12:00:00Z'))).toEqual({ from: '2026-12-06', to: '2026-12-12' })
  expect(currentWeek('UTC', Date.parse('2026-12-12T23:59:59Z'))).toEqual({ from: '2026-12-06', to: '2026-12-12' })
  expect(currentWeek('UTC', Date.parse('2026-12-13T00:00:00Z'))).toEqual({ from: '2026-12-13', to: '2026-12-19' })
  expect(dateInZone('America/New_York', Date.parse('2026-12-13T02:00:00Z'))).toBe('2026-12-12')
})
it('reads without collection, deduplicates in-flight requests and persists immutable snapshots across activations', async () => {
  let finish!: (value: unknown) => void
  const collect = vi.fn(() => new Promise(resolve => { finish = resolve }))
  const { runtime, read, directory } = await setup(collect)
  expect((await read()).report).toBeNull(); expect(collect).not.toHaveBeenCalled()
  await runtime.execute('refresh', request); await runtime.execute('refresh', request)
  expect(collect).toHaveBeenCalledOnce()
  await expect(runtime.execute('refresh', { ...request, from: '2026-12-07' })).rejects.toThrow('Another calendar range')
  finish(reportData())
  await vi.waitFor(async () => expect((await read()).report).not.toBeNull())
  const first = (await read()).report!
  const next = new CalendarRuntime(directory, '/unused', async () => reportData()); runtimes.push(next)
  expect(calendarStatusSchema.parse(await next.execute('read', request)).report!.id).toBe(first.id)
  await runtime.execute('refresh', request)
  finish({ ...reportData(), hours: 2 })
  await vi.waitFor(async () => expect((await read()).report?.id).not.toBe(first.id))
  expect(calendarStatusSchema.parse(await runtime.execute('saved', { id: first.id })).report!.data.hours).toBe(1)
  expect(await readdir(path.join(directory, 'reports'))).toHaveLength(2)
})
it('preserves the last report on failed refresh and does not treat source failure as zero activity', async () => {
  const collect = vi.fn<CalendarCollector>().mockResolvedValueOnce(reportData()).mockRejectedValueOnce(new Error('Source offline'))
  const { runtime, read } = await setup(collect)
  await runtime.execute('refresh', request)
  await vi.waitFor(async () => expect((await read()).refreshing).toBe(false))
  const id = (await read()).report!.id
  await runtime.execute('refresh', request)
  await vi.waitFor(async () => expect((await read()).error).toBe('Source offline'))
  expect((await read()).report!.id).toBe(id)
})
it('cancels work on disable and prevents late results from updating the cache', async () => {
  let finish!: (value: unknown) => void, signal!: AbortSignal
  const { runtime, directory } = await setup((_, inputSignal) => { signal = inputSignal; return new Promise(resolve => { finish = resolve }) })
  await runtime.execute('refresh', request)
  const closing = runtime.dispose()
  expect(signal.aborted).toBe(true)
  finish(reportData()); await closing
  expect(await readdir(directory)).toEqual([])
  await expect(runtime.execute('read', request)).rejects.toThrow('disabled')
})
it('validates operation and snapshot identities, retaining unknown report data for agents', async () => {
  const { runtime, read } = await setup(async () => ({ ...reportData(), additionalEvidence: { retained: true } }))
  await expect(runtime.execute('delete', {})).rejects.toThrow('Unknown')
  await expect(runtime.execute('saved', { id: '../../private' })).rejects.toThrow()
  await runtime.execute('refresh', request)
  await vi.waitFor(async () => expect((await read()).refreshing).toBe(false))
  expect((await read()).report!.data.additionalEvidence).toEqual({ retained: true })
})
