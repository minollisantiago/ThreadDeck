import { access, mkdtemp, mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { fork } from 'node:child_process'
import path from 'node:path'
import { afterEach, expect, it, vi } from 'vitest'
import { collectCalendar } from './calendar.ts'
import { reportData, request } from './fixtures.test-support.ts'

const directories: string[] = []
afterEach(async () => { vi.unstubAllEnvs(); await Promise.all(directories.splice(0).map(directory => rm(directory, { recursive: true, force: true }))) })
async function engine(code = `export async function collect() { return {} }; export function buildReport() { return { data: ${JSON.stringify(reportData())} } }`) {
  const directory = await mkdtemp(path.join(tmpdir(), 'threaddeck-weektrace-')); directories.push(directory)
  await mkdir(path.join(directory, 'dist'))
  await mkdir(path.join(directory, 'dist/adapters'))
  await mkdir(path.join(directory, 'bin'))
  await writeFile(path.join(directory, 'bin', process.platform === 'win32' ? 'opencode.cmd' : 'opencode'), '#!/bin/sh\nexit 0\n', { mode: 0o700 })
  vi.stubEnv('PATH', `${path.join(directory, 'bin')}${path.delimiter}${process.env.PATH || ''}`)
  vi.stubEnv('HOME', directory)
  await writeFile(path.join(directory, 'package.json'), '{"type":"module"}')
  await writeFile(path.join(directory, 'dist/index.js'), code)
  await writeFile(path.join(directory, 'dist/config.js'), `export async function resolveConfig({options}) { return {...options, summary: ${JSON.stringify(path.join(directory, 'summary.json'))}} }`)
  await writeFile(path.join(directory, 'dist/schema.js'), 'export const summarySchema = {parse: value => value}')
  await writeFile(path.join(directory, 'dist/adapters/process.js'), `
    import { spawn } from 'node:child_process';
    export function runCommand(executable,args,options={},stdoutFile){return new Promise((resolve,reject)=>{
      const child=spawn(executable,args,{...options,stdio:['ignore',stdoutFile??'pipe','pipe']});let stdout='',stderr='';
      child.stdout?.on('data',chunk=>stdout+=chunk);child.stderr.on('data',chunk=>stderr+=chunk);
      child.on('error',reject);child.on('close',code=>code===0?resolve({stdout,stderr}):reject(new Error('Command failed: '+stderr)))
    })}
  `)
  return directory
}
it('loads an installed engine in a real child process without writing its artifacts', async () => {
  const directory = await engine()
  const result = await collectCalendar(directory)(request, new AbortController().signal)
  expect(result).toEqual(reportData())
})
it('counts distinct subagent sources within the report separately from delegated calls', async () => {
  const data = reportData(), usage = { total: 30, recorded: 3, missing: 0, delegated: 3 }
  const evidence = { start: 10, end: 20, usage: [
    ['ses_calendar', 10], ['a', 10], ['a', 11], ['b', 19], ['c', 20], ['d', 9],
  ].map(([source, time]) => ({ session: 'ses_calendar', source, time })).concat([{ session: 'other', source: 'e', time: 12 }]) }
  const directory = await engine(`export async function collect(){return ${JSON.stringify(evidence)}}
    export function buildReport(){return {data:${JSON.stringify({ ...data, usage, projects: [{ ...data.projects[0], usage }] })}}}`)
  const result = await collectCalendar(directory)(request, new AbortController().signal)
  expect(result).toMatchObject({ usage: { subagentRuns: 2, delegated: 3 }, projects: [{ usage: { subagentRuns: 2 } }] })
})
it('accepts an older running backend without parent-owned scratch storage', async () => {
  const directory = await engine(), marker = path.join(directory, 'legacy-scratch.txt')
  await writeFile(path.join(directory, 'dist/index.js'), `
    import {writeFile} from 'node:fs/promises';import path from 'node:path';
    export async function collect(){await writeFile(${JSON.stringify(marker)},process.env.PATH.split(path.delimiter)[0]);return {}}
    export function buildReport(){return {data:${JSON.stringify(reportData())}}}
  `)
  const output = await new Promise<unknown>((resolve, reject) => {
    const child = fork(new URL('./calendar-runner.mjs', import.meta.url), [], { execArgv: [], stdio: ['ignore', 'ignore', 'ignore', 'ipc'] })
    let message: unknown
    child.on('message', value => { message = value })
    child.on('error', reject); child.on('exit', () => resolve(message))
    child.send({ directory, request })
  })
  expect(output).toMatchObject({ data: reportData() })
  await expect(access(await readFile(marker, 'utf8'))).rejects.toMatchObject({ code: 'ENOENT' })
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
it('removes parent-owned gate files even when an active runner is killed', async () => {
  const directory = await engine(), marker = path.join(directory, 'started.txt')
  await writeFile(path.join(directory, 'dist/index.js'), `
    import {writeFile} from 'node:fs/promises';import path from 'node:path';
    export async function collect(){await writeFile(${JSON.stringify(marker)},process.env.PATH.split(path.delimiter)[0]);await new Promise(resolve=>setTimeout(resolve,60000));return {}}
    export function buildReport(){return {data:${JSON.stringify(reportData())}}}
  `)
  const controller = new AbortController()
  const running = collectCalendar(directory)(request, controller.signal).catch(error => error)
  let scratch = ''
  await vi.waitFor(async () => { scratch = await readFile(marker, 'utf8'); expect(scratch).toContain('threaddeck-calendar-gate-') })
  controller.abort()
  expect(await running).toMatchObject({ message: expect.stringContaining('cancelled') })
  await expect(access(scratch)).rejects.toMatchObject({ code: 'ENOENT' })
})

it.skipIf(process.platform === 'win32')('paces actual CLI processes and preserves regular-file JSON output without editing WeekTrace', async () => {
  const directory = await engine(), trace = path.join(directory, 'trace.jsonl')
  const fakeCli = path.join(directory, 'api.mjs')
  await writeFile(fakeCli, `
    import {appendFileSync} from 'node:fs';
    const record=event=>appendFileSync(${JSON.stringify(trace)},JSON.stringify({event,time:Date.now(),pid:process.pid})+'\\n');
    record('start');await new Promise(resolve=>setTimeout(resolve,35));
    process.stdout.write(JSON.stringify({route:process.argv[4],text:'Unicode ✓ <script>literal</script>'}));record('end');
  `)
  await writeFile(path.join(directory, 'bin/opencode'), `#!/bin/sh\nexec '${process.execPath}' '${fakeCli}' "$@"\n`, { mode: 0o700 })
  const routes = ['/api/session/a/message?limit=100&order=asc', '/api/session/b/message?cursor=literal%2Bvalue', '/api/session/c/message?order=asc']
  await writeFile(path.join(directory, 'dist/index.js'), `
    import {open,readFile} from 'node:fs/promises';import {runCommand} from './adapters/process.js';
    export async function collect(){
      await Promise.all(${JSON.stringify(routes)}.map(async(route,index)=>{
        const file=${JSON.stringify(directory)}+'/response-'+index+'.json',fd=await open(file,'w');
        await runCommand('opencode',['api','get',route],{},fd.fd).finally(()=>fd.close());
        const value=JSON.parse(await readFile(file,'utf8'));if(value.route!==route)throw new Error('Route changed');
      }));return {}
    }
    export function buildReport(){return {data:${JSON.stringify(reportData())}}}
  `)
  const observe = vi.fn()
  expect(await collectCalendar(directory, observe)(request, new AbortController().signal)).toEqual(reportData())
  expect(observe).toHaveBeenCalledWith(expect.objectContaining({ requests: 3, maxConcurrent: 1, gapMs: 200 }))
  const events = (await readFile(trace, 'utf8')).trim().split('\n').map(line => JSON.parse(line))
  expect(events.map(row => row.event)).toEqual(['start', 'end', 'start', 'end', 'start', 'end'])
  expect(events[2].time - events[1].time).toBeGreaterThanOrEqual(190)
  expect(events[4].time - events[3].time).toBeGreaterThanOrEqual(190)
  expect(JSON.parse(await readFile(path.join(directory, 'response-1.json'), 'utf8')).text).toBe('Unicode ✓ <script>literal</script>')
  expect((await readdir(directory)).some(name => name.startsWith('threaddeck-calendar-gate'))).toBe(false)
})
