import { afterEach, expect, it, vi } from 'vitest'
import type { Snapshot } from '../../shared/model.ts'
import { voiceTools } from './voice.ts'

afterEach(() => { vi.useRealTimers() })
function setup() {
  vi.useFakeTimers()
  const rows = ['100000000000000001','100000000000000002'].map(threadId => ({ id: threadId, title: 'Search', threadId, projectId: '100000000000000000', status: 'working' as const, updatedAt: 1, agentCount: 1, guildId: null }))
  const snapshot: Snapshot = { projects: [{ id: rows[0].projectId, name: 'ThreadDeck', directory: '/', sessions: rows }], health: 'connected', lastSuccessAt: Date.now(), checkedAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null }
  const abort = new AbortController(), display = vi.fn()
  const call = vi.fn(async (route: string, input: Record<string, unknown>): Promise<unknown> => route === 'voice-result' ? { state: 'completed', summary: 'Tests passed' } : { id: input.requestId ?? input.id, state: route === 'operation' ? 'submitted' : 'accepted', threadId: rows[0].threadId, updatedAt: Date.now(), messageIds: [] })
  const run = voiceTools(() => snapshot, { call })(abort.signal, display)
  return { rows, snapshot, display, call, run, abort }
}
it('does not guess a duplicate target or call stale inventory idle', async () => {
  const { run, snapshot, call } = setup()
  expect(await run({ operation: 'send', target: 'Search', text: 'check' }, '', 'a')).toMatchObject({ clarify: true })
  expect(await run({ operation: 'confirm' }, '', 'b')).toHaveProperty('blocked')
  snapshot.health = 'stale'
  expect(await run({ operation: 'active' }, '', 'c')).toEqual({ unavailable: true })
  expect(call).not.toHaveBeenCalled()
})
it('pins the selected session, queues once and announces only its correlated result', async () => {
  const { run, rows, call, display } = setup()
  await run({ operation: 'send', target: 'this', text: 'check' }, rows[0].threadId, 'a')
  await run({ operation: 'confirm' }, rows[1].threadId, 'b')
  await run({ operation: 'confirm' }, rows[1].threadId, 'b')
  expect(call).toHaveBeenCalledOnce()
  expect(call.mock.calls[0][1]).toMatchObject({ threadId: rows[0].threadId, delivery: 'queue' })
  await vi.advanceTimersByTimeAsync(10000)
  expect(display.mock.calls.filter(([v]) => v.announce)).toHaveLength(1)
})
it('rejects pending permissions and cancels tracking at hangup', async () => {
  const { run, snapshot, rows, call, abort } = setup()
  snapshot.projects[0].sessions[0].status = 'permission'
  expect(await run({ operation: 'send', target: 'this', text: 'check' }, rows[0].threadId, 'a')).toHaveProperty('blocked')
  await run({ operation: 'create', project: 'ThreadDeck', text: 'check' }, '', 'b')
  await run({ operation: 'confirm' }, '', 'c')
  abort.abort()
  await vi.advanceTimersByTimeAsync(10000)
  expect(call).toHaveBeenCalledOnce()
})
it('only reconciles a lost response; never resubmits', async () => {
  const { run, call } = setup()
  call.mockRejectedValueOnce(new Error('disconnected'))
  await run({ operation: 'create', project: 'ThreadDeck', text: 'check' }, '', 'a')
  expect(await run({ operation: 'confirm' }, '', 'b')).toMatchObject({ unknown: true })
  await vi.advanceTimersByTimeAsync(10000)
  expect(call.mock.calls.map(([route]) => route)).toEqual(['voice-submit','operation','voice-result'])
})
