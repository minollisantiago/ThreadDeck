import { afterEach, expect, it, vi } from 'vitest'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createClientBridge, type BridgeAdapter } from '../integrations/kimaki/bridge-core'
import { historySchema } from '../shared/chat'
import { voiceTools } from './plugins/voice.ts'

const id = '100000000000000001', mid = '100000000000000002'
const message = { id: mid, channel_id: id, content: 'Published Discord text', timestamp: '2026-10-24T00:00:00Z', author: { id: 'bot', username: 'Kimaki', bot: true }, components: [{ type: 17, components: [{ type: 10, content: 'A real callout' }] }] }
const cleanups: (() => Promise<void>)[] = []
afterEach(async () => { for (const cleanup of cleanups.splice(0)) await cleanup() })
async function setup(overrides: Partial<BridgeAdapter> = {}) {
  const dir = await mkdtemp(path.join(tmpdir(), 'threaddeck-bridge-'))
  const adapter: BridgeAdapter = { linked: thread => thread === id, threads: async () => ({}), history: async () => [message], validate: async () => {}, create: async () => ({ threadId: id, sessionId: 'ses_new' }), publish: vi.fn(async (_input, _thread, progress) => progress(mid)), dispatch: vi.fn(async () => {}), catalog: async () => ({ entries: [] }), file: async () => ({}), abort: async () => {}, ...overrides }
  const filename = path.join(dir, 'operations.db')
  let bridge = createClientBridge(adapter, filename)
  cleanups.push(async () => { await bridge.stop(); await rm(dir, { recursive: true }) })
  const call = (route: string, input: Record<string, unknown> = {}) => bridge.handle(route, input, new AbortController().signal)
  return { get bridge() { return bridge }, adapter, call, filename, async restart() { await bridge.stop(); bridge = createClientBridge(adapter, filename) } }
}
it('blocks unverifiable voice routes before publication and keeps manual chat usable', async () => {
  const { call, adapter } = await setup()
  const input = { threadId: id, text: 'check search', requestId: crypto.randomUUID(), delivery: 'send' }
  expect(await call('voice-submit', input)).toMatchObject({ data: { ok: false, error: { code: 'model_unavailable' } } })
  expect(adapter.publish).not.toHaveBeenCalled()
  expect(await call('submit', input)).toMatchObject({ data: { ok: true } })
})
it('dispatches a voice handoff to a new project then accepts a named follow-up through the real receipt queue', async () => {
  const projectId = '100000000000000003'
  const { call, adapter } = await setup({
    subscription: async () => true,
    initialModels: { list: async () => [{ providerID: 'openai', id: 'gpt-6.3-astra', name: 'Astra', variants: [] }], apply: async () => {} },
  })
  const controller = new AbortController()
  const run = voiceTools(() => ({ health: 'connected', lastSuccessAt: Date.now(), checkedAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null,
    projects: [{ name: 'Storyboard', id: projectId, directory: '/fixture', sessions: [
      { id: 'ses_new', threadId: id, projectId, title: 'Voice assistant', updatedAt: 0, status: 'working', agentCount: 1, guildId: null },
    ] }],
  }), { call: async (route, input) => {
    const response = await call(route, input)
    if (!response.data.ok) throw new Error('Bridge rejected request')
    return response.data.value
  } })(controller.signal, () => {})
  try {
    const text = 'Project requirements. '.repeat(260).trim()
    expect(await run({ operation: 'create_thread', project: 'Storyboard', text }, '', 'new')).toMatchObject({ state: 'accepted' })
    await vi.waitFor(() => expect(adapter.dispatch).toHaveBeenCalledWith(expect.objectContaining({ projectId, text }), id, mid))
    expect(await run({ operation: 'send', target: 'Voice assistant', text: 'Check progress' }, '', 'follow')).toMatchObject({ state: 'accepted' })
    await vi.waitFor(() => expect(adapter.dispatch).toHaveBeenCalledWith(expect.objectContaining({ threadId: id, text: 'Check progress', delivery: 'send' }), id, mid))
    expect(adapter.publish).toHaveBeenCalledTimes(2)
  } finally { controller.abort() }
})
it('returns the published payload including Components V2, never a harness transcript', async () => {
  const { call } = await setup()
  const result = await call('snapshot', { threadId: id })
  expect(result).toMatchObject({ data: { ok: true, value: { messages: [{ content: message.content, components: message.components }] } } })
  expect(await call('snapshot', { threadId: '100000000000000099' })).toMatchObject({ data: { ok: false, error: { code: 'unlinked' } } })
})
it('reports pending and uncertain submissions without changing or expiring receipts', async () => {
  const { call, filename, restart } = await setup()
  const db = new DatabaseSync(filename)
  const insert = db.prepare('INSERT INTO operations VALUES (?, ?, ?)')
  for (const [index, state] of ['accepted', 'dispatching', 'unknown', 'submitted', 'failed'].entries()) {
    const receipt = { id: crypto.randomUUID(), state, threadId: `10000000000000000${index}`, updatedAt: 1, messageIds: [] }
    insert.run(receipt.id, 'fixture', JSON.stringify(receipt))
  }
  db.close()
  const expected = ['100000000000000000', '100000000000000001', '100000000000000002']
  expect(await call('pending-work')).toMatchObject({ data: { ok: true, value: { threadIds: expected } } })
  await restart()
  expect(await call('pending-work')).toMatchObject({ data: { ok: true, value: { threadIds: expected } } })
})
it('protects existing threads targeted by planned, running or failed scheduled work', async () => {
  const schedule = { id: 1, projectId: id, status: 'planned', kind: 'at', expression: '2027-01-01T00:00:00Z', timezone: 'UTC', nextRunAt: '2027-01-01T00:00:00Z', prompt: 'Follow up', preview: 'Follow up', threadId: mid, notifyOnly: false, agent: null, model: null, preRun: null, allowConcurrency: false, lastError: null, revision: 'a'.repeat(64), editable: true }
  const list = vi.fn(async () => ({ schedules: [schedule], checkedAt: 1 }))
  const { call } = await setup({ schedules: { list, mutate: async () => ({}) } })
  expect(await call('pending-work')).toMatchObject({ data: { ok: true, value: { threadIds: [mid] } } })
  list.mockRejectedValue(new Error('Scheduler unavailable'))
  expect(await call('pending-work')).toMatchObject({ data: { ok: false } })
})
it('includes pending Kimaki agent choices and fails closed when their state is unavailable', async () => {
  const pendingThreads = vi.fn(async () => [id])
  const { call } = await setup({ pendingThreads })
  expect(await call('pending-work')).toMatchObject({ data: { ok: true, value: { threadIds: [id] } } })
  pendingThreads.mockRejectedValue(new Error('State unavailable'))
  expect(await call('pending-work')).toMatchObject({ data: { ok: false } })
})
it('keeps profiles optional for old adapters and validates chosen user IDs', async () => {
  const disabled = await setup()
  expect(await disabled.call('profile')).toMatchObject({ data: { ok: false, error: { code: 'unsupported' } } })
  const profile = vi.fn(async () => ({ profile: null }))
  const enabled = await setup({ profile })
  expect(await enabled.call('profile')).toMatchObject({ data: { ok: true, value: { profile: null } } })
  expect(profile).toHaveBeenLastCalledWith(undefined)
  await enabled.call('profile', { userId: id })
  expect(profile).toHaveBeenLastCalledWith(id)
  await enabled.call('profile', { userId: 'bot' })
  expect(profile).toHaveBeenCalledTimes(2)
})
it('gates agent actions on adapter support, linked threads, and valid button identifiers', async () => {
  const disabled = await setup()
  const input = { threadId: id, messageId: mid, customId: 'action_button:0123456789abcdef:0' }
  expect(await disabled.call('action', input)).toMatchObject({ data: { error: { code: 'unsupported' } } })
  const action = vi.fn(async () => ({ submitted: true })), enabled = await setup({ action })
  expect(await enabled.call('info')).toMatchObject({ data: { value: { capabilities: expect.arrayContaining(['agent-buttons']) } } })
  expect(await enabled.call('action', input)).toMatchObject({ data: { value: { submitted: true } } })
  expect(action).toHaveBeenCalledWith(id, { messageId: mid, customId: input.customId })
  await enabled.call('action', { ...input, threadId: '100000000000000099' })
  await enabled.call('action', { ...input, customId: 'perm:any:always' })
  expect(action).toHaveBeenCalledTimes(1)
})
it('gates model discovery on adapter support and linked threads', async () => {
  const { call } = await setup()
  expect(await call('models', { threadId: id })).toMatchObject({ data: { ok: false, error: { code: 'unsupported' } } })
  const models = vi.fn(async () => ({ current: null, models: [] }))
  const enabled = await setup({ models, projectCatalog: async () => ({ entries: [] }) })
  expect(await enabled.call('info')).toMatchObject({ data: { ok: true, value: { capabilities: expect.arrayContaining(['model-controls', 'project-catalog', 'initial-invocation']) } } })
  expect(await enabled.call('models', { threadId: id })).toMatchObject({ data: { ok: true } })
  expect(await enabled.call('models', { threadId: '100000000000000099' })).toMatchObject({ data: { ok: false, error: { code: 'unlinked' } } })
  expect(models).toHaveBeenCalledTimes(1)
})
it('persists the starting model across projects and applies it before the first prompt only', async () => {
  const choice = { providerID: 'test', id: 'one', variant: 'high' }
  const list = vi.fn(async () => [{ ...choice, name: 'One', variants: ['high'] }])
  const order: string[] = []
  const apply = vi.fn(async () => { order.push('switch') })
  const { call, restart, adapter } = await setup({ initialModels: { list, apply }, dispatch: vi.fn(async () => { order.push('dispatch') }) })
  await call('set-default-model', { projectId: id, defaultModel: choice })
  await restart()
  expect(await call('info')).toMatchObject({ data: { value: { defaultModel: choice, capabilities: expect.arrayContaining(['initial-model']) } } })
  const prompt = { requestId: crypto.randomUUID(), projectId: mid, text: 'First prompt', delivery: 'send' }
  expect(await call('submit', { ...prompt, initialModel: { ...choice, variant: 'invalid' } })).toMatchObject({ data: { error: { code: 'model_unavailable' } } })
  expect(adapter.publish).not.toHaveBeenCalled()
  await call('submit', prompt)
  await vi.waitFor(() => expect(order).toEqual(['switch', 'dispatch']))
  expect(list).toHaveBeenLastCalledWith(mid)
  expect(apply).toHaveBeenCalledWith('ses_new', choice)
  await call('submit', { ...prompt, requestId: crypto.randomUUID(), initialModel: null })
  await call('submit', { requestId: crypto.randomUUID(), threadId: id, text: 'Follow-up', delivery: 'send' })
  await call('set-default-model', { projectId: mid, defaultModel: null })
  expect(await call('submit', prompt)).toMatchObject({ data: { value: { state: 'submitted' } } })
  await vi.waitFor(() => expect(adapter.dispatch).toHaveBeenCalledTimes(3))
  expect(apply).toHaveBeenCalledTimes(1)
})
it('advertises schedules only for capable adapters and exposes typed scheduler routes', async () => {
  const disabled = await setup()
  expect(await disabled.call('schedules')).toMatchObject({ data: { ok: false, error: { code: 'unsupported' } } })
  const schedules = { list: vi.fn(async () => ({ schedules: [], checkedAt: 123 })), mutate: vi.fn(async () => ({ routineId: 1 })) }
  const enabled = await setup({ schedules })
  expect(await enabled.call('info')).toMatchObject({ data: { ok: true, value: { capabilities: expect.arrayContaining(['schedules-v1']) } } })
  expect(await enabled.call('schedules')).toMatchObject({ data: { ok: true, value: { schedules: [] } } })
  expect(await enabled.call('schedule-submit', { action: 'shell', command: 'bad' })).toMatchObject({ data: { ok: false, error: { code: 'invalid' } } })
  expect(schedules.mutate).not.toHaveBeenCalled()
})
it('creates the linked session before publishing and dispatching an initial skill', async () => {
  const order: string[] = []
  const { call, adapter } = await setup({ create: async () => { order.push('create'); return { threadId: id, sessionId: 'ses_new' } }, publish: async (_input, _thread, progress) => { order.push('publish'); progress(mid) }, dispatch: vi.fn(async () => { order.push('dispatch') }) })
  await call('submit', { requestId: '7c18b13a-6d07-419d-b54f-e8024fc91673', projectId: id, kind: 'skill', name: 'research', text: 'Investigate', delivery: 'send' })
  await vi.waitFor(() => expect(adapter.dispatch).toHaveBeenCalledTimes(1))
  expect(order).toEqual(['create', 'publish', 'dispatch'])
})
it('merges updates and delete tombstones recorded during a history fetch', async () => {
  let finish!: (messages: unknown[]) => void
  const { bridge, call } = await setup({ history: () => new Promise(resolve => { finish = resolve }) })
  const snapshot = call('snapshot', { threadId: id })
  bridge.ingest('MESSAGE_DELETE', { channel_id: id, id: mid })
  finish([message])
  expect(await snapshot).toMatchObject({ data: { ok: true, value: { messages: [] } } })
})
it('keeps live changes and reopened history serializable after discord.js enriches mentions', async () => {
  const { bridge, call } = await setup()
  const initial = await call('snapshot', { threadId: id })
  const { cursor } = historySchema.parse(initial.data.value)
  const mention = { id: 'user', member: {} }
  bridge.ingest('MESSAGE_UPDATE', { channel_id: id, id: mid, content: 'Edited', edited_timestamp: '2026-10-24T00:01:00Z', mentions: [mention] })
  // discord.js MessageMentions adds the back-reference after emitting raw.
  Object.assign(mention.member, { user: mention })
  const changes = await call('changes', { threadId: id, cursor })
  const reopened = await call('snapshot', { threadId: id })
  const edited = { content: 'Edited', mentions: [{ id: 'user', member: {} }] }
  expect(JSON.parse(JSON.stringify(reopened.data))).toMatchObject({ ok: true, value: { messages: [edited] } })
  expect(JSON.parse(JSON.stringify(changes.data))).toMatchObject({ ok: true, value: { changes: [{ type: 'upsert', message: edited }] } })
})
it('merges partial Gateway edits before a message has been fetched into the projection', async () => {
  let finish!: (messages: unknown[]) => void
  const { bridge, call } = await setup({ history: () => new Promise(resolve => { finish = resolve }) })
  const snapshot = call('snapshot', { threadId: id })
  const mention = { id: 'user', member: {} }
  bridge.ingest('MESSAGE_UPDATE', { channel_id: id, id: mid, content: 'Edited while fetching', edited_timestamp: '2026-10-24T00:01:00Z', mentions: [mention] })
  Object.assign(mention.member, { user: mention })
  finish([message])
  expect(JSON.parse(JSON.stringify((await snapshot).data))).toMatchObject({ ok: true, value: { messages: [{ content: 'Edited while fetching' }] } })
})
it('deduplicates concurrent submissions, publishes before dispatch and detects conflicts', async () => {
  const order: string[] = []
  const { call, adapter } = await setup({ publish: vi.fn(async (_i, _t, progress) => { order.push('publish'); progress(mid) }), dispatch: vi.fn(async () => { order.push('dispatch') }) })
  const input = { requestId: '7c18b13a-6d07-419d-b54f-e8024fc91673', threadId: id, text: 'A prompt', delivery: 'send' }
  await Promise.all([call('submit', input), call('submit', input)])
  await vi.waitFor(() => expect(adapter.dispatch).toHaveBeenCalledTimes(1))
  expect(order).toEqual(['publish', 'dispatch'])
  expect(await call('operation', { id: input.requestId })).toMatchObject({ data: { ok: true, value: { state: 'submitted', messageIds: [mid] } } })
  expect(await call('submit', { ...input, text: 'Different content' })).toMatchObject({ data: { ok: false, error: { code: 'conflict' } } })
})
it('never dispatches after ambiguous publication failure or silently retries it', async () => {
  const { call, adapter } = await setup({ publish: vi.fn(async () => { throw new Error('lost response') }) })
  const input = { requestId: '7c18b13a-6d07-419d-b54f-e8024fc91673', threadId: id, text: 'A prompt', delivery: 'send' }
  await call('submit', input)
  await vi.waitFor(async () => expect(await call('operation', { id: input.requestId })).toMatchObject({ data: { ok: true, value: { state: 'unknown' } } }))
  await call('submit', input)
  expect(adapter.publish).toHaveBeenCalledTimes(1); expect(adapter.dispatch).not.toHaveBeenCalled()
})
it('requests a resnapshot after a connection epoch changes', async () => {
  const { bridge, call } = await setup()
  const snapshot = await call('snapshot', { threadId: id })
  const cursor = (snapshot.data as { value: { cursor: string } }).value.cursor
  bridge.connection(false)
  expect(await call('changes', { threadId: id, cursor })).toMatchObject({ data: { ok: true, value: { resync: true, stale: true } } })
})
it.each(['dispatching', 'transcribing'])('recovers interrupted %s receipts as unknown rather than replaying them', async state => {
  const { call, adapter, filename, restart } = await setup()
  const id = '7c18b13a-6d07-419d-b54f-e8024fc91673'
  const db = new DatabaseSync(filename)
  db.prepare('INSERT INTO operations VALUES (?, ?, ?)').run(id, 'hash', JSON.stringify({ id, state, messageIds: ['100000000000000002'], updatedAt: 1 }))
  db.close()
  await restart()
  expect(await call('operation', { id })).toMatchObject({ data: { ok: true, value: { state: 'unknown', messageIds: ['100000000000000002'] } } })
  expect(adapter.dispatch).not.toHaveBeenCalled(); expect(adapter.publish).not.toHaveBeenCalled()
})
it('advertises audio only when supported and rejects older adapters without publishing', async () => {
  const { call, adapter } = await setup()
  const files = [{ id: '7c18b13a-6d07-419d-b54f-e8024fc91673', name: 'voice.ogg', audioPrompt: true }]
  expect(await call('submit', { requestId: files[0].id, threadId: id, text: '', delivery: 'send', files })).toMatchObject({ data: { ok: false, error: { code: 'unsupported' } } })
  expect(adapter.publish).not.toHaveBeenCalled()
})
it('publishes recording, transcribes once, publishes transcript and only then dispatches', async () => {
  const order: string[] = []
  const transcribe: BridgeAdapter['transcribe'] = vi.fn(async (input, _thread, _message, progress) => {
    order.push('transcribe'); progress('100000000000000003')
    return { ...input, text: 'Transcribed task', files: [] }
  })
  const { call, adapter } = await setup({ publish: async (_input, _thread, progress) => { order.push('publish'); progress(mid) }, transcribe, dispatch: vi.fn(async () => { order.push('dispatch') }) })
  const input = { requestId: '7c18b13a-6d07-419d-b54f-e8024fc91673', threadId: id, text: '', delivery: 'queue', files: [{ id: '7c18b13a-6d07-419d-b54f-e8024fc91674', name: 'voice.ogg', audioPrompt: true }] }
  await Promise.all([call('submit', input), call('submit', input)])
  await vi.waitFor(() => expect(adapter.dispatch).toHaveBeenCalledTimes(1))
  expect(order).toEqual(['publish', 'transcribe', 'dispatch'])
  expect(transcribe).toHaveBeenCalledTimes(1)
  expect(adapter.dispatch).toHaveBeenCalledWith(expect.objectContaining({ text: 'Transcribed task', delivery: 'queue', files: [] }), id, mid)
  expect(await call('operation', { id: input.requestId })).toMatchObject({ data: { ok: true, value: { state: 'submitted', messageIds: [mid, '100000000000000003'] } } })
})
it('does not dispatch or automatically retry after transcription or transcript publication fails', async () => {
  const transcribe = vi.fn(async () => { throw new Error('transcription failed') })
  const { call, adapter } = await setup({ transcribe })
  const input = { requestId: '7c18b13a-6d07-419d-b54f-e8024fc91673', threadId: id, text: '', delivery: 'send', files: [{ id: '7c18b13a-6d07-419d-b54f-e8024fc91674', name: 'voice.ogg', audioPrompt: true }] }
  await call('submit', input)
  await vi.waitFor(async () => expect(await call('operation', { id: input.requestId })).toMatchObject({ data: { ok: true, value: { state: 'unknown', messageIds: [mid] } } }))
  await call('submit', input)
  expect(transcribe).toHaveBeenCalledTimes(1)
  expect(adapter.dispatch).not.toHaveBeenCalled()
})
