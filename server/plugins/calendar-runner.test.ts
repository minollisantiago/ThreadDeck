import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { afterEach, expect, it } from 'vitest'
import { collectCalendar } from './calendar.ts'
import { reportData, request } from './fixtures.test-support.ts'

const directories: string[] = []
afterEach(async () => { await Promise.all(directories.splice(0).map(directory => rm(directory, { recursive: true, force: true }))) })
async function engine(code = `export async function collect() { return {} }; export function buildReport() { return { data: ${JSON.stringify(reportData())} } }`) {
  const directory = await mkdtemp(path.join(tmpdir(), 'threaddeck-weektrace-')); directories.push(directory)
  await mkdir(path.join(directory, 'dist'))
  await writeFile(path.join(directory, 'package.json'), '{"type":"module"}')
  await writeFile(path.join(directory, 'dist/index.js'), code)
  await writeFile(path.join(directory, 'dist/config.js'), `export async function resolveConfig({options}) { return {...options, summary: ${JSON.stringify(path.join(directory, 'summary.json'))}} }`)
  await writeFile(path.join(directory, 'dist/schema.js'), 'export const summarySchema = {parse: value => value}')
  return directory
}
it('loads an installed engine in a real child process without writing its artifacts', async () => {
  const directory = await engine()
  const result = await collectCalendar(directory)(request, new AbortController().signal)
  expect(result).toEqual(reportData())
})
it('returns structured engine errors and cancels a running child process', async () => {
  const directory = await engine('export async function collect() { throw new Error("Source unavailable") }; export function buildReport() {}')
  await expect(collectCalendar(directory)(request, new AbortController().signal)).rejects.toThrow('Source unavailable')
  const slow = await engine('export async function collect() { await new Promise(resolve => setTimeout(resolve, 60000)) }; export function buildReport() {}')
  const controller = new AbortController()
  const running = collectCalendar(slow)(request, controller.signal)
  controller.abort()
  await expect(running).rejects.toThrow('cancelled')
})
