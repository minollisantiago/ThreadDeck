import { createServer, type Server } from 'node:http'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { afterEach, expect, it, vi } from 'vitest'
import { PluginHost } from './host.ts'
import { pluginHandler } from './http.ts'

const cleanup: Array<() => Promise<unknown>> = []
afterEach(async () => { for (const close of cleanup.splice(0).reverse()) await close() })
async function setup() {
  const directory = await mkdtemp(path.join(tmpdir(), 'threaddeck-plugin-http-'))
  cleanup.push(() => rm(directory, { recursive: true, force: true }))
  const runtime = { execute: vi.fn(async () => ({ report: null, refreshing: false, error: null })), dispose: vi.fn(async () => {}) }
  const adapter = { inspect: async () => ({ available: true, reason: null, timezone: 'UTC' }), load: async () => runtime }
  const host = new PluginHost(path.join(directory, 'plugins.json'), { calendar: adapter, voice: adapter })
  cleanup.push(() => host.dispose())
  let handler: ReturnType<typeof pluginHandler>
  const server: Server = createServer((request, response) => { if (!handler(request, response)) response.writeHead(404).end() })
  await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve))
  const port = (server.address() as { port: number }).port
  handler = pluginHandler(port, host)
  cleanup.push(() => new Promise<void>(resolve => { server.closeAllConnections(); server.close(() => resolve()) }))
  const url = `http://127.0.0.1:${port}`
  const post = (route: string, value: unknown, headers: Record<string, string> = {}) => fetch(`${url}/api/plugins${route}`, { method: 'POST', headers: { 'Content-Type': 'application/json', ...headers }, body: JSON.stringify(value) })
  return { url, post, runtime }
}
it('negotiates opt-in Voice and tears down only on disable', async () => {
  const { url, post, runtime } = await setup()
  expect((await (await fetch(`${url}/api/plugins`)).json()).plugins).toHaveLength(1)
  expect((await (await fetch(`${url}/api/plugins?v=2`)).json()).plugins[1]).toMatchObject({ id: 'voice', enabled: false })
  expect((await post('/voice/connect', {})).status).toBe(409)
  await post('', { id: 'voice', enabled: true })
  expect(runtime.execute).not.toHaveBeenCalled()
  expect((await post('/voice/connect', {})).status).toBe(200)
  await post('', { id: 'voice', enabled: false })
  expect(runtime.dispose).toHaveBeenCalledOnce()
})
it('shares persistent enablement and enforces it on every backend operation', async () => {
  const { url, post, runtime } = await setup()
  expect((await (await fetch(`${url}/api/plugins`)).json()).plugins[0].enabled).toBe(false)
  expect((await post('/calendar/read', {})).status).toBe(409)
  expect((await post('', { id: 'calendar', enabled: true })).status).toBe(200)
  expect((await post('/calendar/read', {})).status).toBe(200)
  expect(runtime.execute).toHaveBeenCalledWith('read', {})
  await post('', { id: 'calendar', enabled: false })
  expect(runtime.dispose).toHaveBeenCalledOnce()
  expect((await post('/calendar/read', {})).status).toBe(409)
})
it('rejects cross-origin, cross-site, non-JSON, oversized and malformed requests', async () => {
  const { url, post, runtime } = await setup()
  expect((await post('', { id: 'calendar', enabled: true }, { Origin: 'https://evil.example' })).status).toBe(403)
  expect((await post('', { id: 'calendar', enabled: true }, { 'Sec-Fetch-Site': 'cross-site' })).status).toBe(403)
  expect((await post('', {}, { 'Content-Type': 'text/plain' })).status).toBe(415)
  expect((await post('', { value: 'x'.repeat(70_000) })).status).toBe(413)
  expect((await post('', { id: 'unknown', enabled: true })).status).toBe(400)
  expect((await fetch(`${url}/api/plugins`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{' })).status).toBe(400)
  expect((await fetch(`${url}/api/plugins/calendar/read`)).status).toBe(405)
  expect(runtime.execute).not.toHaveBeenCalled()
})
