// @vitest-environment jsdom
import { afterEach, expect, it, vi } from 'vitest'
import { z } from 'zod'
import { chatRequest } from './api'

afterEach(() => { delete window.threaddeckDesktop; vi.unstubAllGlobals() })
const route = 'threads/100000000000000001/changes?cursor=cursor%3A%26%3F'
function desktop() {
  const conversationChanges = vi.fn<(id: number, threadId: string, cursor: string) => Promise<{ status: number; body: unknown }>>(async () => ({ status: 200, body: { ready: true } }))
  const cancelConversationChanges = vi.fn()
  window.threaddeckDesktop = { control: vi.fn(), onMaximized: () => () => {}, conversationChanges, cancelConversationChanges }
  return { conversationChanges, cancelConversationChanges }
}

it('routes only desktop live reads through native networking and validates responses', async () => {
  const { conversationChanges } = desktop(), fetcher = vi.fn()
  vi.stubGlobal('fetch', fetcher)
  expect(await chatRequest(route, z.object({ ready: z.boolean() }))).toEqual({ ready: true })
  expect(conversationChanges).toHaveBeenCalledWith(expect.any(Number), '100000000000000001', 'cursor:&?')
  expect(fetcher).not.toHaveBeenCalled()
  await expect(chatRequest(route, z.object({ missing: z.string() }))).rejects.toThrow()
  conversationChanges.mockResolvedValueOnce({ status: 503, body: { code: 'unavailable', error: 'Offline' } })
  await expect(chatRequest(route, z.unknown())).rejects.toThrow('Offline')
})

it('cancels native long polls and never dispatches already aborted reads', async () => {
  const { conversationChanges, cancelConversationChanges } = desktop()
  const abort = new AbortController()
  let complete!: (value: { status: number; body: { ready: boolean } }) => void
  conversationChanges.mockImplementationOnce(() => new Promise(resolve => { complete = resolve }))
  const pending = chatRequest(route, z.unknown(), { signal: abort.signal })
  abort.abort()
  expect(cancelConversationChanges).toHaveBeenCalledWith(conversationChanges.mock.calls[0][0])
  complete({ status: 200, body: { ready: true } })
  await expect(pending).rejects.toMatchObject({ name: 'AbortError' })
  await expect(chatRequest(route, z.unknown(), { signal: abort.signal })).rejects.toMatchObject({ name: 'AbortError' })
  expect(conversationChanges).toHaveBeenCalledOnce()
})

it('keeps browser reads and prompt submissions on the existing HTTP path', async () => {
  const fetcher = vi.fn(async () => new Response(JSON.stringify({ ready: true })))
  vi.stubGlobal('fetch', fetcher)
  await chatRequest(route, z.unknown())
  const { conversationChanges } = desktop()
  await chatRequest('submit', z.unknown(), { method: 'POST', body: '{}' })
  expect(fetcher).toHaveBeenCalledTimes(2)
  expect(conversationChanges).not.toHaveBeenCalled()
})
