import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { createServer } from 'node:http'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { randomUUID } from 'node:crypto'
import { expect, it } from 'vitest'
import { PluginHost } from './host.ts'
import { pluginHandler } from './http.ts'
import { reportData, request } from './fixtures.test-support.ts'

it('lets agents enable, generate, reopen and disable the same app snapshots through the CLI', async () => {
  const directory = await mkdtemp(path.join(tmpdir(), 'threaddeck-plugin-cli-'))
  const report = { id: randomUUID(), generatedAt: Date.now(), request, data: reportData() }
  const operations: string[] = []
  const host = new PluginHost(path.join(directory, 'plugins.json'), { calendar: {
    inspect: async () => ({ available: true, reason: null, timezone: 'UTC' }),
    load: async () => ({ execute: async operation => { operations.push(operation); return { report, refreshing: false, error: null } }, dispose: async () => {} }),
  } })
  let handler: ReturnType<typeof pluginHandler>
  const server = createServer((request, response) => { if (!handler(request, response)) response.writeHead(404).end() })
  await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve))
  const port = (server.address() as { port: number }).port
  handler = pluginHandler(port, host)
  const run = async (script: string, ...args: string[]) => {
    const { stdout } = await promisify(execFile)(process.execPath, ['--import', 'tsx', `scripts/${script}.ts`, ...args], { cwd: process.cwd(), env: { ...process.env, PORT: String(port) } })
    return JSON.parse(stdout)
  }
  try {
    expect((await run('plugins', 'list')).plugins[0].enabled).toBe(false)
    await expect(run('calendar', 'report')).rejects.toThrow('disabled')
    await run('plugins', 'enable', 'calendar')
    const generated = await run('calendar', 'report', '--from', request.from, '--to', request.to, '--fresh')
    expect(generated.id).toBe(report.id)
    expect(generated.url).toBe(`http://127.0.0.1:${port}/?calendar-report=${report.id}`)
    expect((await run('calendar', 'saved', report.id)).data).toEqual(report.data)
    expect(operations).toEqual(['read', 'refresh', 'saved'])
    await run('plugins', 'disable', 'calendar')
    await expect(run('calendar', 'saved', report.id)).rejects.toThrow('Enable this plugin')
  } finally {
    server.closeAllConnections(); await new Promise<void>(resolve => server.close(() => resolve()))
    await host.dispose(); await rm(directory, { recursive: true, force: true })
  }
}, 15_000)
