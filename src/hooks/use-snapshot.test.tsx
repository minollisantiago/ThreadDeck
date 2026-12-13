// @vitest-environment jsdom
import { act, cleanup, renderHook, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { useSnapshot } from './use-snapshot'
import type { Snapshot } from '../../shared/model'

const snapshot: Snapshot = { projects: [], health: 'connected', checkedAt: 123, lastSuccessAt: 123, attentionAvailable: true, inventoryLimited: false, message: null }
class Stream extends EventTarget {
  static instances: Stream[] = []
  onerror: (() => void) | null = null
  close = vi.fn()
  constructor(readonly url: string) { super(); Stream.instances.push(this) }
  snapshot(data: unknown) { this.dispatchEvent(new MessageEvent('snapshot', { data: JSON.stringify(data) })) }
}
afterEach(() => { cleanup(); delete window.threaddeckDesktop; Stream.instances = []; vi.unstubAllGlobals(); vi.useRealTimers() })
function setup() {
  vi.stubGlobal('EventSource', Stream)
  const fetcher = vi.fn(async () => new Response(JSON.stringify(snapshot)))
  vi.stubGlobal('fetch', fetcher)
  const hook = renderHook(useSnapshot)
  return { ...hook, fetcher, stream: Stream.instances[0] }
}
it('receives validated snapshots without polling and closes on unmount', () => {
  const { result, stream, fetcher, unmount } = setup()
  expect(stream.url).toBe('/api/events')
  act(() => stream.snapshot(snapshot))
  expect(result.current.snapshot).toEqual(snapshot)
  expect(fetcher).not.toHaveBeenCalled()
  act(() => stream.snapshot({ invalid: true }))
  expect(result.current.snapshot).toEqual(snapshot)
  expect(result.current.transportError).toBe(true)
  act(() => stream.snapshot({ ...snapshot, checkedAt: 456 }))
  expect(result.current.transportError).toBe(false)
  unmount(); expect(stream.close).toHaveBeenCalledOnce()
})

it('keeps inventory identity on metadata-only events and changes only the affected session', () => {
  const session = { id: 'one', title: 'First', projectId: 'project', threadId: '100000000000000001', guildId: null, status: 'idle', updatedAt: 100, agentCount: 0, model: { id: 'model', providerID: 'provider' } }
  const inventory = { ...snapshot, projects: [{ id: 'project', name: 'Project', directory: '/fixture', sessions: [session, { ...session, id: 'two', title: 'Second' }] }] }
  const { result, stream } = setup()
  act(() => stream.snapshot(inventory))
  const first = result.current.snapshot!
  act(() => stream.snapshot({ ...inventory, checkedAt: 456, lastSuccessAt: 456 }))
  expect(result.current.snapshot!.projects).toBe(first.projects)
  expect(result.current.snapshot!.lastSuccessAt).toBe(456)
  act(() => stream.snapshot({ ...inventory, projects: [{ ...inventory.projects[0], sessions: [session, { ...session, id: 'two', title: 'Renamed', status: 'working' }] }] }))
  const next = result.current.snapshot!
  expect(next.projects).not.toBe(first.projects)
  expect(next.projects[0].sessions[0]).toBe(first.projects[0].sessions[0])
  expect(next.projects[0].sessions[1].title).toBe('Renamed')
})
it('falls back to HTTP on stream failure and stops polling when SSE recovers', async () => {
  vi.useFakeTimers()
  const { result, stream, fetcher } = setup()
  await act(async () => { stream.onerror?.() })
  expect(result.current.snapshot).toEqual(snapshot)
  const original = result.current.snapshot
  expect(fetcher).toHaveBeenCalledOnce()
  await act(async () => { stream.onerror?.() })
  expect(fetcher).toHaveBeenCalledOnce()
  await act(() => vi.advanceTimersByTimeAsync(30_000))
  expect(fetcher).toHaveBeenCalledTimes(2)
  expect(result.current.snapshot).toBe(original)
  act(() => stream.snapshot({ ...snapshot, checkedAt: 456 }))
  await act(() => vi.advanceTimersByTimeAsync(60_000))
  expect(fetcher).toHaveBeenCalledTimes(2)
})
it('uses HTTP when EventSource is unavailable', async () => {
  vi.stubGlobal('EventSource', undefined)
  const fetcher = vi.fn(async () => new Response(JSON.stringify(snapshot)))
  vi.stubGlobal('fetch', fetcher)
  const { result } = renderHook(useSnapshot)
  await waitFor(() => expect(result.current.snapshot).toEqual(snapshot))
})

it('uses the shared desktop snapshot stream without opening browser connections', () => {
  let publish!: (message: { snapshot?: unknown; error?: boolean }) => void
  const unsubscribe = vi.fn(), fetcher = vi.fn()
  vi.stubGlobal('fetch', fetcher); vi.stubGlobal('EventSource', Stream)
  window.threaddeckDesktop = { control: vi.fn(), onMaximized: () => () => {}, onSnapshot: callback => { publish = callback; return unsubscribe } }
  const { result, unmount } = renderHook(useSnapshot)
  act(() => publish({ snapshot }))
  expect(result.current.snapshot).toEqual(snapshot)
  const original = result.current.snapshot
  expect(Stream.instances).toHaveLength(0)
  expect(fetcher).not.toHaveBeenCalled()
  act(() => publish({ error: true }))
  expect(result.current.transportError).toBe(true)
  act(() => publish({ snapshot: { invalid: true } }))
  expect(result.current.snapshot).toEqual(snapshot)
  act(() => publish({ snapshot }))
  expect(result.current.transportError).toBe(false)
  expect(result.current.snapshot).toBe(original)
  unmount(); expect(unsubscribe).toHaveBeenCalledOnce()
})
