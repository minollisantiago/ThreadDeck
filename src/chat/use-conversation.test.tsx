// @vitest-environment jsdom
import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { useConversation } from './use-conversation'
import type { PublishedMessage } from '../../shared/chat'

const thread = '100000000000000001'
const message = (id: string, content = id): PublishedMessage => ({ id, channel_id: thread, content, timestamp: '2026-12-01T13:00:00Z', author: { id: 'operator', username: 'operator' }, attachments: [], components: [], embeds: [] })
afterEach(() => { cleanup(); vi.unstubAllGlobals(); vi.useRealTimers() })

async function setup(initialBefore: string | null = null) {
  vi.useFakeTimers()
  let messages = [message('20')], before = initialBefore
  const older = new Map<string, { messages: PublishedMessage[]; before: string | null }>([['20', { messages: [message('10')], before: null }]])
  const fetcher = vi.fn(async (url: string, options?: RequestInit) => {
    if (url.includes('/changes?')) return new Promise<Response>((resolve, reject) => {
      const signal = options?.signal
      const done = () => { clearTimeout(timer); signal?.removeEventListener('abort', abort); resolve(Response.json({ cursor: 'cursor', changes: [], resync: false, stale: false })) }
      const abort = () => { clearTimeout(timer); signal?.removeEventListener('abort', abort); reject(new DOMException('Aborted', 'AbortError')) }
      const timer = setTimeout(done, 20_000)
      signal?.addEventListener('abort', abort, { once: true })
      if (signal?.aborted) abort()
    })
    if (url.includes('?before=')) return Response.json({ ...older.get(url.split('?before=')[1]), cursor: 'cursor', stale: false })
    return Response.json({ messages, before, cursor: 'cursor', stale: false })
  })
  vi.stubGlobal('fetch', fetcher)
  const hook = renderHook(() => useConversation(thread))
  await act(async () => {})
  return { ...hook, fetcher, older, history: (next: PublishedMessage[], nextBefore: string | null = null) => { messages = next; before = nextBefore } }
}

it('recovers a missed Discord message even when the changes feed stays healthy', async () => {
  const { result, history } = await setup()
  expect(result.current.messages.map(m => m.id)).toEqual(['20'])
  history([message('20'), message('30', 'Continued in Discord')])
  await act(() => vi.advanceTimersByTimeAsync(30_000))
  expect(result.current.messages.map(m => m.id)).toEqual(['20', '30'])
  expect(result.current.stale).toBe(false)
})

it.each(['focus', 'online', 'visibilitychange'])('catches up immediately on %s without waiting for a long poll', async event => {
  const { result, history } = await setup()
  history([message('20', 'Edited in Discord'), message('30')])
  await act(async () => { (event === 'visibilitychange' ? document : window).dispatchEvent(new Event(event)) })
  expect(result.current.messages.map(m => m.content)).toEqual(['Edited in Discord', '30'])
  expect(result.current.error).toBe('')
})

it('preserves loaded older history while reconciling edits and deletions in the latest page', async () => {
  const { result, history } = await setup('20')
  history([message('20'), message('30'), message('40')], '20')
  await act(async () => { window.dispatchEvent(new Event('focus')) })
  await act(async () => { await result.current.earlier() })
  expect(result.current.messages.map(m => m.id)).toEqual(['10', '20', '30', '40'])
  history([message('20', 'Edited'), message('40'), message('50')], '20')
  await act(() => vi.advanceTimersByTimeAsync(30_000))
  expect(result.current.messages.map(m => m.id)).toEqual(['10', '20', '40', '50'])
  expect(result.current.messages.find(m => m.id === '20')?.content).toBe('Edited')
  expect(result.current.before).toBeNull()
})

it('removes deleted messages when the full remaining history fits in one page', async () => {
  const { result, history } = await setup()
  history([])
  await act(async () => { window.dispatchEvent(new Event('focus')) })
  expect(result.current.messages).toEqual([])
})

it('pages across a long Discord continuation instead of silently leaving a gap', async () => {
  const { result, history, older } = await setup()
  history([message('50'), message('60')], '50')
  older.set('50', { messages: [message('30'), message('40')], before: '30' })
  older.set('30', { messages: [message('20'), message('25')], before: '20' })
  await act(async () => { window.dispatchEvent(new Event('focus')) })
  expect(result.current.messages.map(m => m.id)).toEqual(['20', '25', '30', '40', '50', '60'])
  expect(result.current.before).toBeNull()
})

it('cleans up polling and reconciliation listeners on unmount', async () => {
  const { fetcher, unmount } = await setup()
  unmount()
  const count = fetcher.mock.calls.length
  await act(async () => { window.dispatchEvent(new Event('focus')); await vi.advanceTimersByTimeAsync(60_000) })
  expect(fetcher).toHaveBeenCalledTimes(count)
})
