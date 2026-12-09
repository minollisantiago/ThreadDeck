import { createServer, get } from 'node:http'
import type { AddressInfo } from 'node:net'
import { afterEach, expect, it, vi } from 'vitest'
import { apiHandler, type SearchReader } from './http.ts'
import type { Snapshot } from '../shared/model.ts'

const servers: ReturnType<typeof createServer>[] = []
afterEach(async () => { await Promise.all(servers.splice(0).map(s => new Promise<void>(resolve => s.close(() => resolve())))) })
async function setup(search?: SearchReader) {
  const snapshot: Snapshot = { projects: [], health: 'disconnected', checkedAt: 0, lastSuccessAt: null, attentionAvailable: false, inventoryLimited: false, message: null }
  const server = createServer()
  servers.push(server)
  await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve))
  const port = (server.address() as AddressInfo).port
  const listeners = new Set<(next: Snapshot) => void>()
  server.on('request', apiHandler({ read: () => snapshot, subscribe: listener => {
    listeners.add(listener)
    return () => { listeners.delete(listener) }
  } }, port, search))
  Object.assign(server, { listeners })
  return `http://127.0.0.1:${port}`
}
it('serves only the sanitized snapshot, without caching', async () => {
  const base = await setup(), response = await fetch(`${base}/api/snapshot`)
  expect(response.status).toBe(200)
  expect(response.headers.get('cache-control')).toBe('no-store')
  expect((await response.json()).health).toBe('disconnected')
})
it('rejects mutation requests', async () => {
  expect((await fetch(`${await setup()}/api/snapshot`, { method: 'POST' })).status).toBe(405)
})
it('serves encoded history queries with the same local-only, read-only protections', async () => {
  const search = vi.fn().mockReturnValue({ hits: [], indexed: 400, indexing: false, error: null })
  const base = await setup({ search })
  const response = await fetch(`${base}/api/search?q=electron%20loading`)
  expect(response.status).toBe(200)
  expect((await response.json()).indexed).toBe(400)
  expect(search).toHaveBeenCalledWith('electron loading', expect.any(AbortSignal))
  expect((await fetch(`${base}/api/search?q=secret`, { headers: { Origin: 'https://untrusted.example' } })).status).toBe(403)
  expect((await fetch(`${base}/api/search`, { method: 'POST' })).status).toBe(405)
  expect(search).toHaveBeenCalledTimes(1)
})
it('rejects cross-origin requests and DNS-rebinding hosts', async () => {
  const base = await setup()
  expect((await fetch(`${base}/api/snapshot`, { headers: { Origin: 'https://untrusted.example' } })).status).toBe(403)
  const status = await new Promise<number | undefined>((resolve, reject) => {
    get(`${base}/api/snapshot`, { headers: { Host: 'untrusted.example' } }, response => {
      response.resume(); resolve(response.statusCode)
    }).on('error', reject)
  })
  expect(status).toBe(403)
})

it('streams the current snapshot immediately and subsequent updates, then unsubscribes', async () => {
  const base = await setup()
  const controller = new AbortController()
  const response = await fetch(`${base}/api/events`, { signal: controller.signal })
  expect(response.headers.get('content-type')).toBe('text/event-stream')
  expect(response.headers.get('cache-control')).toBe('no-store')
  const reader = response.body!.getReader(), decoder = new TextDecoder()
  const first = decoder.decode((await reader.read()).value)
  expect(first).toContain('event: snapshot\ndata: ')
  expect(first).toContain('"health":"disconnected"')
  const server = servers.at(-1)! as typeof servers[number] & { listeners: Set<(next: Snapshot) => void> }
  expect(server.listeners.size).toBe(1)
  for (const listener of server.listeners) listener({ projects: [], health: 'connected', checkedAt: 123, lastSuccessAt: 123, attentionAvailable: true, inventoryLimited: false, message: null })
  expect(decoder.decode((await reader.read()).value)).toContain('"checkedAt":123')
  controller.abort()
  await vi.waitFor(() => expect(server.listeners.size).toBe(0))
})

it('protects the event stream against cross-origin access and mutations', async () => {
  const base = await setup()
  expect((await fetch(`${base}/api/events`, { headers: { Origin: 'https://untrusted.example' } })).status).toBe(403)
  expect((await fetch(`${base}/api/events`, { method: 'POST' })).status).toBe(405)
})

it('awaits worker search without blocking unrelated snapshot requests', async () => {
  let complete!: (value: { hits: []; indexed: number; indexing: boolean; error: null }) => void
  const search = vi.fn(() => new Promise<{ hits: []; indexed: number; indexing: boolean; error: null }>(resolve => { complete = resolve }))
  const base = await setup({ search })
  const pending = fetch(`${base}/api/search?q=queued`)
  await vi.waitFor(() => expect(search).toHaveBeenCalledOnce())
  expect((await fetch(`${base}/api/snapshot`)).status).toBe(200)
  complete({ hits: [], indexed: 123, indexing: false, error: null })
  const response = await pending
  expect(response.status).toBe(200)
  expect((await response.json()).indexed).toBe(123)
})

it('sanitizes async worker failures and cancels disconnected searches', async () => {
  const base = await setup({ search: async () => { throw new Error('private database path') } })
  const failed = await fetch(`${base}/api/search`)
  expect(failed.status).toBe(503)
  expect(await failed.json()).toEqual({ error: 'Search unavailable' })
  let cancelled = false
  let received!: () => void
  const ready = new Promise<void>(resolve => { received = resolve })
  const waiting = await setup({ search: (_query, signal) => new Promise((_resolve, reject) => {
    signal!.addEventListener('abort', () => { cancelled = true; reject(new Error('cancelled')) })
    received()
  }) })
  const controller = new AbortController()
  const request = fetch(`${waiting}/api/search`, { signal: controller.signal }).catch(() => {})
  await ready
  controller.abort(); await request
  await vi.waitFor(() => expect(cancelled).toBe(true))
})
