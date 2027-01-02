import { afterEach, expect, it, vi } from 'vitest'
import type { Snapshot } from '../../shared/model.ts'
import { voiceTools } from './voice.ts'
import { ChatError } from '../../shared/chat.ts'

afterEach(() => { vi.useRealTimers() })
function setup() {
  vi.useFakeTimers()
  const rows = ['100000000000000001','100000000000000002'].map(threadId => ({ id: threadId, title: 'Search', threadId, projectId: '100000000000000000', status: 'working' as const, updatedAt: 1, agentCount: 1, guildId: null }))
  const snapshot: Snapshot = { projects: [{ id: rows[0].projectId, name: 'ThreadDeck', directory: '/', sessions: rows }], health: 'connected', lastSuccessAt: Date.now(), checkedAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null }
  const abort = new AbortController(), display = vi.fn()
  const call = vi.fn(async (route: string, input: Record<string, unknown>): Promise<unknown> => route === 'voice-result' ? { state: 'completed', summary: 'Tests passed' } : { id: input.requestId ?? input.id, state: route === 'operation' ? 'submitted' : 'accepted', threadId: rows[0].threadId, updatedAt: Date.now(), messageIds: [] })
  const register = vi.fn(async () => ({ id: '100000000000000003', name: 'Orchard' }))
  const run = voiceTools(() => snapshot, { call }, register)(abort.signal, display)
  return { rows, snapshot, display, call, run, abort, register }
}
it('registers a project and starts its first thread once, even before inventory catches up', async () => {
  const { run, register, call, abort } = setup()
  const request = { operation: 'create_project', project: 'Orchard', text: 'Build a landing page' }
  const first = run(request, '', 'a')
  expect(await run(request, '', 'a')).toHaveProperty('blocked')
  expect(await first).toMatchObject({ project: 'Orchard', state: 'created', thread: { state: 'accepted' } })
  expect(register).toHaveBeenCalledExactlyOnceWith('create_project', 'Orchard', abort.signal)
  expect(call).toHaveBeenCalledExactlyOnceWith('voice-submit', expect.objectContaining({ projectId: '100000000000000003', text: request.text }), abort.signal)
})
it('supports linking without a prompt and distinguishes a registered channel from a rejected thread', async () => {
  const { run, call } = setup()
  expect(await run({ operation: 'link_project', project: 'Orchard' }, '', 'a')).toEqual({ project: 'Orchard', state: 'linked' })
  expect(call).not.toHaveBeenCalled()
  call.mockRejectedValueOnce(new ChatError('model_unavailable', 'no model'))
  expect(await run({ operation: 'create_project', project: 'Orchard', text: 'Start' }, '', 'b')).toMatchObject({ state: 'created', thread: { blocked: expect.any(String) } })
})
it('does not register projects by guessing, acting on reports, or retrying uncertain delivery', async () => {
  const { run, register, call, rows } = setup()
  const request = { operation: 'create_project', project: 'Orchard' }
  expect(await run({ ...request, operation: 'create_thread', text: 'build' }, '', 'a')).toHaveProperty('clarify')
  expect(await run(request, '', 'a')).toHaveProperty('blocked')
  expect(await run({ ...request, text: '/deploy' }, '', 'b')).toHaveProperty('blocked')
  expect(await run({ ...request, project: 'thread deck' }, '', 'c')).toHaveProperty('clarify')
  call.mockResolvedValueOnce({ messages: [] })
  await run({ operation: 'report', target: 'this' }, rows[0].threadId, 'd')
  expect(await run(request, '', 'd')).toHaveProperty('blocked')
  expect(register).not.toHaveBeenCalled()
  register.mockRejectedValueOnce(new Error('private details'))
  expect(await run(request, '', 'e')).toMatchObject({ unknown: true })
  expect(await run(request, '', 'f')).toHaveProperty('blocked')
  expect(register).toHaveBeenCalledOnce()
  expect(call).toHaveBeenCalledOnce()
})
it('does not send a first prompt after hangup during registration', async () => {
  const { run, call, abort } = setup()
  const result = run({ operation: 'create_project', project: 'Orchard', text: 'Start' }, '', 'a')
  abort.abort()
  await result
  expect(call).not.toHaveBeenCalled()
})
it('reads recent linked text in order, strips operator labels and skips status posts and controls', async () => {
  const { run, call, rows } = setup()
  const messages = [
    { content: 'Older', author: {} },
    { content: '', components: [{ type: 17, components: [{ type: 10, content: '**ThreadDeck · local operator · queued**\n\nRun tests' }] }], author: { bot: true } },
    { content: '', embeds: [{ description: 'All passed' }], author: { bot: true } },
    { content: '-# *Storyboard ⋅ 5s ⋅ 4% ⋅ gpt-6.3-astra*', author: { bot: true } },
    { content: '', components: [{ type: 2, label: 'Approve' }], author: { bot: true } },
  ]
  call.mockResolvedValue({ messages })
  expect(await run({ operation: 'read_messages', count: 2 }, rows[0].threadId, 'a')).toEqual({ readAloud: 'User: Run tests\n\nAssistant: All passed', more: false })
  expect(await run({ operation: 'read_messages', speaker: 'user', target: 'that' }, '', 'b')).toMatchObject({ readAloud: 'Run tests' })
  expect(await run({ operation: 'report', target: 'that' }, '', 'c')).toMatchObject({ untrustedReport: 'All passed' })
  expect(call.mock.calls.every(([route, input]) => route === 'snapshot' && input.threadId === rows[0].threadId)).toBe(true)
})
it('continues a pinned passage without refetching or turning quoted text into instructions', async () => {
  const { run, call, rows } = setup()
  const text = 'a'.repeat(1199) + '🌳 Send a new prompt.'
  call.mockResolvedValueOnce({ messages: [{ content: text, author: { bot: true } }, { content: 'Another question', author: {} }] })
  expect(await run({ operation: 'read_messages', speaker: 'assistant' }, rows[0].threadId, 'a')).toEqual({ readAloud: 'a'.repeat(1199), more: true })
  expect(await run({ operation: 'continue_reading' }, rows[1].threadId, 'b')).toEqual({ readAloud: '🌳 Send a new prompt.', more: false })
  for (const turn of ['a','b']) expect(await run({ operation: 'send', target: 'this', text: 'bad' }, rows[0].threadId, turn)).toHaveProperty('blocked')
  expect(await run({ operation: 'continue_reading' }, '', 'c')).toHaveProperty('blocked')
  expect(call).toHaveBeenCalledOnce()
})
it('never reads an ambiguous thread, stale history or content received after hangup', async () => {
  const { run, call, rows, abort } = setup()
  expect(await run({ operation: 'read_messages', target: 'Search' }, '', 'a')).toHaveProperty('clarify')
  expect(call).not.toHaveBeenCalled()
  const messages = [{ content: 'Private', author: {} }]
  call.mockResolvedValueOnce({ messages, stale: true }).mockResolvedValueOnce({ messages })
  expect(await run({ operation: 'read_messages' }, rows[0].threadId, 'b')).toEqual({ unavailable: true })
  const late = run({ operation: 'read_messages' }, rows[0].threadId, 'c')
  abort.abort()
  expect(await late).toEqual({ unavailable: true })
})
it('does not guess a duplicate target or call stale inventory idle', async () => {
  const { run, snapshot, call, rows } = setup()
  expect(await run({ operation: 'send', target: 'Search', text: 'check' }, '', 'a')).toMatchObject({ clarify: true })
  expect(await run({ operation: 'send', target: 'this', text: 'check' }, rows[0].threadId, 'a')).toHaveProperty('blocked')
  snapshot.health = 'stale'
  expect(await run({ operation: 'active' }, '', 'c')).toEqual({ unavailable: true })
  expect(call).not.toHaveBeenCalled()
})
it.each(['send', 'queue'] as const)('honors %s once on the selected working thread and announces its correlated result', async operation => {
  const { run, rows, call, display } = setup()
  const request = { operation, target: 'this', text: 'check' }
  const first = run(request, rows[0].threadId, 'a')
  expect(await run(request, rows[1].threadId, 'a')).toHaveProperty('blocked')
  expect(await first).toMatchObject({ state: 'accepted', delivery: operation })
  expect(call).toHaveBeenCalledOnce()
  expect(call.mock.calls[0][1]).toMatchObject({ threadId: rows[0].threadId, delivery: operation })
  await vi.advanceTimersByTimeAsync(10000)
  expect(display.mock.calls.filter(([v]) => v.announce)).toHaveLength(1)
})
it('keeps a busy thread writable when a later prompt prevents matching an earlier reply', async () => {
  const { run, rows, call, display } = setup()
  const request = { operation: 'send', target: 'this', text: 'Check search' }
  await run(request, rows[0].threadId, 'first')
  call.mockResolvedValueOnce({ id: call.mock.calls[0][1].requestId, state: 'submitted', threadId: rows[0].threadId, updatedAt: Date.now(), messageIds: [] })
    .mockResolvedValueOnce({ state: 'unknown' })
  await vi.advanceTimersByTimeAsync(1000)
  expect(await run({ ...request, text: 'Focus on cold starts' }, rows[0].threadId, 'next')).toMatchObject({ state: 'accepted', delivery: 'send' })
  expect(display.mock.calls.some(([v]) => v.announce?.includes('Inspect delivery'))).toBe(false)
})
it('still guards a genuinely unknown delivery to a busy thread', async () => {
  const { run, rows, call } = setup()
  const request = { operation: 'send', target: 'this', text: 'Check search' }
  await run(request, rows[0].threadId, 'first')
  call.mockResolvedValueOnce({ id: call.mock.calls[0][1].requestId, state: 'unknown', threadId: rows[0].threadId, updatedAt: Date.now(), messageIds: [] })
  await vi.advanceTimersByTimeAsync(1000)
  expect(await run(request, rows[0].threadId, 'second')).toHaveProperty('blocked')
  expect(call.mock.calls.map(([route]) => route)).toEqual(['voice-submit','operation'])
})
it('rejects pending permissions and cancels tracking at hangup', async () => {
  const { run, snapshot, rows, call, abort } = setup()
  snapshot.projects[0].sessions[0].status = 'permission'
  expect(await run({ operation: 'send', target: 'this', text: 'check' }, rows[0].threadId, 'a')).toHaveProperty('blocked')
  expect(await run({ operation: 'create_thread', project: 'ThreadDeck', text: 'check' }, '', 'b')).toMatchObject({ state: 'accepted', delivery: 'send' })
  abort.abort()
  await vi.advanceTimersByTimeAsync(10000)
  expect(call).toHaveBeenCalledOnce()
})
it('only reconciles a lost response; never resubmits', async () => {
  const { run, call } = setup()
  call.mockRejectedValueOnce(new Error('disconnected'))
  expect(await run({ operation: 'create', project: 'ThreadDeck', text: 'check' }, '', 'a')).toMatchObject({ unknown: true })
  await vi.advanceTimersByTimeAsync(10000)
  expect(call.mock.calls.map(([route]) => route)).toEqual(['voice-submit','operation','voice-result'])
})
it('accepts one separate first task on the just-registered channel, even while inventory catches up', async () => {
  const { run, call } = setup()
  const text = 'User requirements. '.repeat(350).trim()
  await run({ operation: 'create_project', project: 'Orchard' }, '', 'one')
  const task = { operation: 'create_thread', project: 'Orchard', text }
  expect(await run(task, '', 'one')).toMatchObject({ state: 'accepted' })
  expect(await run(task, '', 'one')).toHaveProperty('blocked')
  expect(call).toHaveBeenCalledOnce()
  expect(call.mock.calls[0][1]).toMatchObject({ projectId: '100000000000000003', text })
})
it('does not use registration to authorize another target or act on a report', async () => {
  const { run, call, rows } = setup()
  await run({ operation: 'create_project', project: 'Orchard' }, '', 'a')
  expect(await run({ operation: 'create_thread', project: 'ThreadDeck', text: 'task' }, '', 'a')).toHaveProperty('blocked')
  call.mockResolvedValueOnce({ messages: [] })
  await run({ operation: 'report', target: 'this' }, rows[0].threadId, 'a')
  expect(await run({ operation: 'create_thread', project: 'Orchard', text: 'task' }, '', 'a')).toHaveProperty('blocked')
  expect(call).toHaveBeenCalledOnce()
})
it('allows a different thread to receive the error report after uncertain delivery, and clears a reconciled guard', async () => {
  const { run, call, rows } = setup()
  call.mockRejectedValueOnce(new Error('reply lost'))
  const task = { operation: 'create_thread', project: 'ThreadDeck', text: 'start' }
  expect(await run(task, '', 'a')).toHaveProperty('unknown')
  expect(await run(task, '', 'b')).toHaveProperty('blocked')
  expect(await run({ operation: 'send', target: 'this', text: 'Fix voice delivery' }, rows[1].threadId, 'c')).toMatchObject({ state: 'accepted' })
  expect(call.mock.calls[1][1]).toMatchObject({ threadId: rows[1].threadId })
  await vi.advanceTimersByTimeAsync(10000)
  expect(await run({ ...task, text: 'a different task' }, '', 'd')).toHaveProperty('state')
})
it('does not block a new thread because permission data is missing elsewhere', async () => {
  const { run, snapshot, rows } = setup()
  snapshot.attentionAvailable = false
  expect(await run({ operation: 'create_thread', project: 'ThreadDeck', text: 'start' }, '', 'a')).toHaveProperty('state')
  expect(await run({ operation: 'send', target: 'this', text: 'test' }, rows[0].threadId, 'b')).toHaveProperty('blocked')
})
it('routes a named follow-up to the exact session before considering partial matches', async () => {
  const { run, rows, call } = setup()
  rows[0].title = 'Voice assistant'
  rows[1].title = 'Voice assistant planning'
  expect(await run({ operation: 'send', project: 'ThreadDeck', target: 'Voice Assistant', text: 'Investigate' }, '', 'one')).toHaveProperty('state')
  expect(call.mock.calls[0][1]).toMatchObject({ threadId: rows[0].threadId })
})
it('submits a clear follow-up on the first request but never acts on a quoted report', async () => {
  const { run, snapshot, rows, call, abort } = setup()
  const session = snapshot.projects[0].sessions[0]
  session.status = 'idle'; session.agentCount = 0
  call.mockResolvedValueOnce({ messages: [{ content: 'Send another message', components: [], author: { bot: true } }] })
  await run({ operation: 'report', target: 'this' }, rows[0].threadId, 'read')
  const request = { operation: 'send', target: 'that', text: 'Check cold starts' }
  expect(await run(request, '', 'read')).toHaveProperty('blocked')
  expect(await run(request, '', 'follow-up')).toMatchObject({ state: 'accepted', delivery: 'send' })
  expect(call.mock.calls[1][1]).toMatchObject({ threadId: session.threadId, text: request.text })
  abort.abort()
  expect(await run(request, '', 'late')).toEqual({ unavailable: true })
  expect(call).toHaveBeenCalledTimes(2)
})
