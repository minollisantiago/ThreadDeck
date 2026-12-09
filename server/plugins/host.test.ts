import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { afterEach, expect, it, vi } from 'vitest'
import { PluginHost, type PluginAdapter, type PluginRuntime } from './host.ts'

const directories: string[] = [], hosts: PluginHost[] = []
afterEach(async () => { await Promise.all(hosts.splice(0).map(host => host.dispose())); await Promise.all(directories.splice(0).map(directory => rm(directory, { recursive: true, force: true }))) })
async function setup() {
  const directory = await mkdtemp(path.join(tmpdir(), 'threaddeck-plugins-')); directories.push(directory)
  const file = path.join(directory, 'plugins.json')
  const runtime = { execute: vi.fn(async () => 'report'), dispose: vi.fn(async () => {}) }
  const adapter = { inspect: vi.fn<PluginAdapter['inspect']>(async () => ({ available: true, reason: null, timezone: 'UTC' })), load: vi.fn<PluginAdapter['load']>(async () => runtime) }
  const host = new PluginHost(file, { calendar: adapter }); hosts.push(host)
  return { host, adapter, runtime, file }
}
it('defaults off, lists metadata without importing code, and persists enablement without activation', async () => {
  const { host, adapter, file } = await setup()
  expect((await host.list()).plugins[0].enabled).toBe(false)
  await expect(host.execute('calendar', 'read', {})).rejects.toThrow('Enable this plugin')
  await host.setEnabled('calendar', true)
  expect(adapter.load).not.toHaveBeenCalled()
  const restored = new PluginHost(file, { calendar: adapter }); hosts.push(restored)
  expect((await restored.list()).plugins[0].enabled).toBe(true)
  expect(JSON.parse(await readFile(file, 'utf8')).enabled).toEqual(['calendar'])
})
it('activates only once, disposes on disable, rejects further operations and can activate again', async () => {
  const { host, adapter, runtime } = await setup()
  await host.setEnabled('calendar', true)
  expect(await host.execute('calendar', 'read', {})).toBe('report')
  await host.execute('calendar', 'read', {})
  expect(adapter.load).toHaveBeenCalledTimes(1)
  await host.setEnabled('calendar', false)
  expect(runtime.dispose).toHaveBeenCalledOnce()
  await expect(host.execute('calendar', 'read', {})).rejects.toThrow('Enable')
  await host.setEnabled('calendar', true); await host.execute('calendar', 'read', {})
  expect(adapter.load).toHaveBeenCalledTimes(2)
})
it('keeps unavailable plugins inactive and retries failed activation', async () => {
  const { host, adapter } = await setup()
  await host.setEnabled('calendar', true)
  adapter.inspect.mockResolvedValueOnce({ available: false, reason: 'Install WeekTrace', timezone: 'UTC' })
  await expect(host.execute('calendar', 'read', {})).rejects.toThrow('Install WeekTrace')
  expect(adapter.load).not.toHaveBeenCalled()
  adapter.load.mockRejectedValueOnce(new Error('Failed import'))
  await expect(host.execute('calendar', 'read', {})).rejects.toThrow('Failed import')
  expect(await host.execute('calendar', 'read', {})).toBe('report')
})
it('does not execute a plugin disabled while its code was being loaded', async () => {
  const { host, adapter, runtime, file } = await setup()
  let resolve!: (runtime: PluginRuntime) => void
  adapter.load.mockImplementationOnce(() => new Promise(done => { resolve = done }))
  await host.setEnabled('calendar', true)
  const operation = host.execute('calendar', 'read', {}).catch(error => error.message)
  await vi.waitFor(() => expect(adapter.load).toHaveBeenCalledOnce())
  const disable = host.setEnabled('calendar', false)
  await vi.waitFor(async () => expect(JSON.parse(await readFile(file, 'utf8')).enabled).toEqual([]))
  resolve(runtime)
  await disable
  expect(await operation).toContain('disabled')
  expect(runtime.execute).not.toHaveBeenCalled()
  expect(runtime.dispose).toHaveBeenCalledOnce()
})
it('does not overwrite corrupt plugin preferences with defaults', async () => {
  const { file, adapter } = await setup()
  await writeFile(file, 'not json')
  const host = new PluginHost(file, { calendar: adapter }); hosts.push(host)
  await expect(host.list()).rejects.toThrow()
  await expect(host.setEnabled('calendar', true)).rejects.toThrow()
  expect(await readFile(file, 'utf8')).toBe('not json')
})
